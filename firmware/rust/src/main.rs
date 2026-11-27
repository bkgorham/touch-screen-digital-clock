mod alarm;
mod ambient;
mod calibration;
mod factory;
mod identity;
mod indoor;
mod manual_time;
mod reconnect;
mod setup;
mod timer;
mod update;
mod weather;
mod web;
mod web_tls;

use std::{
    convert::Infallible,
    ffi::CString,
    mem::MaybeUninit,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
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
    text::Text,
};
use embedded_hal::spi::SpiDevice;
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::{
        adc::{
            attenuation,
            oneshot::{config::AdcChannelConfig, AdcChannelDriver, AdcDriver},
        },
        delay::Delay,
        gpio::{Gpio12, PinDriver},
        ledc::{config::TimerConfig, LedcDriver, LedcTimerDriver},
        peripherals::Peripherals,
        prelude::*,
        spi::{config, Dma, SpiDeviceDriver},
    },
    mdns::EspMdns,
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
use indoor::{Indoor, Model};
use setup::{key, label, Action, Setup};
use timer::Timer;
use weather::Weather;
use web::{Command, Status};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const BACKGROUND: Rgb565 = Rgb565::new(1, 5, 4);
const FOREGROUND: Rgb565 = Rgb565::new(29, 61, 30);
const ACCENT: Rgb565 = Rgb565::new(11, 55, 24);
const KEY: Rgb565 = Rgb565::new(5, 13, 9);
const PALETTE: [Rgb565; 8] = [
    BACKGROUND, FOREGROUND, ACCENT, KEY, FOREGROUND, FOREGROUND, FOREGROUND, FOREGROUND,
];
const PIXELS_PER_BYTE: usize = 2;
const DIGIT_COLORS_KEY: &str = "digit-colors";
const DEFAULT_DIGIT_COLORS: [u32; 4] = [0xedf6f4; 4];
const WIFI_KEY: &str = "station";
const BRIGHTNESS: [u32; 3] = [15, 65, 100];
const INDOOR_MODEL_KEY: &str = "indoor-model";
const ZIP_KEY: &str = "weather-zip";
const CLOCK_BUTTONS: [(i32, u32); 6] = [
    (10, 49),
    (61, 43),
    (106, 49),
    (157, 50),
    (209, 50),
    (261, 49),
];

struct Canvas {
    pixels: Vec<u8>,
    palette: [Rgb565; 8],
    scale: i32,
}

impl Canvas {
    fn reset(&mut self, color: Rgb565) {
        let index = self.color_index(color);
        self.pixels.fill(index * 0x11);
    }

    fn colors(&self) -> impl Iterator<Item = Rgb565> + '_ {
        self.pixels.iter().flat_map(|&byte| {
            [
                self.palette[(byte & 0x0f) as usize],
                self.palette[(byte >> 4) as usize],
            ]
        })
    }

    fn color_index(&self, color: Rgb565) -> u8 {
        self.palette
            .iter()
            .position(|&entry| entry == color)
            .unwrap_or(0) as u8
    }

    fn set_digit_colors(&mut self, colors: [u32; 4]) {
        for (entry, color) in self.palette[4..].iter_mut().zip(colors) {
            *entry = Rgb565::new(
                ((color >> 19) & 31) as u8,
                ((color >> 10) & 63) as u8,
                ((color >> 3) & 31) as u8,
            );
        }
    }
}

fn load_digit_colors(nvs: &EspDefaultNvs) -> Result<[u32; 4]> {
    let mut buffer = [0; 12];
    let Some(data) = nvs.get_blob(DIGIT_COLORS_KEY, &mut buffer)? else {
        return Ok(DEFAULT_DIGIT_COLORS);
    };
    if data.len() != 12 {
        return Ok(DEFAULT_DIGIT_COLORS);
    }
    Ok(std::array::from_fn(|index| {
        let offset = index * 3;
        u32::from_be_bytes([0, data[offset], data[offset + 1], data[offset + 2]])
    }))
}

