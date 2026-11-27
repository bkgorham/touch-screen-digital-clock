mod alarm;
mod calibration;
mod setup;

use std::{
    convert::Infallible,
    ffi::CString,
    mem::MaybeUninit,
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use embedded_graphics::{
    draw_target::DrawTarget,
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle},
    text::{Alignment, Text},
};
use embedded_hal::spi::SpiDevice;
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::{
        delay::Delay,
        gpio::{Gpio12, PinDriver},
        ledc::{config::TimerConfig, LedcDriver, LedcTimerDriver},
        peripherals::Peripherals,
        prelude::*,
        spi::{config, Dma, SpiDeviceDriver},
    },
    nvs::{EspDefaultNvs, EspDefaultNvsPartition},
    sntp::EspSntp,
    wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi},
};
use mipidsi::{
    interface::SpiInterface,
    models::ILI9341Rgb565,
    options::{ColorOrder, Orientation, Rotation},
    Builder,
};

use alarm::Alarm;
use calibration::{Calibration, Coordinates, TARGETS};
use setup::{key, label, Action, Setup};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const BACKGROUND: Rgb565 = Rgb565::new(1, 5, 4);
const FOREGROUND: Rgb565 = Rgb565::new(29, 61, 30);
const ACCENT: Rgb565 = Rgb565::new(11, 55, 24);
const KEY: Rgb565 = Rgb565::new(5, 13, 9);
const PALETTE: [Rgb565; 4] = [BACKGROUND, FOREGROUND, ACCENT, KEY];
const PIXELS_PER_BYTE: usize = 4;
const WIFI_KEY: &str = "station";
const BRIGHTNESS: [u32; 3] = [15, 65, 100];

struct Canvas {
    pixels: Vec<u8>,
    scale: i32,
}

impl Canvas {
    fn reset(&mut self, color: Rgb565) {
        self.pixels.fill(color_index(color) * 0x55);
    }

    fn colors(&self) -> impl Iterator<Item = Rgb565> + '_ {
        self.pixels.iter().flat_map(|&byte| {
            (0..PIXELS_PER_BYTE).map(move |pixel| PALETTE[((byte >> (pixel * 2)) & 3) as usize])
        })
    }
}

fn color_index(color: Rgb565) -> u8 {
    PALETTE
        .iter()
        .position(|&entry| entry == color)
        .unwrap_or(0) as u8
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(WIDTH / self.scale as u32, HEIGHT / self.scale as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        let bounds = self.bounding_box();
        for Pixel(point, color) in pixels {
            if !bounds.contains(point) {
                continue;
            }
            let x = (point.x * self.scale) as usize;
            let y = (point.y * self.scale) as usize;
            let color = color_index(color);
            for row in y..y + self.scale as usize {
                for col in x..x + self.scale as usize {
                    let index = row * WIDTH as usize + col;
                    let shift = (index % PIXELS_PER_BYTE) * 2;
                    let byte = &mut self.pixels[index / PIXELS_PER_BYTE];
                    *byte = (*byte & !(3 << shift)) | (color << shift);
                }
            }
        }
        Ok(())
    }
}

fn read_touch(spi: &mut impl SpiDevice<u8>) -> Result<Option<Coordinates>> {
    // Keep the ADC running between conversions and power it down on the
    // final command. Hold CS low for the entire sample group.
    let mut samples = [
        [0xb1, 0, 0], // Z1
        [0xc1, 0, 0], // Z2
        [0xd1, 0, 0], // Discard the first coordinate after sampling pressure.
        [0x91, 0, 0],
        [0xd1, 0, 0],
        [0x91, 0, 0],
        [0xd1, 0, 0],
        [0x91, 0, 0],
        [0xd0, 0, 0],
    ];
    spi.transfer_in_place(samples.as_flattened_mut())
        .map_err(|error| anyhow!("touch SPI: {error:?}"))?;
    let adc = |[_, high, low]: [u8; 3]| i32::from(u16::from_be_bytes([high, low]) >> 3) & 4095;

    let z1 = adc(samples[0]);
    let z2 = adc(samples[1]);
    if z1 == 0 || z1 + 4095 - z2 < 400 {
        return Ok(None);
    }

    let mut xs = [adc(samples[3]), adc(samples[5]), adc(samples[7])];
    let mut ys = [adc(samples[4]), adc(samples[6]), adc(samples[8])];
    xs.sort_unstable();
    ys.sort_unstable();
    Ok(Some((xs[1], ys[1])))
}

