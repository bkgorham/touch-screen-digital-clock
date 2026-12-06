mod alarm;
mod ambient;
mod calibration;
mod diagnostics;
mod display_schedule;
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
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use embedded_graphics::{
    draw_target::DrawTarget,
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle},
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
    sntp::{EspSntp, SntpConf},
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
use display_schedule::DisplaySchedule;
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
const ALARM_BELL_COLOR_KEY: &str = "bell-color";
const DEFAULT_ALARM_BELL_COLOR: u32 = 0xffff00;
const STOPWATCH_COLOR_KEY: &str = "stopwatch-color";
const DEFAULT_STOPWATCH_COLOR: u32 = 0xffff00;
const STOPWATCH_PALETTE_INDEX: usize = 15;
const PALETTE: [Rgb565; 16] = [
    BACKGROUND, FOREGROUND, ACCENT, KEY, FOREGROUND, FOREGROUND, FOREGROUND, FOREGROUND,
    FOREGROUND, FOREGROUND, BACKGROUND, BACKGROUND, BACKGROUND, BACKGROUND, BACKGROUND, FOREGROUND,
];
const _: () = assert!(PALETTE.len() <= 16);
const PIXELS_PER_BYTE: usize = 2;
const CLOCK_COLORS_KEY: &str = "clock-colors";
const LEGACY_DIGIT_COLORS_KEY: &str = "digit-colors";
const DEFAULT_CLOCK_COLORS: [u32; 5] = [0xedf6f4; 5];
const WIFI_KEY: &str = "station";
const LIGHT_SETTINGS_KEY: &str = "backlight";
const LEGACY_BRIGHTNESS: [u32; 3] = [15, 65, 100];
const SLIDER_LEFT: i32 = 35;
const SLIDER_RIGHT: i32 = 285;
const INDOOR_MODEL_KEY: &str = "indoor-model";
const ZIP_KEY: &str = "weather-zip";
const TIME_FORMAT_KEY: &str = "12h";
const TIME_FORMAT_HOLD: Duration = Duration::from_millis(750);
const TIME_FORMAT_BUTTONS: [(i32, bool, &str); 2] =
    [(10, true, "12-hour"), (164, false, "24-hour")];
const TIME_FORMAT_BUTTON_WIDTH: u32 = 146;
const TIME_FORMAT_BUTTON_Y: i32 = 90;
const TIME_FORMAT_BUTTON_HEIGHT: u32 = 50;
const CLOCK_BUTTONS: [(i32, u32); 3] = [(10, 97), (112, 96), (213, 97)];
const STOPWATCH_RIGHT: i32 = 58;
const ALARM_BELL_LEFT: i32 = 262;
const ALARM_BELL_BOTTOM: i32 = 45;
const INFO_TIME_BUTTON: (i32, u32) = (10, 146);
const INFO_BACK_BUTTON: (i32, u32) = (164, 146);

struct Canvas {
    pixels: Vec<u8>,
    palette: [Rgb565; PALETTE.len()],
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

    fn set_indexed_pixel(&mut self, x: usize, y: usize, color: u8) {
        let index = y * WIDTH as usize + x;
        let shift = (index % PIXELS_PER_BYTE) * 4;
        let byte = &mut self.pixels[index / PIXELS_PER_BYTE];
        *byte = (*byte & !(0x0f << shift)) | (color << shift);
    }

    fn set_clock_colors(&mut self, colors: [u32; 5]) {
        for (index, color) in colors.into_iter().enumerate() {
            let color = rgb565(color);
            self.palette[4 + index] = color;
            self.palette[10 + index] = Rgb565::new(
                u16::from(color.r()).midpoint(u16::from(BACKGROUND.r())) as u8,
                u16::from(color.g()).midpoint(u16::from(BACKGROUND.g())) as u8,
                u16::from(color.b()).midpoint(u16::from(BACKGROUND.b())) as u8,
            );
        }
    }
}

