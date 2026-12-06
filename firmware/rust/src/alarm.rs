use std::{
    mem::MaybeUninit,
    time::{Duration, Instant},
};

use anyhow::Result;
use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    prelude::*,
    text::{Alignment, Text},
};
use esp_idf_svc::{
    hal::{
        gpio::{Gpio22, Output, PinDriver},
        ledc::LedcDriver,
    },
    nvs::EspDefaultNvs,
};

use crate::{
    setup::{key, label},
    Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY,
};

pub(crate) const MAX_SNOOZE_MINUTES: u8 = 60;
const DEFAULT_SNOOZE_MINUTES: u8 = 9;
pub(crate) const MAX_RING_SECONDS: u16 = 600;
const DEFAULT_RING_SECONDS: u16 = 30;
const DEFAULT_TIMER_RING_SECONDS: u16 = 6;
const AMPLIFIER_WAKE_TIME: Duration = Duration::from_millis(350);
const TIMER_RING_SECONDS_KEY: &str = "timer-alert";
const RING_SECONDS_KEY: &str = "alarm-duration";
const LAST_OCCURRENCE_KEY: &str = "alarm-last";
const SNOOZE_KEY: &str = "alarm-snooze";
pub(crate) const SNOOZE_BUTTON: (i32, u32) = (10, 146);
pub(crate) const STOP_BUTTON: (i32, u32) = (164, 146);
pub(crate) const ALERT_Y: i32 = 191;
pub(crate) const ALERT_HEIGHT: u32 = 40;

const TIME_PANEL: (i32, i32, u32, u32) = (10, 38, 300, 92);
const TIME_KEYS: [(i32, &str); 4] = [
    (10, "Hour -"),
    (85, "Hour +"),
    (160, "Min -"),
    (235, "Min +"),
];

fn draw_time(canvas: &mut Canvas, minute: u16, twelve_hour: bool) {
    let hour = minute / 60;
    let display_hour = if twelve_hour {
        (hour + 11) % 12 + 1
    } else {
        hour
    };
    Text::with_alignment(
        &format!("{display_hour:02}:{:02}", minute % 60),
        Point::new(160, 91),
        MonoTextStyle::new(&FONT_10X20, FOREGROUND),
        Alignment::Center,
    )
    .draw(canvas)
    .unwrap();
    if twelve_hour {
        label(
            canvas,
            160,
            122,
            if hour < 12 { "AM" } else { "PM" },
            FOREGROUND,
            true,
        );
    }
}

struct TimeEditor {
    minute: u16,
    save_failed: bool,
}

impl TimeEditor {
    pub(crate) fn draw(&self, canvas: &mut Canvas, twelve_hour: bool) {
        canvas.reset(BACKGROUND);
        label(canvas, 160, 24, "Set alarm time", ACCENT, true);
        draw_time(canvas, self.minute, twelve_hour);
        if twelve_hour {
            key(canvas, 10, 111, 93, 25, "AM / PM", KEY);
        }
        for (x, text) in TIME_KEYS {
            key(canvas, x, 144, 72, 36, text, KEY);
        }
        key(canvas, 10, 191, 146, 40, "Cancel", KEY);
        key(
            canvas,
            164,
            191,
            146,
            40,
            if self.save_failed {
                "Retry save"
            } else {
                "Save"
            },
            ACCENT,
        );
    }