fn store_digit_colors(nvs: &mut EspDefaultNvs, colors: [u32; 4]) -> Result<()> {
    let mut buffer = [0; 12];
    for (destination, color) in buffer.chunks_exact_mut(3).zip(colors) {
        destination.copy_from_slice(&color.to_be_bytes()[1..]);
    }
    nvs.set_blob(DIGIT_COLORS_KEY, &buffer)?;
    Ok(())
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
            let color = self.color_index(color);
            for row in y..y + self.scale as usize {
                for col in x..x + self.scale as usize {
                    let index = row * WIDTH as usize + col;
                    let shift = (index % PIXELS_PER_BYTE) * 4;
                    let byte = &mut self.pixels[index / PIXELS_PER_BYTE];
                    *byte = (*byte & !(0x0f << shift)) | (color << shift);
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
    temperature: Option<i32>,
    indoor: Option<indoor::Reading>,
    wifi_connected: bool,
    alert: Option<&str>,
) {
    canvas.reset(BACKGROUND);
    if alert.is_none() {
        key(canvas, 228, 3, 82, 24, "Set time", KEY);
    }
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
    let cell_width = (FONT_10X20.character_size.width + FONT_10X20.character_spacing) as i32;
    let left = (canvas.size().width as i32 - 5 * cell_width) / 2;
    let colors = [
        canvas.palette[4],
        canvas.palette[5],
        FOREGROUND,
        canvas.palette[6],
        canvas.palette[7],
    ];
    for (index, (digit, color)) in digits.chars().zip(colors).enumerate() {
        let mut character = [0; 4];
        Text::new(
            digit.encode_utf8(&mut character),
            Point::new(left + index as i32 * cell_width, 25),
            MonoTextStyle::new(&FONT_10X20, color),
        )
        .draw(canvas)
        .unwrap();
    }
    canvas.scale = 1;
    let conditions = match (indoor, temperature) {
        (Some(room), Some(outside)) => format!(
            "In {} F  {}%  |  Out {} F",
            room.fahrenheit(),
            room.humidity(),
            outside
        ),
        (Some(room), None) => format!("Inside {} F  {}% RH", room.fahrenheit(), room.humidity()),
        (None, Some(outside)) => format!("Outside {outside} F"),
        (None, None) if !wifi_connected => "Wi-Fi disconnected".into(),
        _ => String::new(),
    };
    if !conditions.is_empty() {
        label(canvas, 160, 177, &conditions, FOREGROUND, true);
    }
    if let Some(alert) = alert {
        key(canvas, 10, 191, 300, 40, alert, ACCENT);
        return;
    }
    for ((x, width), name) in CLOCK_BUTTONS
        .into_iter()
        .zip(["Light", "Alarm", "Timer", "Wi-Fi", "Web", "Reset"])
    {
        key(canvas, x, 191, width, 40, name, KEY);
    }
}

fn draw_factory_reset(canvas: &mut Canvas, error: Option<&str>) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 39, "Factory reset?", ACCENT, true);
    label(
        canvas,
        160,
        79,
        "Clears Wi-Fi, web password, and hostname",
        FOREGROUND,
        false,
    );
    label(
        canvas,
        160,
        102,
        "Clears calibration and clock settings",
        FOREGROUND,
        false,
    );
    label(
        canvas,
        160,
        125,
        "The clock restarts into first-run setup",
        FOREGROUND,
        false,
    );
    if let Some(message) = error {
        label(canvas, 160, 165, message, ACCENT, true);
    }
    for ((x, width), title, color) in [
        (factory::CANCEL, "Cancel", KEY),
        (factory::ERASE, "Erase settings", ACCENT),
    ] {
        key(
            canvas,
            x,
            factory::BUTTON_Y,
            width,
            factory::BUTTON_HEIGHT,
            title,
            color,
        );
    }
}