fn rgb565(color: u32) -> Rgb565 {
    Rgb565::new(
        ((color >> 19) & 31) as u8,
        ((color >> 10) & 63) as u8,
        ((color >> 3) & 31) as u8,
    )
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
        Size::new(WIDTH, HEIGHT)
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
            self.set_indexed_pixel(point.x as usize, point.y as usize, self.color_index(color));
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
    const CELL_WIDTH: usize = 50;
    const CELL_HEIGHT: usize = 65;
    const GLYPH_BYTES: usize = (CELL_WIDTH * CELL_HEIGHT).div_ceil(4);
    const GLYPHS: &[u8; 12 * GLYPH_BYTES] = include_bytes!("clock-digits.bin");
    const LEFT: usize = (WIDTH as usize - 5 * CELL_WIDTH) / 2;
    const TOP: usize = 65;
    for (position, (character, color)) in digits.bytes().zip([4, 5, 8, 6, 7]).enumerate() {
        let glyph = match character {
            b'0'..=b'9' => usize::from(character - b'0'),
            b':' => 10,
            b'-' => 11,
            _ => continue,
        };
        let bitmap = &GLYPHS[glyph * GLYPH_BYTES..][..GLYPH_BYTES];
        for pixel in 0..CELL_WIDTH * CELL_HEIGHT {
            let coverage = (bitmap[pixel / 4] >> (pixel % 4 * 2)) & 3;
            if coverage != 0 {
                let ink = if coverage == 1 { color + 6 } else { color };
                canvas.set_indexed_pixel(
                    LEFT + position * CELL_WIDTH + pixel % CELL_WIDTH,
                    TOP + pixel / CELL_WIDTH,
                    ink,
                );
            }
        }
    }
}

// Keep clock drawing out of the main loop’s stack frame.
#[inline(never)]
fn draw_clock(
    canvas: &mut Canvas,
    local: Option<&libc::tm>,
    twelve_hour: bool,
    outdoor: Option<weather::Reading>,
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
    let mut conditions = match (indoor, outdoor) {
        (Some(room), Some(outside)) => format!(
            "In {} F {}% | Out {} F",
            room.fahrenheit(),
            room.humidity(),
            outside.temperature,
        ),
        (Some(room), None) => format!("Inside {} F  {}% RH", room.fahrenheit(), room.humidity()),
        (None, Some(outside)) => format!("Outside {} F", outside.temperature),
        (None, None) if !wifi_connected => "Wi-Fi disconnected".into(),
        _ => String::new(),
    };
    if let Some(humidity) = outdoor.and_then(|reading| reading.humidity) {
        use std::fmt::Write;
        let suffix = if indoor.is_some() { "" } else { " RH" };
        let _ = write!(conditions, " {humidity}%{suffix}");
    }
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
    for ((x, width), name) in CLOCK_BUTTONS.into_iter().zip(["Display", "Wi-Fi", "Info"]) {
        key(canvas, x, 191, width, 40, name, KEY);
    }
}

fn draw_stopwatch(canvas: &mut Canvas) {
    let color = canvas.palette[STOPWATCH_PALETTE_INDEX];
    let stroke = PrimitiveStyle::with_stroke(color, 2);
    Circle::new(Point::new(20, 17), 18)
        .into_styled(stroke)
        .draw(canvas)
        .unwrap();
    for (start, end) in [
        ((25, 12), (32, 12)),
        ((29, 12), (29, 17)),
        ((29, 26), (29, 21)),
        ((29, 26), (33, 28)),
    ] {
        Line::new(Point::new(start.0, start.1), Point::new(end.0, end.1))
            .into_styled(stroke)
            .draw(canvas)
            .unwrap();
    }
}

fn draw_alarm_bell(canvas: &mut Canvas, enabled: bool) {
    let color = canvas.palette[9];
    let outline = [
        (283, 28),
        (285, 25),
        (286, 19),
        (288, 16),
        (291, 15),
        (294, 16),
        (296, 19),
        (297, 25),
        (299, 28),
        (283, 28),
    ];
    for pair in outline.windows(2) {
        let [(x1, y1), (x2, y2)] = [pair[0], pair[1]];
        Line::new(Point::new(x1, y1), Point::new(x2, y2))
            .into_styled(PrimitiveStyle::with_stroke(color, 2))
            .draw(canvas)
            .unwrap();
    }
    Circle::new(Point::new(289, 30), 4)
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(canvas)
        .unwrap();
    if !enabled {
        let slash = Line::new(Point::new(282, 14), Point::new(300, 32));
        slash
            .into_styled(PrimitiveStyle::with_stroke(BACKGROUND, 4))
            .draw(canvas)
            .unwrap();
        slash
            .into_styled(PrimitiveStyle::with_stroke(color, 2))
            .draw(canvas)
            .unwrap();
    }
}

#[derive(Clone, Copy)]
struct LightSettings {
    automatic: bool,
    percent: u32,
}

impl LightSettings {
    fn load(nvs: &EspDefaultNvs) -> Result<Self> {
        if let Some(saved) = nvs.get_u16(LIGHT_SETTINGS_KEY)? {
            let percent = u32::from(saved & 0xff);
            if percent <= 100 {
                return Ok(Self {
                    automatic: saved & 0x100 != 0,
                    percent,
                });
            }
        }
        let index = nvs.get_u8("brightness")?.unwrap_or(1);
        Ok(Self {
            automatic: nvs.get_u8(ambient::ENABLED_KEY)?.unwrap_or(0) != 0,
            percent: LEGACY_BRIGHTNESS
                .get(usize::from(index))
                .copied()
                .unwrap_or(65),
        })
    }