    pub(crate) fn tap(
        &mut self,
        x: i32,
        y: i32,
        twelve_hour: bool,
        alarm: &mut Alarm,
        nvs: &EspDefaultNvs,
    ) -> bool {
        if (191..231).contains(&y) {
            match x {
                10..=155 => return true,
                164..=309 => match alarm.set_time(nvs, self.minute) {
                    Ok(()) => return true,
                    Err(error) => {
                        log::warn!("Could not save the alarm time: {error}");
                        self.save_failed = true;
                    }
                },
                _ => {}
            }
        } else if twelve_hour && (10..103).contains(&x) && (111..136).contains(&y) {
            self.minute = (self.minute + 720) % 1440;
            self.save_failed = false;
        } else if (144..180).contains(&y) {
            let hour = self.minute / 60;
            let minute = self.minute % 60;
            self.minute = match x {
                10..=81 => (hour + 23) % 24 * 60 + minute,
                85..=156 => (hour + 1) % 24 * 60 + minute,
                160..=231 => hour * 60 + (minute + 59) % 60,
                235..=306 => hour * 60 + (minute + 1) % 60,
                _ => return false,
            };
            self.save_failed = false;
        }
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alert {
    Daily,
    Test,
    Timer,
}

pub(crate) fn local_at(timestamp: libc::time_t) -> Option<libc::tm> {
    let mut local = MaybeUninit::<libc::tm>::uninit();
    if unsafe { libc::localtime_r(&timestamp, local.as_mut_ptr()) }.is_null() {
        return None;
    }
    Some(unsafe { local.assume_init() })
}

fn day_id(local: &libc::tm) -> i32 {
    local.tm_year * 400 + local.tm_yday
}

fn occurrence_id(local: &libc::tm, minute: u16) -> i32 {
    day_id(local) * 1440 + i32::from(minute)
}

fn next_daily(
    now: libc::time_t,
    today: libc::tm,
    minute: u16,
    last_occurrence: i32,
) -> Option<libc::time_t> {
    for days in 0..=1 {
        let mut day = today;
        if days != 0 {
            day.tm_mday += days;
            day.tm_hour = 12;
            day.tm_isdst = -1;
            let noon = unsafe { libc::mktime(&mut day) };
            day = local_at(noon)?;
        }
        if occurrence_id(&day, minute) == last_occurrence {
            continue;
        }
        let hour = i32::from(minute / 60);
        let minute = i32::from(minute % 60);
        let upcoming = [-1, 0, 1]
            .into_iter()
            .filter_map(|dst| {
                let mut candidate = day;
                candidate.tm_hour = hour;
                candidate.tm_min = minute;
                candidate.tm_sec = 0;
                candidate.tm_isdst = dst;
                let timestamp = unsafe { libc::mktime(&mut candidate) };
                let local = local_at(timestamp)?;
                (timestamp >= now
                    && day_id(&local) == day_id(&day)
                    && local.tm_hour == hour
                    && local.tm_min == minute)
                    .then_some(timestamp)
            })
            .min();
        if upcoming.is_some() {
            return upcoming;
        }
    }
    None
}

pub(crate) struct Alarm {
    time_editor: Option<TimeEditor>,
    minute: u16,
    enabled: bool,
    sound: bool,
    last_occurrence: i32,
    last_checked_occurrence: Option<i32>,
    current: Option<(Alert, Instant)>,
    snooze_minutes: u8,
    ring_seconds: u16,
    timer_ring_seconds: u16,
    snoozed_until: Option<Instant>,
    tone_on: bool,
    amplifier_ready: Option<Instant>,
}

impl Alarm {
    pub(crate) fn load(nvs: &EspDefaultNvs) -> Result<Self> {
        let minute = nvs
            .get_u16("alarm-minute")?
            .filter(|&minute| minute < 1440)
            .unwrap_or(420);
        let last_occurrence = match nvs.get_i32(LAST_OCCURRENCE_KEY)? {
            Some(occurrence) => occurrence,
            None => {
                // Older builds stored only the day. Preserve its suppression
                // for the schedule that was already saved during the upgrade.
                let legacy_day = nvs.get_i32("alarm-day")?.unwrap_or(0);
                let occurrence = legacy_day * 1440 + i32::from(minute);
                nvs.set_i32(LAST_OCCURRENCE_KEY, occurrence)?;
                occurrence
            }
        };
        Ok(Self {
            time_editor: None,
            minute,
            enabled: nvs.get_u8("alarm-enabled")?.unwrap_or(0) != 0,
            sound: nvs.get_u8("alarm-sound")?.unwrap_or(1) != 0,
            last_occurrence,
            last_checked_occurrence: None,
            current: None,
            snooze_minutes: nvs
                .get_u8(SNOOZE_KEY)?
                .filter(|minutes| (1..=MAX_SNOOZE_MINUTES).contains(minutes))
                .unwrap_or(DEFAULT_SNOOZE_MINUTES),
            ring_seconds: nvs
                .get_u16(RING_SECONDS_KEY)?
                .filter(|seconds| (1..=MAX_RING_SECONDS).contains(seconds))
                .unwrap_or(DEFAULT_RING_SECONDS),
            timer_ring_seconds: nvs
                .get_u16(TIMER_RING_SECONDS_KEY)?
                .filter(|seconds| (1..=MAX_RING_SECONDS).contains(seconds))
                .unwrap_or(DEFAULT_TIMER_RING_SECONDS),
            snoozed_until: None,
            tone_on: false,
            amplifier_ready: None,
        })
    }

    pub(crate) fn settings(&self) -> (u16, bool, bool) {
        (self.minute, self.enabled, self.sound)
    }

    pub(crate) fn configure(
        &mut self,
        nvs: &EspDefaultNvs,
        minute: u16,
        enabled: bool,
        sound: bool,
        snooze_minutes: Option<u8>,
        ring_seconds: Option<u16>,
    ) -> Result<()> {
        nvs.set_u16("alarm-minute", minute)?;
        nvs.set_u8("alarm-enabled", u8::from(enabled))?;
        nvs.set_u8("alarm-sound", u8::from(sound))?;
        if let Some(minutes) = snooze_minutes {
            nvs.set_u8(SNOOZE_KEY, minutes)?;
            self.snooze_minutes = minutes;
        }
        if let Some(seconds) = ring_seconds {
            nvs.set_u16(RING_SECONDS_KEY, seconds)?;
            self.ring_seconds = seconds;
        }
        if !enabled || self.minute != minute {
            self.snoozed_until = None;
        }
        self.minute = minute;
        self.enabled = enabled;
        self.sound = sound;
        Ok(())
    }

    pub(crate) fn ring(&mut self, alert: Alert) {
        if self.alert() != Some(Alert::Daily) || alert == Alert::Daily {
            self.current = Some((alert, Instant::now()));
        }
    }

    pub(crate) fn alert(&self) -> Option<Alert> {
        self.current.map(|(alert, _)| alert)
    }

    pub(crate) fn ring_seconds(&self) -> u16 {
        self.ring_seconds
    }

    pub(crate) fn timer_ring_seconds(&self) -> u16 {
        self.timer_ring_seconds
    }

    pub(crate) fn set_timer_ring_seconds(
        &mut self,
        nvs: &EspDefaultNvs,
        seconds: u16,
    ) -> Result<()> {
        nvs.set_u16(TIMER_RING_SECONDS_KEY, seconds)?;
        self.timer_ring_seconds = seconds;
        Ok(())
    }

    pub(crate) fn clock_time_visible(&self) -> bool {
        self.current
            .is_none_or(|(_, start)| start.elapsed().as_secs() % 2 == 0)
    }

    pub(crate) fn snooze_minutes(&self) -> u8 {
        self.snooze_minutes
    }

    pub(crate) fn snooze_active(&self) -> bool {
        self.snoozed_until.is_some()
    }

    pub(crate) fn next(
        &self,
        now: libc::time_t,
        local: Option<libc::tm>,
        twelve_hour: bool,
    ) -> Option<String> {
        let local = local?;
        let next = if let Some(deadline) = self.snoozed_until {
            let remaining = deadline.saturating_duration_since(Instant::now());
            now + remaining.as_millis().div_ceil(1000) as libc::time_t
        } else if self.enabled {
            next_daily(now, local, self.minute, self.last_occurrence)?
        } else {
            return None;
        };
        let next = local_at(next)?;
        let (hour, suffix) = if twelve_hour {
            (
                (next.tm_hour + 11) % 12 + 1,
                if next.tm_hour < 12 { " AM" } else { " PM" },
            )
        } else {
            (next.tm_hour, "")
        };
        Some(format!(
            "{:04}-{:02}-{:02} {hour:02}:{:02}{suffix}",
            next.tm_year + 1900,
            next.tm_mon + 1,
            next.tm_mday,
            next.tm_min
        ))
    }

    pub(crate) fn snooze(&mut self, speaker: &mut LedcDriver<'_>) -> Result<bool> {
        if self.alert() != Some(Alert::Daily) || !self.enabled {
            return Ok(false);
        }
        self.dismiss(speaker)?;
        self.snoozed_until =
            Some(Instant::now() + Duration::from_secs(u64::from(self.snooze_minutes) * 60));
        Ok(true)
    }

    pub(crate) fn cancel_snooze(&mut self) {
        self.snoozed_until = None;
    }

    fn edit_time_at(&self, x: i32, y: i32) -> Option<TimeEditor> {
        let (left, top, width, height) = TIME_PANEL;
        ((left..left + width as i32).contains(&x) && (top..top + height as i32).contains(&y))
            .then_some(TimeEditor {
                minute: self.minute,
                save_failed: false,
            })
    }

    fn set_time(&mut self, nvs: &EspDefaultNvs, minute: u16) -> Result<()> {
        if self.minute != minute {
            nvs.set_u16("alarm-minute", minute)?;
            self.minute = minute;
            self.cancel_snooze();
        }
        Ok(())
    }

    #[inline(never)]
    pub(crate) fn draw(&self, canvas: &mut Canvas, twelve_hour: bool) {
        if let Some(editor) = &self.time_editor {
            editor.draw(canvas, twelve_hour);
            return;
        }
        canvas.reset(BACKGROUND);
        label(
            canvas,
            160,
            24,
            if self.enabled {
                "Daily alarm: Active"
            } else {
                "Daily alarm: Inactive"
            },
            ACCENT,
            true,
        );
        let (x, y, width, height) = TIME_PANEL;
        key(canvas, x, y, width, height, "", KEY);
        draw_time(canvas, self.minute, twelve_hour);
        label(canvas, 267, 122, "Tap to edit", FOREGROUND, false);
        key(
            canvas,
            10,
            132,
            146,
            40,
            if self.enabled {
                "Deactivate alarm"
            } else {
                "Activate alarm"
            },
            if self.enabled { ACCENT } else { KEY },
        );
        key(
            canvas,
            164,
            132,
            146,
            40,
            if self.sound {
                "Speaker on"
            } else {
                "Speaker off"
            },
            if self.sound { ACCENT } else { KEY },
        );
        key(canvas, 10, 191, 146, 40, "Back", KEY);
        key(canvas, 164, 191, 146, 40, "Test alarm", ACCENT);
    }

    #[inline(never)]
    pub(crate) fn tap(
        &mut self,
        x: i32,
        y: i32,
        twelve_hour: bool,
        nvs: &EspDefaultNvs,
    ) -> Result<bool> {
        if let Some(mut editor) = self.time_editor.take() {
            if !editor.tap(x, y, twelve_hour, self, nvs) {
                self.time_editor = Some(editor);
            }
            return Ok(false);
        }
        if let Some(editor) = self.edit_time_at(x, y) {
            self.time_editor = Some(editor);
            return Ok(false);
        }
        if (132..172).contains(&y) {
            match x {
                10..=155 => {
                    self.enabled = !self.enabled;
                    nvs.set_u8("alarm-enabled", u8::from(self.enabled))?;
                    if !self.enabled {
                        self.cancel_snooze();
                    }
                }
                164..=309 => {
                    self.sound = !self.sound;
                    nvs.set_u8("alarm-sound", u8::from(self.sound))?;
                }
                _ => {}
            }
        } else if (191..231).contains(&y) {
            match x {
                10..=155 => return Ok(true),
                164..=309 => self.ring(Alert::Test),
                _ => {}
            }
        }
        Ok(false)
    }

    pub(crate) fn tick(
        &mut self,
        local: Option<&libc::tm>,
        nvs: &EspDefaultNvs,
        speaker: &mut LedcDriver<'_>,
        amp_shutdown: &mut PinDriver<'_, Gpio22, Output>,
    ) -> Result<bool> {
        let previous = self.alert();
        if let Some(local) = local {
            let minute = (local.tm_hour * 60 + local.tm_min) as u16;
            if minute == self.minute {
                let occurrence = occurrence_id(local, minute);
                let already_rang = occurrence == self.last_occurrence;
                if self.last_checked_occurrence != Some(occurrence) {
                    log::info!(
                        "Daily alarm time reached ({:02}:{:02} local): active={}, speaker={}, already rang={already_rang}",
                        local.tm_hour, local.tm_min, self.enabled, self.sound
                    );
                    self.last_checked_occurrence = Some(occurrence);
                }
                if self.enabled && !already_rang {
                    nvs.set_i32(LAST_OCCURRENCE_KEY, occurrence)?;
                    self.last_occurrence = occurrence;
                    self.cancel_snooze();
                    self.ring(Alert::Daily);
                    log::info!("Daily alarm started");
                }
            }
        }
        if self
            .snoozed_until
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.cancel_snooze();
            self.ring(Alert::Daily);
        }
        let now = Instant::now();
        if self.sound && self.current.is_some() && self.amplifier_ready.is_none() {
            amp_shutdown.set_low()?;
            self.amplifier_ready = Some(now + AMPLIFIER_WAKE_TIME);
        }

        let amplifier_ready = self.amplifier_ready.filter(|_| self.sound);
        let effective_start =
            |start: Instant| amplifier_ready.map_or(start, |ready| start.max(ready));
        if self.current.is_some_and(|(alert, start)| {
            let seconds = if alert == Alert::Timer {
                self.timer_ring_seconds
            } else {
                self.ring_seconds
            };
            now.saturating_duration_since(effective_start(start))
                >= Duration::from_secs(u64::from(seconds))
        }) {
            self.current = None;
        }
        let tone_on = self.sound
            && self.current.is_some_and(|(_, start)| {
                now.checked_duration_since(effective_start(start))
                    .is_some_and(|elapsed| elapsed.as_millis() % 500 < 250)
            });
        if tone_on != self.tone_on {
            speaker.set_duty(if tone_on {
                speaker.get_max_duty() / 5
            } else {
                0
            })?;
            self.tone_on = tone_on;
        }
        if (!self.sound || self.current.is_none()) && self.amplifier_ready.is_some() {
            amp_shutdown.set_high()?;
            self.amplifier_ready = None;
        }
        Ok(previous != self.alert())
    }

    pub(crate) fn dismiss(&mut self, speaker: &mut LedcDriver<'_>) -> Result<()> {
        self.current = None;
        speaker.set_duty(0)?;
        self.tone_on = false;
        Ok(())
    }
}