fn held_at_boot(touch: &mut impl SpiDevice<u8>) -> Result<bool> {
    for _ in 0..25 {
        if read_touch(touch)?.is_none() {
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(40));
    }
    Ok(true)
}

fn calibrate_touch(
    touch: &mut impl SpiDevice<u8>,
    nvs: &mut EspDefaultNvs,
    canvas: &mut Canvas,
    mut present: impl FnMut(&Canvas) -> Result<()>,
) -> Result<Calibration> {
    const KEY: &str = "touch-cal-v1";
    let mut saved = [0; 12];
    if let Some(calibration) = nvs.get_blob(KEY, &mut saved)?.and_then(calibration::decode) {
        if !held_at_boot(touch)? {
            return Ok(calibration);
        }
    }

    let poll = Duration::from_millis(30);
    let mut retry = false;
    loop {
        let mut raw_points = [(0, 0); 4];
        for (index, &(x, y)) in TARGETS.iter().enumerate() {
            canvas.reset(BACKGROUND);
            label(canvas, 160, 100, "Touch calibration", ACCENT, true);
            label(
                canvas,
                160,
                122,
                &format!("Hold target {} of 4, then lift", index + 1),
                FOREGROUND,
                true,
            );
            if retry {
                label(
                    canvas,
                    160,
                    145,
                    "Points did not align. Try again.",
                    FOREGROUND,
                    false,
                );
            }
            for (start, end) in [
                (Point::new(x - 8, y), Point::new(x + 8, y)),
                (Point::new(x, y - 8), Point::new(x, y + 8)),
            ] {
                Line::new(start, end)
                    .into_styled(PrimitiveStyle::with_stroke(ACCENT, 2))
                    .draw(canvas)
                    .unwrap();
            }
            present(canvas)?;

            let mut released = 0;
            while released < 3 {
                released = if read_touch(touch)?.is_none() {
                    released + 1
                } else {
                    0
                };
                thread::sleep(poll);
            }

            let mut reference: Coordinates = (0, 0);
            let mut sum: Coordinates = (0, 0);
            let mut count = 0;
            loop {
                if let Some((x, y)) = read_touch(touch)? {
                    if count == 0 || (x - reference.0).abs() > 100 || (y - reference.1).abs() > 100
                    {
                        reference = (x, y);
                        sum = (0, 0);
                        count = 0;
                    }
                    sum.0 += x;
                    sum.1 += y;
                    count += 1;
                    if count == 3 {
                        raw_points[index] = (sum.0 / count, sum.1 / count);
                        break;
                    }
                } else {
                    count = 0;
                }
                thread::sleep(poll);
            }
        }
        let [origin, right, down, check] = raw_points;
        let points = [origin, right, down];
        if let Some(calibration) =
            Calibration::from_points(points).filter(|map| map.validates(check))
        {
            nvs.set_blob(KEY, &calibration::encode(points))?;
            while read_touch(touch)?.is_some() {
                thread::sleep(poll);
            }
            return Ok(calibration);
        }
        retry = true;
    }
}

fn set_backlight(backlight: &mut LedcDriver<'_>, percent: u32) -> Result<()> {
    backlight.set_duty(backlight.get_max_duty() * percent / 100)?;
    Ok(())
}

fn station_config(ssid: &str, password: &str) -> Result<Configuration> {
    Ok(Configuration::Client(ClientConfiguration {
        ssid: ssid
            .try_into()
            .map_err(|_| anyhow!("network name is too long"))?,
        password: password
            .try_into()
            .map_err(|_| anyhow!("password is too long"))?,
        auth_method: if password.is_empty() {
            AuthMethod::None
        } else {
            AuthMethod::WPA2Personal
        },
        ..Default::default()
    }))
}

