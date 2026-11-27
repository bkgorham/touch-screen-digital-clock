use std::time::{Duration, Instant};

use anyhow::Result;
use esp_idf_svc::{hal::ledc::LedcDriver, nvs::EspDefaultNvs};

use crate::{
    setup::{key, label},
    Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY,
};

pub(crate) struct Alarm {
    minute: u16,
    enabled: bool,
    sound: bool,
    last_day: i32,
    started: Option<Instant>,
    tone_on: bool,
}

impl Alarm {
    pub(crate) fn load(nvs: &EspDefaultNvs) -> Result<Self> {
        Ok(Self {
            minute: nvs
                .get_u16("alarm-minute")?
                .filter(|&minute| minute < 1440)
                .unwrap_or(420),
            enabled: nvs.get_u8("alarm-enabled")?.unwrap_or(0) != 0,
            sound: nvs.get_u8("alarm-sound")?.unwrap_or(0) != 0,
            last_day: nvs.get_i32("alarm-day")?.unwrap_or(0),
            started: None,
            tone_on: false,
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
    ) -> Result<()> {
        nvs.set_u16("alarm-minute", minute)?;
        nvs.set_u8("alarm-enabled", u8::from(enabled))?;
        nvs.set_u8("alarm-sound", u8::from(sound))?;
        self.minute = minute;
        self.enabled = enabled;
        self.sound = sound;
        Ok(())
    }

    pub(crate) fn ring(&mut self) {
        self.started = Some(Instant::now());
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas) {
        canvas.reset(BACKGROUND);
        label(canvas, 160, 30, "Daily alarm", ACCENT, true);
        label(
            canvas,
            160,
            70,
            &format!("{:02}:{:02}", self.minute / 60, self.minute % 60),
            FOREGROUND,
            true,
        );
        for (x, text) in [
            (10, "Hour -"),
            (85, "Hour +"),
            (160, "Min -"),
            (235, "Min +"),
        ] {
            key(canvas, x, 85, 72, 37, text, KEY);
        }
        key(
            canvas,
            10,
            132,
            146,
            40,
            if self.enabled {
                "Alarm on"
            } else {
                "Alarm off"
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

    pub(crate) fn tap(&mut self, x: i32, y: i32, nvs: &EspDefaultNvs) -> Result<bool> {
        if (85..122).contains(&y) {
            let hour = self.minute / 60;
            let minute = self.minute % 60;
            self.minute = match x {
                10..=81 => (hour + 23) % 24 * 60 + minute,
                85..=156 => (hour + 1) % 24 * 60 + minute,
                160..=231 => hour * 60 + (minute + 59) % 60,
                235..=306 => hour * 60 + (minute + 1) % 60,
                _ => return Ok(false),
            };
            nvs.set_u16("alarm-minute", self.minute)?;
        } else if (132..172).contains(&y) {
            match x {
                10..=155 => {
                    self.enabled = !self.enabled;
                    nvs.set_u8("alarm-enabled", u8::from(self.enabled))?;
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
                164..=309 => self.ring(),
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
    ) -> Result<bool> {
        let was_ringing = self.ringing();
        if let Some(local) = local.filter(|_| self.enabled) {
            let day = local.tm_year * 400 + local.tm_yday;
            let minute = (local.tm_hour * 60 + local.tm_min) as u16;
            if minute == self.minute && day != self.last_day {
                self.last_day = day;
                nvs.set_i32("alarm-day", day)?;
                self.started.get_or_insert_with(Instant::now);
            }
        }
        if self
            .started
            .is_some_and(|start| start.elapsed() >= Duration::from_secs(30))
        {
            self.started = None;
        }
        let tone_on = self.sound
            && self
                .started
                .is_some_and(|start| start.elapsed().as_millis() % 2000 < 350);
        if tone_on != self.tone_on {
            speaker.set_duty(if tone_on {
                speaker.get_max_duty() / 5
            } else {
                0
            })?;
            self.tone_on = tone_on;
        }
        Ok(was_ringing != self.ringing())
    }

    pub(crate) fn ringing(&self) -> bool {
        self.started.is_some()
    }

    pub(crate) fn dismiss(&mut self, speaker: &mut LedcDriver<'_>) -> Result<()> {
        self.started = None;
        speaker.set_duty(0)?;
        self.tone_on = false;
        Ok(())
    }
}