    fn save(self, nvs: &mut EspDefaultNvs) -> Result<()> {
        nvs.set_u16(
            LIGHT_SETTINGS_KEY,
            (u16::from(self.automatic) << 8) | self.percent as u16,
        )?;
        Ok(())
    }

    fn draw(self, canvas: &mut Canvas, calculated: Option<u32>, applied: u32, scheduled: bool) {
        canvas.reset(BACKGROUND);
        label(canvas, 160, 30, "Display", ACCENT, true);
        key(
            canvas,
            10,
            54,
            300,
            42,
            if self.automatic {
                "Auto: On"
            } else {
                "Auto: Off"
            },
            if self.automatic { ACCENT } else { KEY },
        );
        if self.automatic {
            let target = calculated.map_or_else(
                || "Auto target: unavailable".to_owned(),
                |percent| format!("Auto target: {percent}%"),
            );
            label(canvas, 160, 124, &target, FOREGROUND, true);
            label(
                canvas,
                160,
                154,
                &format!("Current backlight: {applied}%"),
                FOREGROUND,
                false,
            );
        } else {
            label(
                canvas,
                160,
                124,
                &format!("Manual brightness: {}%", self.percent),
                FOREGROUND,
                true,
            );
            Line::new(Point::new(SLIDER_LEFT, 151), Point::new(SLIDER_RIGHT, 151))
                .into_styled(PrimitiveStyle::with_stroke(KEY, 6))
                .draw(canvas)
                .unwrap();
            let knob = SLIDER_LEFT + (SLIDER_RIGHT - SLIDER_LEFT) * self.percent as i32 / 100;
            key(canvas, knob - 8, 139, 16, 24, "", ACCENT);
        }
        key(
            canvas,
            10,
            165,
            300,
            23,
            if scheduled {
                "Off schedule: On"
            } else {
                "Off schedule: Off"
            },
            KEY,
        );
        key(canvas, 10, 191, 146, 40, "Cancel", KEY);
        key(canvas, 164, 191, 146, 40, "Save", ACCENT);
    }
}

const SCHEDULE_ADJUSTMENTS: [(i32, &str, i32, i32); 4] = [
    (10, "-Hour", -1, 0),
    (86, "+Hour", 1, 0),
    (162, "-Min", 0, -1),
    (238, "+Min", 0, 1),
];

fn draw_display_schedule(
    canvas: &mut Canvas,
    draft: DisplaySchedule,
    twelve_hour: bool,
    save_failed: bool,
) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 24, "Display off schedule", ACCENT, true);
    key(
        canvas,
        10,
        33,
        300,
        35,
        if draft.enabled {
            "Schedule: On"
        } else {
            "Schedule: Off"
        },
        if draft.enabled { ACCENT } else { KEY },
    );
    for (title, minute, y) in [("Off", draft.off, 90), ("On", draft.on, 145)] {
        let hour = minute / 60;
        let text = if twelve_hour {
            format!(
                "{title} {}:{:02} {}",
                (hour + 11) % 12 + 1,
                minute % 60,
                if hour < 12 { "AM" } else { "PM" }
            )
        } else {
            format!("{title} {hour:02}:{:02}", minute % 60)
        };
        label(canvas, 160, y, &text, FOREGROUND, true);
        for (x, name, _, _) in SCHEDULE_ADJUSTMENTS {
            key(canvas, x, y + 7, 72, 30, name, KEY);
        }
    }
    key(canvas, 10, 191, 146, 40, "Cancel", KEY);
    key(
        canvas,
        164,
        191,
        146,
        40,
        if !draft.valid() {
            "Times match"
        } else if save_failed {
            "Save failed"
        } else {
            "Save"
        },
        if draft.valid() { ACCENT } else { KEY },
    );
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
        &format!(
            "{}  |  Running: {}",
            env!("CARGO_PKG_VERSION"),
            update::running_partition_label().unwrap_or("unknown")
        ),
        FOREGROUND,
        false,
    );
    for ((x, width), name) in [(INFO_TIME_BUTTON, "Set time"), (INFO_BACK_BUTTON, "Back")] {
        key(canvas, x, 191, width, 40, name, KEY);
    }
}

