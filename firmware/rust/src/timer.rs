use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{
    draw_large_digits,
    setup::{key, label},
    Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY,
};

pub(crate) const DEFAULT_KEY: &str = "timer-default";
pub(crate) const MAX_SECONDS: u32 = 99 * 60 + 59;
const DEFAULT_SECONDS: u32 = 300;
const ADJUST_HEIGHT: u32 = 40;
const ADJUST_BUTTONS: [(i32, i32, u32, &str, i32); 6] = [
    (10, 92, 72, "-1 min", -60),
    (85, 92, 72, "+1 min", 60),
    (160, 92, 72, "-10 sec", -10),
    (235, 92, 72, "+10 sec", 10),
    (10, 140, 146, "-10 min", -600),
    (164, 140, 146, "+10 min", 600),
];

pub(crate) const PRESETS_KEY: &str = "timer-presets";

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Preset {
    pub name: String,
    pub seconds: u32,
}

impl Preset {
    pub(crate) fn valid(&self) -> bool {
        (1..=12).contains(&self.name.len())
            && !self.name.trim().is_empty()
            && self.name.bytes().all(|byte| (32..=126).contains(&byte))
            && (1..=MAX_SECONDS).contains(&self.seconds)
    }
}

pub(crate) fn default_presets() -> [Preset; 3] {
    [("Tea", 180), ("Break", 300), ("Laundry", 2700)].map(|(name, seconds)| Preset {
        name: name.into(),
        seconds,
    })
}

pub(crate) fn draw_presets(canvas: &mut Canvas, presets: &[Preset; 3]) {
    canvas.reset(BACKGROUND);
    label(canvas, 160, 31, "Timer presets", ACCENT, true);
    for (i, preset) in presets.iter().enumerate() {
        let title = format!(
            "{}  {:02}:{:02}",
            preset.name,
            preset.seconds / 60,
            preset.seconds % 60
        );
        key(canvas, 10, 52 + i as i32 * 45, 300, 40, &title, KEY);
    }
    key(canvas, 10, 191, 92, 40, "Back", KEY);
}

pub(crate) fn preset_at(x: i32, y: i32) -> Option<usize> {
    (10..310).contains(&x).then_some(())?;
    (0..3).find(|&index| {
        let top = 52 + index as i32 * 45;
        (top..top + 40).contains(&y)
    })
}

pub(crate) struct Timer {
    default_seconds: u32,
    preset: u32,
    paused: Option<Duration>,
    deadline: Option<Instant>,
}

impl Timer {
    pub(crate) fn new(saved_seconds: Option<u16>) -> Self {
        let default_seconds = saved_seconds
            .map(u32::from)
            .filter(|seconds| (1..=MAX_SECONDS).contains(seconds))
            .unwrap_or(DEFAULT_SECONDS);
        Self {
            default_seconds,
            preset: default_seconds,
            paused: None,
            deadline: None,
        }
    }

    pub(crate) fn default_seconds(&self) -> u32 {
        self.default_seconds
    }

    pub(crate) fn set_default(&mut self, seconds: u32) {
        self.default_seconds = seconds;
        self.preset = seconds;
    }

