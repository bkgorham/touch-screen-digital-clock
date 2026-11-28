use std::time::{Duration, Instant};

pub(crate) const ENABLED_KEY: &str = "auto-light";
pub(crate) const DARK_KEY: &str = "light-dark";
pub(crate) const BRIGHT_KEY: &str = "light-bright";

pub(crate) struct Ambient {
    pub enabled: bool,
    pub dark: Option<u16>,
    pub bright: Option<u16>,
    pub raw: Option<u16>,
    sampled_at: Option<Instant>,
}

impl Ambient {
    pub(crate) fn new(enabled: bool, dark: Option<u16>, bright: Option<u16>) -> Self {
        Self {
            enabled,
            dark,
            bright,
            raw: None,
            sampled_at: None,
        }
    }

    pub(crate) fn sample(&mut self, read: impl FnOnce() -> Option<u16>) -> bool {
        if self
            .sampled_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(250))
        {
            return false;
        }
        self.sampled_at = Some(Instant::now());
        self.raw = read().map(|sample| match self.raw {
            Some(previous) => ((u32::from(previous) * 3 + u32::from(sample) + 2) / 4) as u16,
            None => sample,
        });
        true
    }

    pub(crate) fn calculated_brightness(&self) -> Option<u32> {
        brightness(self.raw?, self.dark?, self.bright?)
    }

    pub(crate) fn status(&self) -> &'static str {
        if self.raw.is_none() {
            "Light sensor unavailable"
        } else if let (Some(dark), Some(bright)) = (self.dark, self.bright) {
            if dark.abs_diff(bright) < 16 {
                "Readings are too close. Recapture with a larger light change."
            } else if self.enabled {
                "Automatic dimming active"
            } else {
                "Manual brightness"
            }
        } else {
            "Capture both dark and bright readings"
        }
    }
}

fn brightness(raw: u16, dark: u16, bright: u16) -> Option<u32> {
    if dark.abs_diff(bright) < 16 {
        return None;
    }
    let range = i32::from(bright) - i32::from(dark);
    let delta = i32::from(raw) - i32::from(dark);
    Some((15 + 85 * delta / range).clamp(15, 100) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_dark_and_bright_for_either_polarity() {
        for (dark, bright) in [(2400, 400), (400, 2400)] {
            assert_eq!(brightness(dark, dark, bright), Some(15));
            assert_eq!(brightness(bright, dark, bright), Some(100));
            assert_eq!(brightness(1400, dark, bright), Some(57));
        }
        assert_eq!(brightness(75, 75, 2), Some(15));
        assert_eq!(brightness(2, 75, 2), Some(100));
        assert_eq!(brightness(0, 2400, 400), Some(100));
        assert_eq!(brightness(4095, 2400, 400), Some(15));
        assert_eq!(brightness(1000, 1000, 1005), None);
    }
}
