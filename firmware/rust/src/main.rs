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
mod timezone;
mod update;
mod weather;
mod web;
mod web_tls;

use std::{
    convert::Infallible,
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
    handle::RawHandle,
    mdns::EspMdns,
    netif::EspNetif,
    nvs::{EspDefaultNvs, EspDefaultNvsPartition},
    sntp::EspSntp,
    wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi, WifiEvent},
};
use mipidsi::{
    interface::SpiInterface,
    models::ILI9341Rgb565,
    options::{ColorOrder, Orientation, Rotation},
    Builder,
};

use alarm::{Alarm, Alert};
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
const PALETTE: [Rgb565; 9] = [
    BACKGROUND, FOREGROUND, ACCENT, KEY, FOREGROUND, FOREGROUND, FOREGROUND, FOREGROUND, FOREGROUND,
];
const PIXELS_PER_BYTE: usize = 2;
const CLOCK_COLORS_KEY: &str = "clock-colors";
const LEGACY_DIGIT_COLORS_KEY: &str = "digit-colors";
const DEFAULT_CLOCK_COLORS: [u32; 5] = [0xedf6f4; 5];
const WIFI_KEY: &str = "station";
const BRIGHTNESS: [u32; 3] = [15, 65, 100];
const INDOOR_MODEL_KEY: &str = "indoor-model";
const ZIP_KEY: &str = "weather-zip";
const TIME_FORMAT_KEY: &str = "12h";
const TIME_FORMAT_HOLD: Duration = Duration::from_millis(750);
const TIME_FORMAT_BUTTONS: [(i32, bool, &str); 2] =
    [(10, true, "12-hour"), (164, false, "24-hour")];
const TIME_FORMAT_BUTTON_WIDTH: u32 = 146;
const TIME_FORMAT_BUTTON_Y: i32 = 90;
const TIME_FORMAT_BUTTON_HEIGHT: u32 = 50;
const CLOCK_BUTTONS: [(i32, u32); 5] = [(10, 58), (70, 58), (130, 58), (190, 58), (250, 60)];
const INFO_TIME_BUTTON: (i32, u32) = (10, 146);
const INFO_BACK_BUTTON: (i32, u32) = (164, 146);

struct Canvas {
    pixels: Vec<u8>,
    palette: [Rgb565; 9],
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

    fn set_clock_colors(&mut self, colors: [u32; 5]) {
        for (entry, color) in self.palette[4..].iter_mut().zip(colors) {
            *entry = Rgb565::new(
                ((color >> 19) & 31) as u8,
                ((color >> 10) & 63) as u8,
                ((color >> 3) & 31) as u8,
            );
        }
    }
}

fn load_clock_colors(nvs: &EspDefaultNvs) -> Result<[u32; 5]> {
    let mut buffer = [0; 15];
    let data = match nvs.get_blob(CLOCK_COLORS_KEY, &mut buffer)? {
        Some(data) if data.len() == 15 => data,
        _ => {
            // Keep the legacy key readable by firmware in the rollback slot.
            match nvs.get_blob(LEGACY_DIGIT_COLORS_KEY, &mut buffer[..12])? {
                Some(data) if data.len() == 12 => data,
                _ => return Ok(DEFAULT_CLOCK_COLORS),
            }
        }
    };
    let mut colors = DEFAULT_CLOCK_COLORS;
    for (color, bytes) in colors.iter_mut().zip(data.chunks_exact(3)) {
        *color = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
    }
    Ok(colors)
}