fn draw_web(
    canvas: &mut Canvas,
    hostname: &str,
    address: Option<&str>,
    setup_password: Option<&str>,
    mdns: bool,
) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 30, "Web settings", ACCENT, true);
    let name = if mdns {
        format!("{hostname}.local")
    } else {
        hostname.to_owned()
    };
    label(canvas, 160, 65, &name, FOREGROUND, true);
    if let Some(address) = address {
        label(
            canvas,
            160,
            94,
            &format!("https://{address}/"),
            FOREGROUND,
            true,
        );
        if let Some(password) = setup_password {
            label(canvas, 160, 123, "Setup password", FOREGROUND, false);
            label(canvas, 160, 147, password, ACCENT, true);
        } else {
            label(canvas, 160, 136, "Use your web password", FOREGROUND, false);
        }
    } else {
        label(
            canvas,
            160,
            110,
            "Connect Wi-Fi to open settings",
            FOREGROUND,
            true,
        );
    }
    label(
        canvas,
        160,
        177,
        env!("CARGO_PKG_VERSION"),
        FOREGROUND,
        false,
    );
    key(canvas, 10, 191, 300, 40, "Back", KEY);
}

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let reset_reason = unsafe { esp_idf_svc::sys::esp_reset_reason() };
    log::info!(
        "Clock firmware {} starting (reset reason {reset_reason})",
        env!("CARGO_PKG_VERSION")
    );
    set_timezone()?;

    let peripherals = Peripherals::take()?;
    let event_loop = EspSystemEventLoop::take()?;
    let nvs_partition = EspDefaultNvsPartition::take()?;
    let mut nvs = EspDefaultNvs::new(nvs_partition, factory::SETTINGS_NAMESPACE.to_str()?, true)?;
    // The application commits credentials only after a successful connection.
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, event_loop.clone(), None)?,
        event_loop,
    )?;
    let hostname = identity::hostname(&nvs)?;
    if let Err(error) = identity::apply_hostname(wifi.wifi().sta_netif(), &hostname) {
        log::warn!("Could not set DHCP hostname: {error}");
    }
    let web_password = Arc::new(Mutex::new(identity::Password::load(&nvs)?));
    let mut mdns = None;
    let mut sntp = None;

    let pins = peripherals.pins;
    let mut light_adc = AdcDriver::new(peripherals.adc1)
        .and_then(|adc| {
            AdcChannelDriver::new(
                adc,
                pins.gpio34,
                &AdcChannelConfig {
                    attenuation: attenuation::DB_11,
                    ..Default::default()
                },
            )
        })
        .map_err(|error| log::warn!("Ambient light ADC unavailable: {error}"))
        .ok();
    let mut light = ambient::Ambient::new(
        nvs.get_u8(ambient::ENABLED_KEY)?.unwrap_or(0) != 0,
        nvs.get_u16(ambient::DARK_KEY)?,
        nvs.get_u16(ambient::BRIGHT_KEY)?,
    );
    let mut indoor_model = [0; 6];
    let model = nvs
        .get_str(INDOOR_MODEL_KEY, &mut indoor_model)?
        .and_then(Model::parse)
        .unwrap_or_default();
    let mut indoor = Indoor::new(pins.gpio27, model)?;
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
        .color_order(ColorOrder::Rgb)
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
    let mut timer = Timer::default();
    let mut timer_menu = false;
    let mut timer_alert = false;
    let mut web_menu = false;
    let mut reset_menu = false;
    let mut time_editor: Option<manual_time::Editor> = None;
    let mut reset_error = None;
    let mut zip_buffer = [0; 6];
    let zip = nvs
        .get_str(ZIP_KEY, &mut zip_buffer)?
        .filter(|zip| weather::valid_zip(zip))
        .unwrap_or_default();
    let mut weather = Weather::new(zip.to_owned());
    let (web_requests, requests) = mpsc::sync_channel::<web::Request>(4);
    let status = Arc::new(Mutex::new(Status::default()));
    let mut web_server = None;
    let reboot_requested = Arc::new(AtomicBool::new(false));
    let maintenance = Arc::new(Mutex::new(()));
    let mut reboot_started = None;
    let mut web_retry = None;
    let mut brightness = nvs
        .get_u8("brightness")?
        .filter(|&index| index < 3)
        .unwrap_or(1);
    let mut twelve_hour = nvs.get_u8("12h")?.unwrap_or(1) != 0;
    let mut applied_brightness = BRIGHTNESS[brightness as usize];
    set_backlight(&mut backlight, applied_brightness)?;

    let mut digit_colors = load_digit_colors(&nvs)?;
    let mut canvas = Canvas {
        palette: PALETTE,
        pixels: vec![0; (WIDTH * HEIGHT) as usize / PIXELS_PER_BYTE],
        scale: 1,
    };
    canvas.set_digit_colors(digit_colors);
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

    let mut verify_boot = update::pending_verification().unwrap_or_else(|error| {
        log::warn!("Could not check OTA boot state: {error}");
        false
    });
    let health_since = Instant::now();
    let mut frames = 0;
    let mut was_pressed = false;
    let mut redraw = true;
    let mut last_frame = Instant::now();
    let mut reconnect = reconnect::Reconnect::new(Instant::now());
    let mut sntp_attempt = None;
    loop {
        if reboot_requested.load(Ordering::Acquire)
            && reboot_started.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(1)
        {
            esp_idf_svc::hal::reset::restart();
        }
        let local = local_time();
        if timer.expired() {
            timer_alert = true;
            alarm.ring();
            redraw = true;
        }
        redraw |= alarm.tick(local.as_ref(), &nvs, &mut speaker)?;
        if !alarm.ringing() {
            timer_alert = false;
        }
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
                } else if timer_menu {
                    timer_menu = !timer.tap(x, y);
                    redraw = true;
                } else if let Some(editor) = time_editor.as_mut() {
                    match editor.tap(x, y) {
                        manual_time::Action::Back => {
                            time_editor = None;
                            redraw = true;
                        }
                        manual_time::Action::Save => {
                            if editor.save() {
                                time_editor = None;
                                setup = None;
                            }
                            redraw = true;
                        }
                        manual_time::Action::Redraw => redraw = true,
                        manual_time::Action::None => {}
                    }
                } else if reset_menu {
                    match factory::hit(x, y) {
                        Some(factory::Action::Cancel) => {
                            reset_menu = false;
                            reset_error = None;
                            redraw = true;
                        }
                        Some(factory::Action::Erase) => {
                            reset_error = Some(if let Ok(_guard) = maintenance.try_lock() {
                                if verify_boot || reboot_requested.load(Ordering::Acquire) {
                                    "Wait for the firmware restart"
                                } else {
                                    match factory::erase_settings() {
                                        Ok(()) => esp_idf_svc::hal::reset::restart(),
                                        Err(error) => {
                                            log::warn!("Factory reset failed: {error}");
                                            "Could not erase settings"
                                        }
                                    }
                                }
                            } else {
                                "Firmware update in progress"
                            });
                            redraw = true;
                        }
                        None => {}
                    }
                } else if web_menu {
                    if (191..231).contains(&y) {
                        web_menu = false;
                        redraw = true;
                    }
                } else if let Some(form) = setup.as_mut() {
                    match form.tap(x, y, configured) {
                        Action::SetTime => {
                            time_editor = Some(manual_time::Editor::new(local.as_ref()));
                            redraw = true;
                        }
                        Action::Redraw => redraw = true,
                        Action::Cancel => {
                            if replacing_wifi && wifi.is_started()? {
                                wifi.stop()?;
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
                } else if (228..310).contains(&x) && (3..27).contains(&y) {
                    time_editor = Some(manual_time::Editor::new(local.as_ref()));
                    redraw = true;
                } else if (191..231).contains(&y) {
                    match CLOCK_BUTTONS
                        .iter()
                        .position(|&(left, width)| (left..left + width as i32).contains(&x))
                    {
                        Some(0) => {
                            brightness = (brightness + 1) % 3;
                            if light.enabled {
                                light.enabled = false;
                                nvs.set_u8(ambient::ENABLED_KEY, 0)?;
                            }
                            nvs.set_u8("brightness", brightness)?;
                        }
                        Some(1) => alarm_menu = true,
                        Some(2) => timer_menu = true,
                        Some(3) => {
                            setup = Some(Setup::default());
                            replacing_wifi = false;
                        }
                        Some(4) => web_menu = true,
                        Some(5) => {
                            reset_menu = true;
                            reset_error = None;
                        }
                        _ => {}
                    }
                    redraw = true;
                }
            }
        }
        was_pressed = point.is_some();

        let now = Instant::now();
        let link = if !wifi.is_started()? {
            reconnect::Link::Stopped
        } else if wifi.wifi().is_up()? {
            reconnect::Link::Online
        } else if wifi.is_connected()? {
            reconnect::Link::WaitingForAddress
        } else {
            reconnect::Link::Disconnected
        };
        if reconnect.observe(link, now) {
            log::info!("Wi-Fi status: {link:?}");
            redraw = true;
        }
        let online = link == reconnect::Link::Online;
        let address = if online {
            wifi.wifi()
                .sta_netif()
                .get_ip_info()
                .ok()
                .map(|info| info.ip)
        } else {
            None
        };
        if online
            && sntp.is_none()
            && sntp_attempt
                .is_none_or(|at: Instant| now.duration_since(at) >= Duration::from_secs(10))
        {
            sntp_attempt = Some(now);
            match EspSntp::new_default() {
                Ok(service) => sntp = Some(service),
                Err(error) => log::warn!("Could not start network time: {error}"),
            }
        }
        if setup.is_none() && configured {
            if let Some(action) = reconnect.retry(now) {
                let mut attempt = || -> Result<()> {
                    match action {
                        reconnect::Action::RestoreSavedStation => {
                            if let Some((ssid, password)) = nvs
                                .get_str(WIFI_KEY, &mut saved_buffer)?
                                .and_then(|saved| saved.split_once('\n'))
                            {
                                start_station(&mut wifi, ssid, password)?;
                                wifi.wifi_mut().connect()?;
                            }
                        }
                        reconnect::Action::Associate => wifi.wifi_mut().connect()?,
                        reconnect::Action::RenewAssociation => {
                            log::warn!(
                                "No DHCP address after 45 seconds; renewing Wi-Fi association"
                            );
                            wifi.wifi_mut().disconnect()?;
                        }
                    }
                    Ok(())
                };
                if let Err(error) = attempt() {
                    log::warn!("Wi-Fi recovery failed ({action:?}): {error}");
                }
            }
        }
        let light_sampled = light.sample(|| {
            let adc = light_adc.as_mut()?;
            let mut sum = 0_u32;
            for _ in 0..8 {
                sum += u32::from(adc.read_raw().ok()?);
            }
            Some((sum / 8) as u16)
        });
        indoor.tick();
        weather.tick(configured && online && local.is_some());
        if configured && online {
            if web_server.is_none()
                && web_retry.is_none_or(|at: Instant| at.elapsed() >= Duration::from_secs(10))
            {
                web_retry = Some(Instant::now());
                {
                    let mut password = web_password.lock().unwrap();
                    if password.is_none() {
                        *password = Some(identity::Password::initialize(&mut nvs)?);
                    }
                }
                if mdns.is_none() {
                    match EspMdns::take().and_then(|mut service| {
                        service.set_hostname(&hostname)?;
                        Ok(service)
                    }) {
                        Ok(service) => mdns = Some(service),
                        Err(error) => log::warn!("Local hostname discovery unavailable: {error}"),
                    }
                }
                if let Some(ip) = address {
                    match web_tls::credentials(&mut nvs, &hostname, ip).and_then(|tls| {
                        web::start(
                            web_password.clone(),
                            status.clone(),
                            web_requests.clone(),
                            reboot_requested.clone(),
                            maintenance.clone(),
                            tls,
                            &hostname,
                            ip,
                        )
                    }) {
                        Ok(server) => web_server = Some(server),
                        Err(error) => log::warn!("Could not start HTTPS settings: {error:#}"),
                    }
                }
            }
        } else if !configured && web_server.is_some() {
            web_server = None;
            web_retry = None;
        }

        let mut response = None;
        let mut restart_after_reply = false;
        if let Ok((command, reply)) = requests.try_recv() {
            let update = || -> Result<(), &'static str> {
                match command {
                    Command::ChangePassword { password } => {
                        if !identity::valid_password(&password) {
                            return Err("Use 8–64 printable ASCII characters without spaces.");
                        }
                        let replacement = identity::Password::change(&mut nvs, &password)
                            .map_err(|_| "Could not save web password.")?;
                        *web_password.lock().unwrap() = Some(replacement);
                    }
                    Command::Hostname {
                        hostname: requested,
                    } => {
                        let name = identity::normalize_hostname(&requested)
                            .ok_or("Use 1–30 letters, digits or hyphens, with at least one letter and no leading or trailing hyphen.")?;
                        if name != hostname {
                            identity::set_hostname(&mut nvs, &name)
                                .map_err(|_| "Could not save hostname.")?;
                            restart_after_reply = true;
                        }
                    }
                    Command::Display {
                        brightness: percent,
                        twelve_hour: format,
                    } => {
                        let index = BRIGHTNESS
                            .iter()
                            .position(|value| *value == percent)
                            .ok_or("Brightness must be 15, 65, or 100.")?
                            as u8;
                        nvs.set_u8("brightness", index)
                            .map_err(|_| "Could not save brightness.")?;
                        nvs.set_u8("12h", u8::from(format))
                            .map_err(|_| "Could not save time format.")?;
                        brightness = index;
                        twelve_hour = format;
                    }
                    Command::AutoLight { enabled } => {
                        nvs.set_u8(ambient::ENABLED_KEY, u8::from(enabled))
                            .map_err(|_| "Could not save automatic dimming.")?;
                        light.enabled = enabled;
                    }
                    Command::CaptureLight { bright } => {
                        let reading = light.raw.ok_or("No light reading available.")?;
                        let (key, point) = if bright {
                            (ambient::BRIGHT_KEY, &mut light.bright)
                        } else {
                            (ambient::DARK_KEY, &mut light.dark)
                        };
                        nvs.set_u16(key, reading)
                            .map_err(|_| "Could not save light calibration.")?;
                        *point = Some(reading);
                    }
                    Command::DigitColors { colors } => {
                        if colors.iter().any(|&color| color > 0xff_ffff) {
                            return Err("Select four valid RGB colors.");
                        }
                        store_digit_colors(&mut nvs, colors)
                            .map_err(|_| "Could not save digit colors.")?;
                        digit_colors = colors;
                        canvas.set_digit_colors(colors);
                    }
                    Command::Alarm {
                        minute,
                        enabled,
                        sound,
                    } => {
                        if minute >= 1440 {
                            return Err("Select a valid alarm time.");
                        }
                        alarm
                            .configure(&nvs, minute, enabled, sound)
                            .map_err(|_| "Could not save alarm.")?;
                    }
                    Command::TestAlarm => {
                        timer_alert = false;
                        alarm.ring();
                    }
                    Command::Dismiss => alarm
                        .dismiss(&mut speaker)
                        .map_err(|_| "Could not stop alert.")?,
                    Command::Indoor { model } => {
                        let model = Model::parse(&model).ok_or("Select Off, DHT11, or DHT22.")?;
                        nvs.set_str(INDOOR_MODEL_KEY, model.name())
                            .map_err(|_| "Could not save sensor model.")?;
                        indoor.set_model(model);
                    }
                    Command::Weather { zip } => {
                        if !weather::valid_zip(&zip) {
                            return Err("Enter a five-digit US ZIP code or clear the field.");
                        }
                        nvs.set_str(ZIP_KEY, &zip)
                            .map_err(|_| "Could not save ZIP code.")?;
                        if weather.zip != zip {
                            weather.set_zip(zip);
                        }
                    }
                    Command::TimerStart { seconds } => {
                        if !timer.start(seconds) {
                            return Err("Enter a duration from 1 second to 99 minutes 59 seconds.");
                        }
                    }
                    Command::TimerPauseResume => {
                        if timer.state().0 == "Ready" {
                            return Err("Start a timer first.");
                        }
                        timer.pause_or_resume();
                    }
                    Command::TimerCancel => timer.cancel(),
                }
                Ok(())
            };
            response = Some((reply, update()));
            redraw = true;
        }
        let next_brightness = match light.target() {
            Some(target) if light_sampled => {
                target.clamp(applied_brightness.saturating_sub(4), applied_brightness + 4)
            }
            Some(_) => applied_brightness,
            None => BRIGHTNESS[brightness as usize],
        };
        if next_brightness != applied_brightness {
            set_backlight(&mut backlight, next_brightness)?;
            applied_brightness = next_brightness;
        }
        if web_server.is_some() {
            let mut snapshot = status.lock().unwrap();
            snapshot.hostname.clone_from(&hostname);
            snapshot.address = address;
            snapshot.brightness = BRIGHTNESS[brightness as usize];
            snapshot.auto_light = light.enabled;
            snapshot.light_raw = light.raw;
            snapshot.light_status = light.status();
            snapshot.applied_brightness = applied_brightness;
            snapshot.twelve_hour = twelve_hour;
            snapshot.digit_colors = digit_colors;
            snapshot.alarm = alarm.settings();
            snapshot.zip.clone_from(&weather.zip);
            snapshot.temperature = weather.temperature;
            snapshot.weather = weather.status;
            snapshot.weather_location.clone_from(&weather.location);
            snapshot.indoor_model = indoor.model().name();
            snapshot.indoor_status = indoor.status();
            snapshot.indoor = indoor
                .reading()
                .map(|reading| (reading.fahrenheit(), reading.humidity()));
            snapshot.timer = timer.state();
            snapshot.timer_done = timer_alert && alarm.ringing();
        }
        if let Some((reply, outcome)) = response {
            let _ = reply.send(outcome);
            if restart_after_reply {
                reboot_requested.store(true, Ordering::Release);
            }
        }

        if redraw
            || ((setup.is_none() || verify_boot) && last_frame.elapsed() >= Duration::from_secs(1))
        {
            if alarm.ringing() {
                let text = if timer_alert {
                    "Timer done  |  Tap to stop"
                } else {
                    "Alarm  |  Tap to stop"
                };
                draw_clock(
                    &mut canvas,
                    local.as_ref(),
                    twelve_hour,
                    weather.temperature,
                    indoor.reading(),
                    online,
                    Some(text),
                );
            } else if alarm_menu {
                alarm.draw(&mut canvas);
            } else if timer_menu {
                timer.draw(&mut canvas);
            } else if let Some(editor) = &time_editor {
                editor.draw(&mut canvas);
            } else if reset_menu {
                draw_factory_reset(&mut canvas, reset_error);
            } else if web_menu {
                let address = address
                    .filter(|_| web_server.is_some())
                    .map(|ip| ip.to_string());
                let password = web_password.lock().unwrap();
                draw_web(
                    &mut canvas,
                    &hostname,
                    address.as_deref(),
                    password.as_ref().and_then(identity::Password::setup_value),
                    mdns.is_some(),
                );
            } else if let Some(form) = &setup {
                form.draw(&mut canvas, configured);
            } else {
                draw_clock(
                    &mut canvas,
                    local.as_ref(),
                    twelve_hour,
                    weather.temperature,
                    indoor.reading(),
                    online,
                    None,
                );
            }
            present(&canvas)?;
            last_frame = Instant::now();
            if verify_boot {
                frames += 1;
            }
            redraw = false;
        }
        if verify_boot && frames >= 3 && health_since.elapsed() >= Duration::from_secs(3) {
            verify_boot = false;
            match update::confirm_running() {
                Ok(()) => log::info!("OTA startup check passed"),
                Err(error) => log::warn!("Could not confirm OTA firmware: {error}"),
            }
        }
        thread::sleep(Duration::from_millis(30));
    }
}