    pub(crate) fn start(&mut self, seconds: u32) -> bool {
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return false;
        }
        self.paused = None;
        self.deadline = Some(Instant::now() + Duration::from_secs(u64::from(seconds)));
        true
    }

    pub(crate) fn pause_or_resume(&mut self) {
        if let Some(deadline) = self.deadline.take() {
            self.paused = Some(deadline.saturating_duration_since(Instant::now()));
        } else if let Some(remaining) = self.paused.take() {
            self.deadline = Some(Instant::now() + remaining);
        } else {
            self.start(self.preset);
        }
    }

    pub(crate) fn cancel(&mut self) {
        self.deadline = None;
        self.paused = None;
        self.preset = self.default_seconds;
    }

    pub(crate) fn expired(&mut self) -> bool {
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.cancel();
            true
        } else {
            false
        }
    }

    pub(crate) fn state(&self) -> (&'static str, u32) {
        let (state, remaining) = if let Some(deadline) = self.deadline {
            (
                "Running",
                deadline.saturating_duration_since(Instant::now()),
            )
        } else if let Some(remaining) = self.paused {
            ("Paused", remaining)
        } else {
            return ("Ready", self.preset);
        };
        (state, remaining.as_millis().div_ceil(1000) as u32)
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas) {
        let (state, seconds) = self.state();
        canvas.reset(BACKGROUND);
        label(canvas, 160, 31, "Countdown timer", ACCENT, true);
        let duration = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        if state == "Ready" {
            label(canvas, 160, 72, &duration, FOREGROUND, true);
            for (x, y, width, name, _) in ADJUST_BUTTONS {
                key(canvas, x, y, width, ADJUST_HEIGHT, name, KEY);
            }
        } else {
            draw_large_digits(canvas, &duration);
            label(canvas, 160, 162, state, FOREGROUND, true);
        }
        key(canvas, 10, 191, 92, 40, "Back", KEY);
        let middle = if state == "Ready" {
            "Presets"
        } else {
            "Cancel"
        };
        key(canvas, 111, 191, 94, 40, middle, KEY);
        let action = match state {
            "Running" => "Pause",
            "Paused" => "Resume",
            _ => "Start",
        };
        key(canvas, 214, 191, 96, 40, action, ACCENT);
    }

    pub(crate) fn tap(&mut self, x: i32, y: i32) -> bool {
        if (191..231).contains(&y) {
            match x {
                10..=101 => return true,
                111..=204 => self.cancel(),
                214..=309 => self.pause_or_resume(),
                _ => {}
            }
        } else if self.deadline.is_none() && self.paused.is_none() {
            for (left, top, width, _, delta) in ADJUST_BUTTONS {
                if (left..left + width as i32).contains(&x)
                    && (top..top + ADJUST_HEIGHT as i32).contains(&y)
                {
                    self.preset = (self.preset as i32 + delta).clamp(1, MAX_SECONDS as i32) as u32;
                    break;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_resumes_and_expires_once() {
        let mut timer = Timer::new(None);
        assert!(!timer.start(0));
        assert!(!timer.start(MAX_SECONDS + 1));
        assert!(timer.start(30));
        timer.pause_or_resume();
        let paused = timer.state().1;
        assert_eq!(timer.state(), ("Paused", paused));
        assert!(!timer.expired());
        timer.pause_or_resume();
        assert_eq!(timer.state().0, "Running");
        timer.deadline = Some(Instant::now());
        assert!(timer.expired());
        assert!(!timer.expired());
        assert_eq!(timer.state(), ("Ready", 300));
    }

    #[test]
    fn ten_minute_buttons_clamp_and_do_not_change_the_default() {
        let mut timer = Timer::new(Some(600));
        timer.tap(200, 150);
        assert_eq!(timer.state(), ("Ready", 1200));
        timer.tap(50, 150);
        assert_eq!(timer.state(), ("Ready", 600));
        timer.tap(50, 150);
        assert_eq!(timer.state(), ("Ready", 1));
        timer.set_default(MAX_SECONDS - 5);
        timer.tap(200, 150);
        assert_eq!(timer.state(), ("Ready", MAX_SECONDS));
        timer.cancel();
        assert_eq!(timer.state(), ("Ready", MAX_SECONDS - 5));
    }

    #[test]
    fn changing_the_default_leaves_running_and_paused_timers_alone() {
        let mut timer = Timer::new(Some(600));
        assert!(timer.start(30));
        let deadline = timer.deadline;
        timer.set_default(900);
        assert_eq!(timer.deadline, deadline);
        timer.pause_or_resume();
        let remaining = timer.paused;
        timer.set_default(1200);
        assert_eq!(timer.paused, remaining);
        timer.cancel();
        assert_eq!(timer.state(), ("Ready", 1200));
    }

    #[test]
    fn cancel_clears_paused_countdown() {
        let mut timer = Timer::new(None);
        assert!(timer.start(300));
        timer.pause_or_resume();
        timer.cancel();
        assert_eq!(timer.state(), ("Ready", 300));
        assert!(!timer.expired());
    }
}