fn store_clock_colors(nvs: &mut EspDefaultNvs, colors: [u32; 5]) -> Result<()> {
    let mut buffer = [0; 15];
    for (destination, color) in buffer.chunks_exact_mut(3).zip(colors) {
        destination.copy_from_slice(&color.to_be_bytes()[1..]);
    }
    nvs.set_blob(CLOCK_COLORS_KEY, &buffer)?;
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

fn restart_dhcp(netif: &EspNetif) -> Result<()> {
    use esp_idf_svc::sys::{
        esp_netif_dhcpc_start, esp_netif_dhcpc_stop, EspError,
        ESP_ERR_ESP_NETIF_DHCP_ALREADY_STARTED, ESP_ERR_ESP_NETIF_DHCP_ALREADY_STOPPED,
    };

    let handle = netif.handle();
    let stopped = unsafe { esp_netif_dhcpc_stop(handle) };
    if stopped != ESP_ERR_ESP_NETIF_DHCP_ALREADY_STOPPED {
        EspError::convert(stopped)?;
    }
    let started = unsafe { esp_netif_dhcpc_start(handle) };
    if started != ESP_ERR_ESP_NETIF_DHCP_ALREADY_STARTED {
        EspError::convert(started)?;
    }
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

fn local_time() -> Option<libc::tm> {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    (now >= 1_700_000_000)
        .then(|| alarm::local_at(now))
        .flatten()
}

fn draw_large_digits(canvas: &mut Canvas, digits: &str) {
    canvas.scale = 5;
    let cell_width = (FONT_10X20.character_size.width + FONT_10X20.character_spacing) as i32;
    let left = (canvas.size().width as i32 - 5 * cell_width) / 2;
    let colors = [
        canvas.palette[4],
        canvas.palette[5],
        canvas.palette[8],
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
}

fn draw_clock(
    canvas: &mut Canvas,
    local: Option<&libc::tm>,
    twelve_hour: bool,
    temperature: Option<i32>,
    indoor: Option<indoor::Reading>,
    wifi_connected: bool,
    alert: Option<(Alert, bool)>,
) {
    canvas.reset(BACKGROUND);
    let time_visible = alert.is_none_or(|(_, visible)| visible);
    let timer_done = alert.is_some_and(|(kind, _)| kind == Alert::Timer);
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
            &format!(
                "{weekday}, {month} {:02}, {:04}",
                local.tm_mday,
                local.tm_year + 1900
            ),
            ACCENT,
            true,
        );
        let hour = if twelve_hour {
            (local.tm_hour + 11) % 12 + 1
        } else {
            local.tm_hour
        };
        digits = format!("{hour:02}:{:02}", local.tm_min);
        if twelve_hour && time_visible && !timer_done {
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
    if time_visible {
        draw_large_digits(canvas, if timer_done { "00:00" } else { &digits });
    }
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
    if let Some((alert, _)) = alert {
        if alert == Alert::Daily {
            label(canvas, 160, 177, "Daily alarm", ACCENT, true);
            for ((x, width), title, color) in [
                (alarm::SNOOZE_BUTTON, "Snooze", ACCENT),
                (alarm::STOP_BUTTON, "Stop", KEY),
            ] {
                key(
                    canvas,
                    x,
                    alarm::ALERT_Y,
                    width,
                    alarm::ALERT_HEIGHT,
                    title,
                    color,
                );
            }
        } else {
            let text = if alert == Alert::Timer {
                "Timer done  |  Tap to stop"
            } else {
                "Alarm test  |  Tap to stop"
            };
            key(canvas, 10, 191, 300, 40, text, ACCENT);
        }
        return;
    }
    if !conditions.is_empty() {
        label(canvas, 160, 177, &conditions, FOREGROUND, true);
    }
    for ((x, width), name) in CLOCK_BUTTONS
        .into_iter()
        .zip(["Light", "Alarm", "Timer", "Wi-Fi", "Info"])
    {
        key(canvas, x, 191, width, 40, name, KEY);
    }
}

fn draw_time_format(canvas: &mut Canvas, twelve_hour: bool) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 38, "Time format", ACCENT, true);
    for (x, format, name) in TIME_FORMAT_BUTTONS {
        key(
            canvas,
            x,
            TIME_FORMAT_BUTTON_Y,
            TIME_FORMAT_BUTTON_WIDTH,
            TIME_FORMAT_BUTTON_HEIGHT,
            name,
            if format == twelve_hour { ACCENT } else { KEY },
        );
    }
    key(canvas, 10, 191, 300, 40, "Back", KEY);
}

fn draw_info(
    canvas: &mut Canvas,
    hostname: &str,
    address: Option<&str>,
    setup_password: Option<&str>,
    mdns: bool,
) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 30, "Clock information", ACCENT, true);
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
    for ((x, width), name) in [(INFO_TIME_BUTTON, "Set time"), (INFO_BACK_BUTTON, "Back")] {
        key(canvas, x, 191, width, 40, name, KEY);
    }
}

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let reset_reason = unsafe { esp_idf_svc::sys::esp_reset_reason() };
    log::info!(
        "Clock firmware {} starting (reset reason {reset_reason})",
        env!("CARGO_PKG_VERSION")
    );

    let peripherals = Peripherals::take()?;
    let event_loop = EspSystemEventLoop::take()?;
    let _wifi_events = event_loop.subscribe::<WifiEvent, _>(|event| {
        if let WifiEvent::StaDisconnected(details) = event {
            log::warn!(
                "Wi-Fi station disconnected (reason {}, RSSI {} dBm)",
                details.reason(),
                details.rssi()
            );
        }
    })?;
    let nvs_partition = EspDefaultNvsPartition::take()?;
    let mut nvs = EspDefaultNvs::new(nvs_partition, factory::SETTINGS_NAMESPACE.to_str()?, true)?;
    let mut zone = nvs
        .get_str(timezone::KEY, &mut [0; 64])?
        .and_then(timezone::find)
        .unwrap_or(timezone::DEFAULT);
    zone.apply()?;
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
    let light_adc = AdcDriver::new(peripherals.adc1).and_then(|adc| {
        AdcChannelDriver::new(
            adc,
            pins.gpio34,
            &AdcChannelConfig {
                attenuation: attenuation::DB_11,
                ..Default::default()
            },
        )
    });
    let (mut light_adc, mut light_error) = match light_adc {
        Ok(adc) => (Some(adc), None),
        Err(error) => {
            let message = format!("ADC setup failed on GPIO34: {error}");
            log::warn!("Ambient light: {message}");
            (None, Some(message))
        }
    };
    let mut last_light_read_error = None;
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
    let mut timer = Timer::new(nvs.get_u16(timer::DEFAULT_KEY)?);
    let mut timer_menu = false;
    let mut alarm_status_at: Option<Instant> = None;
    let mut info_menu = false;
    let mut time_editor: Option<manual_time::Editor> = None;
    let mut zip_buffer = [0; 6];
    let zip = nvs
        .get_str(ZIP_KEY, &mut zip_buffer)?
        .filter(|zip| weather::valid_zip(zip))
        .unwrap_or_default();
    let mut weather = Weather::new(zip.to_owned());
    let (web_requests, requests) = mpsc::sync_channel::<web::Request>(4);
    let status = Arc::new(Mutex::new(Status {
        timezone: zone.name,
        timer_default: timer.default_seconds(),
        timer_ring_seconds: alarm.timer_ring_seconds(),
        ..Status::default()
    }));
    let mut web_server = None;
    let reboot_requested = Arc::new(AtomicBool::new(false));
    let maintenance = Arc::new(Mutex::new(()));
    let mut reboot_started = None;
    let mut web_retry = None;
    let mut brightness = nvs
        .get_u8("brightness")?
        .filter(|&index| index < 3)
        .unwrap_or(1);
    let mut twelve_hour = nvs.get_u8(TIME_FORMAT_KEY)?.unwrap_or(1) != 0;
    let mut applied_brightness = BRIGHTNESS[brightness as usize];
    set_backlight(&mut backlight, applied_brightness)?;

    let mut clock_colors = load_clock_colors(&nvs)?;
    let mut canvas = Canvas {
        palette: PALETTE,
        pixels: vec![0; (WIDTH * HEIGHT) as usize / PIXELS_PER_BYTE],
        scale: 1,
    };
    canvas.set_clock_colors(clock_colors);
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
    let mut digits_pressed_at: Option<Instant> = None;
    let mut time_format_menu = false;
    let mut redraw = true;
    let mut last_frame = Instant::now();
    let mut last_time_visible = true;
    let mut reconnect = reconnect::Reconnect::new(Instant::now());
    let mut sntp_attempt = None;
    loop {
        if reboot_requested.load(Ordering::Acquire) {
            if reboot_started.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(1) {
                esp_idf_svc::hal::reset::restart();
            }
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        let mut local = local_time();
        if timer.expired() {
            alarm.ring(Alert::Timer);
            redraw = true;
        }
        redraw |= alarm.tick(local.as_ref(), &nvs, &mut speaker)?;
        let point = read_touch(&mut touch)?.map(|raw| {
            let (x, y) = calibration.map(raw);
            (x.clamp(0, WIDTH as i32 - 1), y.clamp(0, HEIGHT as i32 - 1))
        });
        let clock_face = alarm.alert().is_none()
            && !alarm_menu
            && !timer_menu
            && time_editor.is_none()
            && !info_menu
            && setup.is_none()
            && !time_format_menu;
        if clock_face
            && point.is_some_and(|(x, y)| (35..285).contains(&x) && (46..137).contains(&y))
        {
            if !was_pressed {
                digits_pressed_at = Some(Instant::now());
            }
            if digits_pressed_at.is_some_and(|start| start.elapsed() >= TIME_FORMAT_HOLD) {
                time_format_menu = true;
                digits_pressed_at = None;
                redraw = true;
            }
        } else {
            digits_pressed_at = None;
        }
        if !was_pressed {
            if let Some((x, y)) = point {
                if let Some(alert) = alarm.alert() {
                    if alert == Alert::Daily {
                        let (snooze_left, snooze_width) = alarm::SNOOZE_BUTTON;
                        let (stop_left, stop_width) = alarm::STOP_BUTTON;
                        if (alarm::ALERT_Y..alarm::ALERT_Y + alarm::ALERT_HEIGHT as i32)
                            .contains(&y)
                        {
                            if (snooze_left..snooze_left + snooze_width as i32).contains(&x) {
                                redraw |= alarm.snooze(&mut speaker)?;
                            } else if (stop_left..stop_left + stop_width as i32).contains(&x) {
                                alarm.dismiss(&mut speaker)?;
                                redraw = true;
                            }
                        }
                    } else {
                        alarm.dismiss(&mut speaker)?;
                        redraw = true;
                    }
                } else if time_format_menu {
                    if (TIME_FORMAT_BUTTON_Y
                        ..TIME_FORMAT_BUTTON_Y + TIME_FORMAT_BUTTON_HEIGHT as i32)
                        .contains(&y)
                    {
                        for (left, format, _) in TIME_FORMAT_BUTTONS {
                            if (left..left + TIME_FORMAT_BUTTON_WIDTH as i32).contains(&x) {
                                nvs.set_u8(TIME_FORMAT_KEY, u8::from(format))?;
                                twelve_hour = format;
                                time_format_menu = false;
                                redraw = true;
                                break;
                            }
                        }
                    } else if (10..310).contains(&x) && (191..231).contains(&y) {
                        time_format_menu = false;
                        redraw = true;
                    }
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
                } else if info_menu {
                    if (191..231).contains(&y) {
                        let (time_left, time_width) = INFO_TIME_BUTTON;
                        let (back_left, back_width) = INFO_BACK_BUTTON;
                        if (time_left..time_left + time_width as i32).contains(&x) {
                            time_editor = Some(manual_time::Editor::new(local.as_ref()));
                            redraw = true;
                        } else if (back_left..back_left + back_width as i32).contains(&x) {
                            info_menu = false;
                            redraw = true;
                        }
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
                        Some(4) => info_menu = true,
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
                        reconnect::Action::RestartDhcp => {
                            log::warn!("No DHCP address after 45 seconds; restarting DHCP");
                            restart_dhcp(wifi.wifi().sta_netif())?;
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
            let mut count = 0;
            let mut error = None;
            for _ in 0..8 {
                match adc.read_raw() {
                    Ok(raw) => {
                        sum += u32::from(raw);
                        count += 1;
                    }
                    Err(failure) => error = Some(failure),
                }
            }
            let read_error = error.filter(|_| count == 0);
            if read_error != last_light_read_error {
                last_light_read_error = read_error;
                light_error = read_error.map(|error| {
                    let message = format!("ADC read failed on GPIO34: {error}");
                    log::warn!("Ambient light: {message}");
                    message
                });
                if read_error.is_none() {
                    log::info!("Ambient light ADC readings resumed");
                }
            }
            (count > 0).then(|| (sum / count) as u16)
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
                            web_tls::invalidate_saved_identity(&mut nvs)
                                .map_err(|_| "Could not clear the saved web certificate.")?;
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
                        nvs.set_u8(TIME_FORMAT_KEY, u8::from(format))
                            .map_err(|_| "Could not save time format.")?;
                        brightness = index;
                        twelve_hour = format;
                    }
                    Command::Timezone { name } => {
                        let requested =
                            timezone::find(&name).ok_or("Select a supported time zone.")?;
                        if requested.name != zone.name {
                            requested
                                .apply()
                                .map_err(|_| "Could not apply time zone.")?;
                            if let Err(error) = nvs.set_str(timezone::KEY, requested.name) {
                                log::warn!("Could not save time zone: {error}");
                                if let Err(error) = zone.apply() {
                                    log::error!("Could not restore previous time zone: {error}");
                                }
                                return Err("Could not save time zone.");
                            }
                            zone = requested;
                            local = local_time();
                        }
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
                    Command::DigitColors {
                        colors: [hour_tens, hour_ones, minute_tens, minute_ones],
                        colon,
                    } => {
                        let colors = [
                            hour_tens,
                            hour_ones,
                            minute_tens,
                            minute_ones,
                            colon.unwrap_or(clock_colors[4]),
                        ];
                        if colors.iter().any(|&color| color > 0xff_ffff) {
                            return Err("Select valid RGB colors.");
                        }
                        store_clock_colors(&mut nvs, colors)
                            .map_err(|_| "Could not save clock colors.")?;
                        clock_colors = colors;
                        canvas.set_clock_colors(colors);
                    }
                    Command::Alarm {
                        minute,
                        enabled,
                        sound,
                        snooze_minutes,
                        ring_seconds,
                    } => {
                        if minute >= 1440 {
                            return Err("Select a valid alarm time.");
                        }
                        if snooze_minutes.is_some_and(|minutes| {
                            !(1..=alarm::MAX_SNOOZE_MINUTES).contains(&minutes)
                        }) {
                            return Err("Snooze must be between 1 and 60 minutes.");
                        }
                        if ring_seconds.is_some_and(|seconds| {
                            !(1..=alarm::MAX_RING_SECONDS).contains(&seconds)
                        }) {
                            return Err("Alarm duration must be between 1 and 600 seconds.");
                        }
                        alarm
                            .configure(&nvs, minute, enabled, sound, snooze_minutes, ring_seconds)
                            .map_err(|_| "Could not save alarm.")?;
                    }
                    Command::TestAlarm => alarm.ring(Alert::Test),
                    Command::SnoozeAlarm => {
                        if !alarm
                            .snooze(&mut speaker)
                            .map_err(|_| "Could not silence the alarm.")?
                        {
                            return Err("The daily alarm is not sounding.");
                        }
                    }
                    Command::Dismiss => {
                        alarm
                            .dismiss(&mut speaker)
                            .map_err(|_| "Could not stop alert.")?;
                        alarm.cancel_snooze();
                    }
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
                    Command::TimerDefault { seconds } => {
                        if !(1..=timer::MAX_SECONDS).contains(&seconds) {
                            return Err("Enter a duration from 1 second to 99 minutes 59 seconds.");
                        }
                        nvs.set_u16(timer::DEFAULT_KEY, seconds as u16)
                            .map_err(|_| "Could not save the default timer duration.")?;
                        timer.set_default(seconds);
                    }
                    Command::TimerAlertDuration { seconds } => {
                        if !(1..=alarm::MAX_RING_SECONDS).contains(&seconds) {
                            return Err("Timer alert duration must be between 1 and 600 seconds.");
                        }
                        alarm
                            .set_timer_ring_seconds(&nvs, seconds)
                            .map_err(|_| "Could not save timer alert duration.")?;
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
                    Command::FactoryReset => {
                        let _guard = maintenance
                            .try_lock()
                            .map_err(|_| "Firmware update in progress.")?;
                        if verify_boot || reboot_requested.load(Ordering::Acquire) {
                            return Err("Wait for the firmware restart.");
                        }
                        factory::erase_settings().map_err(|error| {
                            log::warn!("Factory reset failed: {error}");
                            "Could not erase settings."
                        })?;
                        reboot_requested.store(true, Ordering::Release);
                    }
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
            snapshot.light_error.clone_from(&light_error);
            snapshot.light_status = light.status();
            snapshot.applied_brightness = applied_brightness;
            snapshot.twelve_hour = twelve_hour;
            snapshot.timezone = zone.name;
            let [hour_tens, hour_ones, minute_tens, minute_ones, colon] = clock_colors;
            snapshot.digit_colors = [hour_tens, hour_ones, minute_tens, minute_ones];
            snapshot.colon_color = colon;
            snapshot.alarm = alarm.settings();
            snapshot.snooze_minutes = alarm.snooze_minutes();
            snapshot.alarm_ring_seconds = alarm.ring_seconds();
            snapshot.snooze_active = alarm.snooze_active();
            snapshot.alarm_ringing = alarm.alert() == Some(Alert::Daily);
            if redraw || alarm_status_at.is_none_or(|last| last.elapsed() >= Duration::from_secs(1))
            {
                let now = unsafe { libc::time(std::ptr::null_mut()) };
                snapshot.next_alarm = alarm.next(
                    now,
                    (now >= 1_700_000_000)
                        .then(|| alarm::local_at(now))
                        .flatten(),
                    twelve_hour,
                );
                alarm_status_at = Some(Instant::now());
            }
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
            snapshot.timer_default = timer.default_seconds();
            snapshot.timer_ring_seconds = alarm.timer_ring_seconds();
            snapshot.timer_done = alarm.alert() == Some(Alert::Timer);
        }
        if let Some((reply, outcome)) = response {
            let _ = reply.send(outcome);
            if restart_after_reply {
                reboot_requested.store(true, Ordering::Release);
            }
        }

        let time_visible = alarm.clock_time_visible();
        if redraw
            || time_visible != last_time_visible
            || ((setup.is_none() || verify_boot) && last_frame.elapsed() >= Duration::from_secs(1))
        {
            if let Some(alert) = alarm.alert() {
                draw_clock(
                    &mut canvas,
                    local.as_ref(),
                    twelve_hour,
                    weather.temperature,
                    indoor.reading(),
                    online,
                    Some((alert, time_visible)),
                );
            } else if time_format_menu {
                draw_time_format(&mut canvas, twelve_hour);
            } else if alarm_menu {
                alarm.draw(&mut canvas);
            } else if timer_menu {
                timer.draw(&mut canvas);
            } else if let Some(editor) = &time_editor {
                editor.draw(&mut canvas);
            } else if info_menu {
                let address = address
                    .filter(|_| web_server.is_some())
                    .map(|ip| ip.to_string());
                let password = web_password.lock().unwrap();
                draw_info(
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
            last_time_visible = time_visible;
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