fn start_station(wifi: &mut BlockingWifi<EspWifi<'_>>, ssid: &str, password: &str) -> Result<()> {
    if wifi.is_started()? {
        wifi.stop()?;
    }
    wifi.set_configuration(&station_config(ssid, password)?)?;
    wifi.start()?;
    Ok(())
}

fn connect(wifi: &mut BlockingWifi<EspWifi<'_>>, ssid: &str, password: &str) -> Result<()> {
    start_station(wifi, ssid, password)?;
    wifi.connect()?;
    wifi.wait_netif_up()?;
    Ok(())
}

fn save_wifi(nvs: &mut EspDefaultNvs, ssid: &str, password: &str) -> Result<()> {
    // The keyboard cannot enter a newline, so both fields fit in one atomic NVS entry.
    nvs.set_str(WIFI_KEY, &format!("{ssid}\n{password}"))?;
    Ok(())
}

fn set_timezone() -> Result<()> {
    // ESP-IDF's Newlib uses a POSIX TZ rule rather than an IANA timezone database.
    let timezone = CString::new(option_env!("CLOCK_TZ").unwrap_or("EST5EDT,M3.2.0/2,M11.1.0/2"))?;
    unsafe extern "C" {
        fn tzset();
    }
    // TZ is set once, before the network services are started.
    unsafe {
        if libc::setenv(c"TZ".as_ptr(), timezone.as_ptr(), 1) != 0 {
            return Err(anyhow!("could not set timezone"));
        }
        tzset();
    }
    Ok(())
}

fn local_time() -> Option<libc::tm> {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut local = MaybeUninit::<libc::tm>::uninit();
    if now < 1_700_000_000 || unsafe { libc::localtime_r(&now, local.as_mut_ptr()) }.is_null() {
        return None;
    }
    Some(unsafe { local.assume_init() })
}