// ESP-IDF's FreeRTOS port reports the high-water mark in bytes.
fn task_stack_headroom() -> u32 {
    unsafe { esp_idf_svc::sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut()) }
}

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let booted_at = Instant::now();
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
    let diagnostics = diagnostics::Diagnostics::load(&nvs, reset_reason);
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
    let last_sync = Arc::new(Mutex::new(None));
    let mut rssi = None;
    let mut rssi_sampled = None;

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
    let mut light_settings = LightSettings::load(&nvs)?;
    let mut display_schedule = nvs
        .get_u32(display_schedule::KEY)?
        .and_then(DisplaySchedule::unpack)
        .unwrap_or_default();
    let mut light = ambient::Ambient::new(
        light_settings.automatic,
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
    // SC8002B shutdown is active high. Release the line for the external pull-up.
    let mut amp_shutdown = PinDriver::output_od(pins.gpio22)?;
    amp_shutdown.set_high()?;
    let mut alarm = Alarm::load(&nvs)?;
    let mut alarm_menu = false;
    let mut timer = Timer::new(nvs.get_u16(timer::DEFAULT_KEY)?);
    let mut timer_presets: [timer::Preset; 3] = nvs
        .get_str(timer::PRESETS_KEY, &mut [0; 320])
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str::<[timer::Preset; 3]>(value).ok())
        .filter(|presets| presets.iter().all(timer::Preset::valid))
        .unwrap_or_else(timer::default_presets);
    let mut presets_menu = false;
    let mut timer_menu = false;
    let mut alarm_status_at: Option<Instant> = None;
    let mut info_menu = false;
    let mut time_editor: Option<manual_time::Editor> = None;
    let mut zip_buffer = [0; 6];
    let zip = nvs
        .get_str(ZIP_KEY, &mut zip_buffer)?
        .filter(|zip| weather::valid_zip(zip))
        .unwrap_or_default();
    let mut weather = Weather::new(zip.to_owned(), nvs.get_u16(weather::REFRESH_KEY)?);
    let mut bell_color = nvs
        .get_u32(ALARM_BELL_COLOR_KEY)?
        .filter(|&color| color <= 0xff_ffff)
        .unwrap_or(DEFAULT_ALARM_BELL_COLOR);
    let mut stopwatch_color = nvs
        .get_u32(STOPWATCH_COLOR_KEY)?
        .filter(|&color| color <= 0xff_ffff)
        .unwrap_or(DEFAULT_STOPWATCH_COLOR);
    let web_requests = web::Mailbox::default();
    let status = Arc::new(Mutex::new(Status {
        diagnostics,
        timer_presets: timer_presets.to_vec(),
        timezone: zone.name,
        bell_color,
        stopwatch_color,
        display_schedule: (
            display_schedule.enabled,
            display_schedule.off,
            display_schedule.on,
            display_schedule.wake_seconds,
        ),
        timer_default: timer.default_seconds(),
        timer_ring_seconds: alarm.timer_ring_seconds(),
        ..Status::default()
    }));
    let mut web_server = None;
    let reboot_requested = Arc::new(AtomicBool::new(false));
    let maintenance = Arc::new(Mutex::new(()));
    let mut reboot_started = None;
    let mut web_retry = None;
    let mut twelve_hour = nvs.get_u8(TIME_FORMAT_KEY)?.unwrap_or(1) != 0;
    let mut applied_brightness = if light_settings.percent == 0 {
        15
    } else {
        light_settings.percent
    };
    set_backlight(&mut backlight, applied_brightness)?;

    let mut clock_colors = load_clock_colors(&nvs)?;
    let mut canvas = Canvas {
        palette: PALETTE,
        pixels: vec![0; (WIDTH * HEIGHT) as usize / PIXELS_PER_BYTE],
    };
    canvas.set_clock_colors(clock_colors);
    canvas.palette[9] = rgb565(bell_color);
    canvas.palette[STOPWATCH_PALETTE_INDEX] = rgb565(stopwatch_color);
    let mut present = |canvas: &Canvas| {
        display
            .fill_contiguous(&canvas.bounding_box(), canvas.colors())
            .map_err(|error| anyhow!("write LCD: {error:?}"))
    };

    let calibration = calibrate_touch(&mut touch, &mut nvs, &mut canvas, &mut present)?;

    let mut saved_buffer = [0; 97];
    let mut configured = nvs
        .get_str(WIFI_KEY, &mut saved_buffer)?
        .and_then(|saved| saved.split_once('\n'))
        .is_some();
    // Let the reconnect loop restore the saved network without blocking clock startup.
    let mut setup = (!configured).then(Setup::default);
    let mut replacing_wifi = false;
    log::info!("Saved Wi-Fi configuration present: {configured}");

    let mut verify_boot = update::pending_verification().unwrap_or_else(|error| {
        log::warn!("Could not check OTA boot state: {error}");
        false
    });
    let health_since = Instant::now();
    let mut frames = 0;
    let mut recorded_image = false;
    let mut was_pressed = false;
    let mut digits_pressed_at: Option<Instant> = None;
    let mut time_format_menu = false;
    let mut light_menu: Option<LightSettings> = None;
    let mut schedule_menu: Option<DisplaySchedule> = None;
    let mut schedule_save_failed = false;
    let mut dragging_slider = false;
    let mut wake_until = None;
    let mut was_scheduled_off = false;
    let mut redraw = true;
    let mut last_frame = Instant::now();
    let mut last_time_visible = true;
    let mut reconnect = reconnect::Reconnect::new(Instant::now());
    let mut sntp_attempt = None;
    let mut last_stack_sample = Instant::now();
    let mut last_stack = None;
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
        redraw |= alarm.tick(local.as_ref(), &nvs, &mut speaker, &mut amp_shutdown)?;
        let point = read_touch(&mut touch)?.map(|raw| {
            let (x, y) = calibration.map(raw);
            (x.clamp(0, WIDTH as i32 - 1), y.clamp(0, HEIGHT as i32 - 1))
        });
        if point.is_some() && !was_pressed && applied_brightness == 0 {
            let scheduled_off = display_schedule.active(
                local
                    .as_ref()
                    .map(|time| (time.tm_hour * 60 + time.tm_min) as u16),
            );
            wake_until = Some(display_schedule::wake_deadline(
                Instant::now(),
                scheduled_off,
                display_schedule.wake_seconds,
            ));
            if scheduled_off {
                log::info!(
                    "Display backlight temporarily awake for {} seconds",
                    display_schedule.wake_seconds
                );
            }
            redraw = true;
            was_pressed = true;
        }
        if alarm.alert().is_some() || point.is_none() || schedule_menu.is_some() {
            dragging_slider = false;
        } else if let (Some(draft), Some((x, y))) = (&mut light_menu, point) {
            if !draft.automatic
                && (dragging_slider
                    || (!was_pressed && (15..305).contains(&x) && (132..164).contains(&y)))
            {
                dragging_slider = true;
                let width = SLIDER_RIGHT - SLIDER_LEFT;
                let percent =
                    ((x.clamp(SLIDER_LEFT, SLIDER_RIGHT) - SLIDER_LEFT) * 100 + width / 2) / width;
                if draft.percent != percent as u32 {
                    draft.percent = percent as u32;
                    redraw = true;
                }
            }
        }
        let clock_face = alarm.alert().is_none()
            && !alarm_menu
            && !timer_menu
            && time_editor.is_none()
            && !info_menu
            && setup.is_none()
            && !time_format_menu
            && light_menu.is_none();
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
                } else if let Some(draft) = &mut schedule_menu {
                    if (10..310).contains(&x) && (33..68).contains(&y) {
                        draft.enabled = !draft.enabled;
                        schedule_save_failed = false;
                        redraw = true;
                    } else if (97..127).contains(&y) || (152..182).contains(&y) {
                        let minute = if y < 127 {
                            &mut draft.off
                        } else {
                            &mut draft.on
                        };
                        for (left, _, hour_delta, minute_delta) in SCHEDULE_ADJUSTMENTS {
                            if (left..left + 72).contains(&x) {
                                let hour = (i32::from(*minute / 60) + hour_delta).rem_euclid(24);
                                let minutes =
                                    (i32::from(*minute % 60) + minute_delta).rem_euclid(60);
                                *minute = (hour * 60 + minutes) as u16;
                                schedule_save_failed = false;
                                redraw = true;
                                break;
                            }
                        }
                    } else if (191..231).contains(&y) {
                        if (10..156).contains(&x) {
                            schedule_menu = None;
                            redraw = true;
                        } else if (164..310).contains(&x) && draft.valid() {
                            match nvs.set_u32(display_schedule::KEY, draft.pack()) {
                                Ok(()) => {
                                    display_schedule = *draft;
                                    schedule_menu = None;
                                }
                                Err(error) => {
                                    log::warn!("Could not save display schedule: {error}");
                                    schedule_save_failed = true;
                                }
                            }
                            redraw = true;
                        }
                    }
                } else if let Some(draft) = &mut light_menu {
                    if (10..310).contains(&x) && (54..96).contains(&y) {
                        draft.automatic = !draft.automatic;
                        redraw = true;
                    } else if (10..310).contains(&x) && (165..188).contains(&y) {
                        schedule_menu = Some(display_schedule);
                        schedule_save_failed = false;
                        redraw = true;
                    } else if (191..231).contains(&y) {
                        if (10..156).contains(&x) {
                            light_menu = None;
                            redraw = true;
                        } else if (164..310).contains(&x) {
                            draft.save(&mut nvs)?;
                            light_settings = *draft;
                            light.enabled = light_settings.automatic;
                            light_menu = None;
                            if !display_schedule.active(
                                local
                                    .as_ref()
                                    .map(|time| (time.tm_hour * 60 + time.tm_min) as u16),
                            ) {
                                wake_until = None;
                            }
                            redraw = true;
                        }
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
                    alarm_menu = !alarm.tap(x, y, twelve_hour, &nvs)?;
                    redraw = true;
                } else if timer_menu {
                    if presets_menu {
                        if (10..102).contains(&x) && (191..231).contains(&y) {
                            presets_menu = false;
                        } else if let Some(index) = timer::preset_at(x, y) {
                            timer.start(timer_presets[index].seconds);
                            presets_menu = false;
                        }
                    } else if timer.state().0 == "Ready"
                        && (111..205).contains(&x)
                        && (191..231).contains(&y)
                    {
                        presets_menu = true;
                    } else {
                        timer_menu = !timer.tap(x, y);
                    }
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
                } else if (0..STOPWATCH_RIGHT).contains(&x) && (0..ALARM_BELL_BOTTOM).contains(&y) {
                    timer_menu = true;
                    redraw = true;
                } else if (ALARM_BELL_LEFT..WIDTH as i32).contains(&x)
                    && (0..ALARM_BELL_BOTTOM).contains(&y)
                {
                    alarm_menu = true;
                    redraw = true;
                } else if (191..231).contains(&y) {
                    match CLOCK_BUTTONS
                        .iter()
                        .position(|&(left, width)| (left..left + width as i32).contains(&x))
                    {
                        Some(0) => light_menu = Some(light_settings),
                        Some(1) => {
                            setup = Some(Setup::default());
                            replacing_wifi = false;
                        }
                        Some(2) => info_menu = true,
                        _ => {}
                    }
                    redraw = true;
                }
            }
        }
        was_pressed = point.is_some();

        let now = Instant::now();
        if now.duration_since(last_stack_sample) >= Duration::from_secs(5) {
            last_stack_sample = now;
            let free_stack = task_stack_headroom();
            if last_stack.is_none_or(|previous| free_stack < previous) {
                log::info!("Main task minimum free stack: {free_stack} bytes");
                last_stack = Some(free_stack);
            }
        }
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
        if !online {
            rssi = None;
            rssi_sampled = None;
        } else if rssi_sampled.is_none_or(|at| now.duration_since(at) >= Duration::from_secs(5)) {
            rssi = wifi
                .wifi_mut()
                .driver_mut()
                .get_ap_info()
                .ok()
                .map(|ap| ap.signal_strength);
            rssi_sampled = Some(now);
        }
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
            let sync = Arc::clone(&last_sync);
            match EspSntp::new_with_callback(&SntpConf::default(), move |time| {
                *sync.lock().unwrap() = Some(time.as_secs());
            }) {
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
        let command = web_requests
            .try_lock()
            .ok()
            .and_then(|mut pending| pending.take());
        if let Some((command, reply)) = command {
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
                        if percent > 100 {
                            return Err("Brightness must be from 0 to 100.");
                        }
                        let settings = LightSettings {
                            percent,
                            ..light_settings
                        };
                        settings
                            .save(&mut nvs)
                            .map_err(|_| "Could not save brightness.")?;
                        light_settings = settings;
                        nvs.set_u8(TIME_FORMAT_KEY, u8::from(format))
                            .map_err(|_| "Could not save time format.")?;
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
                        let settings = LightSettings {
                            automatic: enabled,
                            ..light_settings
                        };
                        settings
                            .save(&mut nvs)
                            .map_err(|_| "Could not save automatic dimming.")?;
                        light_settings = settings;
                        light.enabled = enabled;
                    }
                    Command::DisplaySchedule {
                        enabled,
                        off,
                        on,
                        wake_seconds,
                    } => {
                        let schedule = DisplaySchedule {
                            enabled,
                            off,
                            on,
                            wake_seconds: wake_seconds.unwrap_or(display_schedule.wake_seconds),
                        };
                        if !(1..=display_schedule::MAX_WAKE_SECONDS)
                            .contains(&schedule.wake_seconds)
                        {
                            return Err("Wake duration must be between 1 and 300 seconds.");
                        }
                        if !schedule.valid() {
                            return Err(
                                "Enter valid, different off and on times for an enabled schedule.",
                            );
                        }
                        nvs.set_u32(display_schedule::KEY, schedule.pack())
                            .map_err(|_| "Could not save display schedule.")?;
                        display_schedule = schedule;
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
                        bell_color: requested_bell_color,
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
                        if requested_bell_color.is_some_and(|color| color > 0xff_ffff) {
                            return Err("Select a valid RGB bell color.");
                        }
                        alarm
                            .configure(&nvs, minute, enabled, sound, snooze_minutes, ring_seconds)
                            .map_err(|_| "Could not save alarm.")?;
                        if let Some(color) =
                            requested_bell_color.filter(|&color| color != bell_color)
                        {
                            nvs.set_u32(ALARM_BELL_COLOR_KEY, color)
                                .map_err(|_| "Could not save bell color.")?;
                            bell_color = color;
                            canvas.palette[9] = rgb565(color);
                        }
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
                    Command::WeatherRefresh { minutes } => {
                        if !weather::REFRESH_RANGE.contains(&minutes) {
                            return Err("Enter a weather refresh interval from 15 to 240 minutes.");
                        }
                        nvs.set_u16(weather::REFRESH_KEY, minutes)
                            .map_err(|_| "Could not save the weather refresh interval.")?;
                        weather.refresh_minutes = minutes;
                    }
                    Command::TimerPresets { presets } => {
                        if !presets.iter().all(timer::Preset::valid) {
                            return Err("Use 1–12 printable ASCII characters and a duration from 00:01 to 99:59 for each preset.");
                        }
                        let encoded = serde_json::to_string(&presets)
                            .map_err(|_| "Could not encode timer presets.")?;
                        nvs.set_str(timer::PRESETS_KEY, &encoded)
                            .map_err(|_| "Could not save timer presets.")?;
                        status.lock().unwrap().timer_presets = presets.to_vec();
                        timer_presets = presets;
                    }
                    Command::TimerDefault { seconds } => {
                        if !(1..=timer::MAX_SECONDS).contains(&seconds) {
                            return Err("Enter a duration from 1 second to 99 minutes 59 seconds.");
                        }
                        nvs.set_u16(timer::DEFAULT_KEY, seconds as u16)
                            .map_err(|_| "Could not save the default timer duration.")?;
                        timer.set_default(seconds);
                    }
                    Command::TimerAlertDuration {
                        seconds,
                        stopwatch_color: requested_color,
                    } => {
                        if !(1..=alarm::MAX_RING_SECONDS).contains(&seconds) {
                            return Err("Timer alert duration must be between 1 and 600 seconds.");
                        }
                        if requested_color.is_some_and(|color| color > 0xff_ffff) {
                            return Err("Select a valid RGB stopwatch color.");
                        }
                        alarm
                            .set_timer_ring_seconds(&nvs, seconds)
                            .map_err(|_| "Could not save timer alert duration.")?;
                        if let Some(color) =
                            requested_color.filter(|&color| color != stopwatch_color)
                        {
                            nvs.set_u32(STOPWATCH_COLOR_KEY, color)
                                .map_err(|_| "Could not save stopwatch color.")?;
                            stopwatch_color = color;
                            canvas.palette[STOPWATCH_PALETTE_INDEX] = rgb565(color);
                        }
                    }
                    Command::TimerStart { seconds } => {
                        presets_menu = false;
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
        let calculated_brightness = light.calculated_brightness();
        let automatic_target = calculated_brightness.filter(|_| light.enabled);
        let next_brightness = match automatic_target {
            Some(target) if light_sampled => {
                target.clamp(applied_brightness.saturating_sub(4), applied_brightness + 4)
            }
            Some(_) => applied_brightness,
            None => light_settings.percent,
        };
        let schedule_active = display_schedule.active(
            local
                .as_ref()
                .map(|time| (time.tm_hour * 60 + time.tm_min) as u16),
        );
        if schedule_active != was_scheduled_off {
            log::info!("Display scheduled off: {schedule_active}");
            was_scheduled_off = schedule_active;
        }
        let now = Instant::now();
        let alert_active = alarm.alert().is_some();
        let preview_brightness = match light_menu {
            Some(draft) if !alert_active && schedule_menu.is_none() && !draft.automatic => {
                draft.percent.max(15)
            }
            _ if schedule_active => automatic_target.unwrap_or(light_settings.percent),
            _ => next_brightness,
        };
        // Scheduling only controls backlight PWM. Touch, network and clock tasks stay active.
        let next_brightness = display_schedule::scheduled_backlight(
            schedule_active,
            now,
            wake_until,
            alert_active,
            preview_brightness,
        )
        .unwrap_or_else(|| {
            if preview_brightness == 0
                && (light_menu.is_some()
                    || alert_active
                    || wake_until.is_some_and(|until| now < until))
            {
                15
            } else {
                preview_brightness
            }
        });
        if next_brightness != applied_brightness {
            set_backlight(&mut backlight, next_brightness)?;
            applied_brightness = next_brightness;
        }
        if web_server.is_some() {
            let mut snapshot = status.lock().unwrap();
            snapshot.diagnostics.uptime_seconds = booted_at.elapsed().as_secs();
            snapshot.diagnostics.last_sync = *last_sync.lock().unwrap();
            snapshot.diagnostics.rssi = rssi;
            snapshot.diagnostics.wifi = match link {
                reconnect::Link::Stopped => "Stopped",
                reconnect::Link::Disconnected => "Disconnected",
                reconnect::Link::WaitingForAddress => "Waiting for address",
                reconnect::Link::Online => "Online",
            };
            snapshot.hostname.clone_from(&hostname);
            snapshot.address = address;
            snapshot.brightness = light_settings.percent;
            snapshot.display_schedule = (
                display_schedule.enabled,
                display_schedule.off,
                display_schedule.on,
                display_schedule.wake_seconds,
            );
            snapshot.display_schedule_active = schedule_active;
            snapshot.auto_light = light.enabled;
            snapshot.light_raw = light.raw;
            snapshot.light_dark = light.dark;
            snapshot.light_bright = light.bright;
            snapshot.light_error.clone_from(&light_error);
            snapshot.light_status = light.status();
            snapshot.applied_brightness = applied_brightness;
            snapshot.automatic_target = automatic_target;
            snapshot.twelve_hour = twelve_hour;
            snapshot.timezone = zone.name;
            let [hour_tens, hour_ones, minute_tens, minute_ones, colon] = clock_colors;
            snapshot.digit_colors = [hour_tens, hour_ones, minute_tens, minute_ones];
            snapshot.colon_color = colon;
            snapshot.alarm = alarm.settings();
            snapshot.bell_color = bell_color;
            snapshot.stopwatch_color = stopwatch_color;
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
            snapshot.temperature = weather.reading.map(|reading| reading.temperature);
            snapshot.outdoor_humidity = weather.reading.and_then(|reading| reading.humidity);
            snapshot.weather = weather.status;
            snapshot.weather_refresh_minutes = weather.refresh_minutes;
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
            reply.complete(outcome);
            if restart_after_reply {
                reboot_requested.store(true, Ordering::Release);
            }
        }

        let time_visible = alarm.clock_time_visible();
        if redraw
            || time_visible != last_time_visible
            || ((setup.is_none() || !recorded_image)
                && last_frame.elapsed() >= Duration::from_secs(1))
        {
            if let Some(alert) = alarm.alert() {
                draw_clock(
                    &mut canvas,
                    local.as_ref(),
                    twelve_hour,
                    weather.reading,
                    indoor.reading(),
                    online,
                    Some((alert, time_visible)),
                );
            } else if let Some(draft) = schedule_menu {
                draw_display_schedule(&mut canvas, draft, twelve_hour, schedule_save_failed);
            } else if let Some(draft) = light_menu {
                draft.draw(
                    &mut canvas,
                    calculated_brightness,
                    applied_brightness,
                    display_schedule.enabled,
                );
            } else if time_format_menu {
                draw_time_format(&mut canvas, twelve_hour);
            } else if alarm_menu {
                alarm.draw(&mut canvas, twelve_hour);
            } else if timer_menu {
                if presets_menu {
                    timer::draw_presets(&mut canvas, &timer_presets);
                } else {
                    timer.draw(&mut canvas);
                }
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
                    weather.reading,
                    indoor.reading(),
                    online,
                    None,
                );
                draw_stopwatch(&mut canvas);
                draw_alarm_bell(&mut canvas, alarm.settings().1);
            }
            present(&canvas)?;
            last_frame = Instant::now();
            last_time_visible = time_visible;
            frames = (frames + 1).min(3);
            redraw = false;
        }
        if verify_boot && frames >= 3 && health_since.elapsed() >= Duration::from_secs(3) {
            verify_boot = false;
            match update::confirm_running() {
                Ok(()) => log::info!("OTA startup check passed"),
                Err(error) => {
                    recorded_image = true;
                    log::warn!("Could not confirm OTA firmware: {error}");
                }
            }
        }
        if !verify_boot
            && !recorded_image
            && frames >= 3
            && health_since.elapsed() >= Duration::from_secs(3)
        {
            recorded_image = true;
            if !reboot_requested.load(Ordering::Acquire) {
                status
                    .lock()
                    .unwrap()
                    .diagnostics
                    .record_healthy_image(&mut nvs);
            }
        }
        thread::sleep(Duration::from_millis(30));
    }
}
