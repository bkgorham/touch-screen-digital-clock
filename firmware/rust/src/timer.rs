use std::time::{Duration, Instant};

use crate::{
    setup::{key, label},
    Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY,
};

const MAX_SECONDS: u32 = 99 * 60 + 59;

pub(crate) struct Timer {
    preset: u32,
    paused: Option<Duration>,
    deadline: Option<Instant>,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            preset: 300,
            paused: None,
            deadline: None,
        }
    }
}

impl Timer {
    pub(crate) fn start(&mut self, seconds: u32) -> bool {
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return false;
        }
        self.preset = seconds;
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
        label(
            canvas,
            160,
            72,
            &format!("{:02}:{:02}  {state}", seconds / 60, seconds % 60),
            FOREGROUND,
            true,
        );
        if state == "Ready" {
            for (x, name) in [
                (10, "-1 min"),
                (85, "+1 min"),
                (160, "-10 sec"),
                (235, "+10 sec"),
            ] {
                key(canvas, x, 92, 72, 40, name, KEY);
            }
        }
        key(canvas, 10, 191, 92, 40, "Back", KEY);
        if state != "Ready" {
            key(canvas, 111, 191, 94, 40, "Cancel", KEY);
        }
        let action = match state {
            "Running" => "Pause",
            "Paused" => "Resume",
            _ => "Start",
        };
        key(canvas, 214, 191, 96, 40, action, ACCENT);
    }

    pub(crate) fn tap(&mut self, x: i32, y: i32) -> bool {
        if (92..132).contains(&y) && self.deadline.is_none() && self.paused.is_none() {
            let delta = match x {
                10..=81 => -60,
                85..=156 => 60,
                160..=231 => -10,
                235..=306 => 10,
                _ => 0,
            };
            self.preset = (self.preset as i32 + delta).clamp(1, MAX_SECONDS as i32) as u32;
        } else if (191..231).contains(&y) {
            match x {
                10..=101 => return true,
                111..=204 => self.cancel(),
                214..=309 => self.pause_or_resume(),
                _ => {}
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
        let mut timer = Timer::default();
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
        assert_eq!(timer.state(), ("Ready", 30));
    }

    #[test]
    fn cancel_clears_paused_countdown() {
        let mut timer = Timer::default();
        assert!(timer.start(300));
        timer.pause_or_resume();
        timer.cancel();
        assert_eq!(timer.state(), ("Ready", 300));
        assert!(!timer.expired());
    }
}