fn draw_clock(
    canvas: &mut Canvas,
    local: Option<&libc::tm>,
    twelve_hour: bool,
    wifi_connected: bool,
    ringing: bool,
) {
    canvas.reset(BACKGROUND);
    let mut digits = String::from("--:--");
    if let Some(local) = local {
        let weekday = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][local.tm_wday as usize];
        let month = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ][local.tm_mon as usize];
        label(
            canvas,
            160,
            36,
            &format!("{weekday}, {month} {:02}", local.tm_mday),
            ACCENT,
            true,
        );
        let hour = if twelve_hour {
            (local.tm_hour + 11) % 12 + 1
        } else {
            local.tm_hour
        };
        digits = format!("{hour:02}:{:02}", local.tm_min);
        if twelve_hour {
            label(
                canvas,
                160,
                151,
                if local.tm_hour < 12 { "AM" } else { "PM" },
                ACCENT,
                true,
            );
        }
    } else {
        label(canvas, 160, 36, "Waiting for network time", ACCENT, true);
    }
    canvas.scale = 5;
    Text::with_alignment(
        &digits,
        Point::new(32, 25),
        MonoTextStyle::new(&FONT_10X20, FOREGROUND),
        Alignment::Center,
    )
    .draw(canvas)
    .unwrap();
    canvas.scale = 1;
    if !wifi_connected {
        label(canvas, 160, 177, "Wi-Fi disconnected", FOREGROUND, false);
    }
    if ringing {
        key(canvas, 10, 191, 300, 40, "Alarm  |  Tap to stop", ACCENT);
        return;
    }
    key(canvas, 10, 191, 84, 40, "Light", KEY);
    key(
        canvas,
        96,
        191,
        57,
        40,
        if twelve_hour { "24h" } else { "12h" },
        KEY,
    );
    key(canvas, 155, 191, 76, 40, "Alarm", KEY);
    key(canvas, 233, 191, 77, 40, "Wi-Fi", KEY);
}

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    set_timezone()?;

    let peripherals = Peripherals::take()?;
    let event_loop = EspSystemEventLoop::take()?;
    let nvs_partition = EspDefaultNvsPartition::take()?;
    let mut nvs = EspDefaultNvs::new(nvs_partition, "touch-clock", true)?;
    // The application commits credentials only after a successful connection.
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, event_loop.clone(), None)?,
        event_loop,
    )?;
    let mut sntp = None;

    let pins = peripherals.pins;
    let lcd_spi = SpiDeviceDriver::new_single(
        peripherals.spi2,
        pins.gpio14,
        pins.gpio13,
        None::<Gpio12>,
        Some(pins.gpio15),
        &config::DriverConfig::new().dma(Dma::Auto(4096)),
        &config::Config::new()
            .baudrate(40.MHz().into())
            .write_only(true),
    )?;
    let dc = PinDriver::output(pins.gpio2)?;
    let mut transfer_buffer = [0; 1024];
    let interface = SpiInterface::new(lcd_spi, dc, &mut transfer_buffer);
    let mut display = Builder::new(ILI9341Rgb565, interface)
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .color_order(ColorOrder::Bgr)
        .init(&mut Delay::new_default())
        .map_err(|error| anyhow!("initialize LCD: {error:?}"))?;
    let mut touch = SpiDeviceDriver::new_single(
        peripherals.spi3,
        pins.gpio25,
        pins.gpio32,
        Some(pins.gpio39),
        Some(pins.gpio33),
        &config::DriverConfig::new(),
        &config::Config::new().baudrate(1.MHz().into()),
    )?;
    let timer = LedcTimerDriver::new(
        peripherals.ledc.timer0,
        &TimerConfig::new().frequency(5.kHz().into()),
    )?;
    let mut backlight = LedcDriver::new(peripherals.ledc.channel0, timer, pins.gpio21)?;
    let audio_timer = LedcTimerDriver::new(
        peripherals.ledc.timer1,
        &TimerConfig::new().frequency(2500.Hz()),
    )?;
    let mut speaker = LedcDriver::new(peripherals.ledc.channel2, audio_timer, pins.gpio26)?;
    let mut alarm = Alarm::load(&nvs)?;
    let mut alarm_menu = false;
    let mut brightness = nvs
        .get_u8("brightness")?
        .filter(|&index| index < 3)
        .unwrap_or(1);
    let mut twelve_hour = nvs.get_u8("12h")?.unwrap_or(1) != 0;
    set_backlight(&mut backlight, BRIGHTNESS[brightness as usize])?;

    let mut canvas = Canvas {
        pixels: vec![0; (WIDTH * HEIGHT) as usize / PIXELS_PER_BYTE],
        scale: 1,
    };
    let mut present = |canvas: &Canvas| {
        display
            .fill_contiguous(&canvas.bounding_box(), canvas.colors())
            .map_err(|error| anyhow!("write LCD: {error:?}"))
    };

    let calibration = calibrate_touch(&mut touch, &mut nvs, &mut canvas, &mut present)?;

    let mut saved_buffer = [0; 97];
    let mut configured = false;
    let mut setup = Some(Setup::default());
    let mut replacing_wifi = false;
    if let Some((ssid, password)) = nvs
        .get_str(WIFI_KEY, &mut saved_buffer)?
        .and_then(|saved| saved.split_once('\n'))
    {
        configured = true;
        canvas.reset(BACKGROUND);
        label(
            &mut canvas,
            160,
            116,
            "Connecting to saved Wi-Fi...",
            ACCENT,
            true,
        );
        present(&canvas)?;
        match connect(&mut wifi, ssid, password) {
            Ok(()) => setup = None,
            Err(error) => {
                log::warn!("Saved Wi-Fi connection failed: {error}");
                let form = setup.as_mut().unwrap();
                form.ssid = ssid.to_owned();
                form.status = "Saved Wi-Fi failed. Enter password and retry.";
                replacing_wifi = true;
            }
        }
    }

    let mut was_pressed = false;
    let mut redraw = true;
    let mut last_frame = Instant::now();
    let mut last_reconnect = Instant::now();
    loop {
        let local = local_time();
        redraw |= alarm.tick(local.as_ref(), &nvs, &mut speaker)?;
        let point = read_touch(&mut touch)?.map(|raw| {
            let (x, y) = calibration.map(raw);
            (x.clamp(0, WIDTH as i32 - 1), y.clamp(0, HEIGHT as i32 - 1))
        });
        if !was_pressed {
            if let Some((x, y)) = point {
                if alarm.ringing() {
                    alarm.dismiss(&mut speaker)?;
                    redraw = true;
                } else if alarm_menu {
                    alarm_menu = !alarm.tap(x, y, &nvs)?;
                    redraw = true;
                } else if let Some(form) = setup.as_mut() {
                    match form.tap(x, y, configured) {
                        Action::Redraw => redraw = true,
                        Action::Cancel => {
                            if replacing_wifi && wifi.is_started()? {
                                wifi.stop()?;
                                last_reconnect = Instant::now()
                                    .checked_sub(Duration::from_secs(15))
                                    .unwrap_or(last_reconnect);
                            }
                            replacing_wifi = false;
                            setup = None;
                            redraw = true;
                        }
                        Action::Forget => {
                            nvs.remove(WIFI_KEY).context("erase saved Wi-Fi")?;
                            if wifi.is_started()? {
                                wifi.stop()?;
                            }
                            configured = false;
                            replacing_wifi = false;
                            setup = Some(Setup::default());
                            redraw = true;
                        }
                        Action::Connect => {
                            replacing_wifi = true;
                            form.status = "Connecting...";
                            form.draw(&mut canvas, configured);
                            present(&canvas)?;
                            match connect(&mut wifi, &form.ssid, &form.password) {
                                Ok(()) => match save_wifi(&mut nvs, &form.ssid, &form.password) {
                                    Ok(()) => {
                                        configured = true;
                                        setup = None;
                                    }
                                    Err(error) => {
                                        log::warn!("Could not save Wi-Fi: {error}");
                                        form.status = "Could not save Wi-Fi. Tap Connect to retry.";
                                    }
                                },
                                Err(error) => {
                                    log::warn!("Wi-Fi connection failed: {error}");
                                    form.status = "Could not connect. Check details and retry.";
                                }
                            }
                            redraw = true;
                        }
                        Action::None => {}
                    }
                } else if (191..231).contains(&y) {
                    match x {
                        10..=93 => {
                            brightness = (brightness + 1) % 3;
                            set_backlight(&mut backlight, BRIGHTNESS[brightness as usize])?;
                            nvs.set_u8("brightness", brightness)?;
                        }
                        96..=152 => {
                            twelve_hour = !twelve_hour;
                            nvs.set_u8("12h", u8::from(twelve_hour))?;
                            redraw = true;
                        }
                        155..=230 => {
                            alarm_menu = true;
                            redraw = true;
                        }
                        233..=309 => {
                            setup = Some(Setup::default());
                            replacing_wifi = false;
                            redraw = true;
                        }
                        _ => {}
                    }
                }
            }
        }
        was_pressed = point.is_some();

        let online = wifi.wifi().is_up()?;
        if online && sntp.is_none() {
            sntp = Some(EspSntp::new_default()?);
        }
        if setup.is_none()
            && configured
            && !online
            && last_reconnect.elapsed() >= Duration::from_secs(15)
        {
            last_reconnect = Instant::now();
            if let Some((ssid, password)) = nvs
                .get_str(WIFI_KEY, &mut saved_buffer)?
                .and_then(|saved| saved.split_once('\n'))
            {
                if let Err(error) = start_station(&mut wifi, ssid, password)
                    .and_then(|()| Ok(wifi.wifi_mut().connect()?))
                {
                    log::warn!("Could not restart Wi-Fi connection: {error}");
                }
            }
        }
        if redraw || (setup.is_none() && last_frame.elapsed() >= Duration::from_secs(1)) {
            if alarm.ringing() {
                draw_clock(&mut canvas, local.as_ref(), twelve_hour, online, true);
            } else if alarm_menu {
                alarm.draw(&mut canvas);
            } else if let Some(form) = &setup {
                form.draw(&mut canvas, configured);
            } else {
                draw_clock(&mut canvas, local.as_ref(), twelve_hour, online, false);
            }
            present(&canvas)?;
            last_frame = Instant::now();
            redraw = false;
        }
        thread::sleep(Duration::from_millis(30));
    }
}
