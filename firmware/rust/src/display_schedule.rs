use std::time::{Duration, Instant};

pub(crate) const KEY: &str = "display-sched";
// ESP-IDF allows 15 characters plus the terminator.
const _: () = assert!(KEY.len() <= 15);
pub(crate) const MAX_WAKE_SECONDS: u16 = 300;
const DEFAULT_WAKE_SECONDS: u16 = 30;
const MINUTES_PER_DAY: u16 = 24 * 60;

#[derive(Clone, Copy)]
pub(crate) struct DisplaySchedule {
    pub enabled: bool,
    pub off: u16,
    pub on: u16,
    pub wake_seconds: u16,
}

impl Default for DisplaySchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            off: 23 * 60,
            on: 7 * 60,
            wake_seconds: DEFAULT_WAKE_SECONDS,
        }
    }
}

impl DisplaySchedule {
    pub(crate) fn valid(self) -> bool {
        self.off < MINUTES_PER_DAY
            && self.on < MINUTES_PER_DAY
            && (!self.enabled || self.off != self.on)
            && (1..=MAX_WAKE_SECONDS).contains(&self.wake_seconds)
    }

    pub(crate) fn unpack(saved: u32) -> Option<Self> {
        let wake_seconds = (saved >> 23) as u16;
        let schedule = Self {
            enabled: saved & (1 << 22) != 0,
            off: (saved & 0x7ff) as u16,
            on: ((saved >> 11) & 0x7ff) as u16,
            wake_seconds: if wake_seconds == 0 {
                DEFAULT_WAKE_SECONDS
            } else {
                wake_seconds
            },
        };
        schedule.valid().then_some(schedule)
    }

    pub(crate) fn pack(self) -> u32 {
        (u32::from(self.wake_seconds) << 23)
            | (u32::from(self.enabled) << 22)
            | (u32::from(self.on) << 11)
            | u32::from(self.off)
    }

    pub(crate) fn active(self, minute: Option<u16>) -> bool {
        self.enabled
            && minute.is_some_and(|minute| {
                if self.off < self.on {
                    (self.off..self.on).contains(&minute)
                } else {
                    minute >= self.off || minute < self.on
                }
            })
    }
}

const SCHEDULE_WAKE_MIN_BRIGHTNESS: u32 = 35;

pub(crate) fn scheduled_backlight(
    scheduled_off: bool,
    now: Instant,
    wake_until: Option<Instant>,
    alert_active: bool,
    normal_brightness: u32,
) -> Option<u32> {
    scheduled_off.then(|| {
        if alert_active || wake_until.is_some_and(|until| now < until) {
            normal_brightness.max(SCHEDULE_WAKE_MIN_BRIGHTNESS)
        } else {
            0
        }
    })
}

pub(crate) fn wake_deadline(now: Instant, scheduled_off: bool, wake_seconds: u16) -> Instant {
    now + Duration::from_secs(if scheduled_off {
        u64::from(wake_seconds)
    } else {
        10
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_overnight_and_same_day_schedules() {
        let mut schedule = DisplaySchedule::default();
        assert!(!schedule.active(Some(23 * 60)));
        schedule.enabled = true;
        assert!(!schedule.active(None));
        assert!(!schedule.active(Some(22 * 60 + 59)));
        assert!(schedule.active(Some(23 * 60)));
        assert!(schedule.active(Some(0)));
        assert!(schedule.active(Some(6 * 60 + 59)));
        assert!(!schedule.active(Some(7 * 60)));
        let daytime = DisplaySchedule {
            off: 60,
            on: 120,
            ..schedule
        };
        assert!(!daytime.active(Some(59)));
        assert!(daytime.active(Some(60)));
        assert!(!daytime.active(Some(120)));
        assert!(!daytime.active(Some(23 * 60)));
    }

    #[test]
    fn scheduled_wake_expires_without_changing_the_schedule() {
        let now = Instant::now();
        let deadline = wake_deadline(now, true, 30);
        assert_eq!(deadline - now, Duration::from_secs(30));
        assert_eq!(wake_deadline(now, true, 90) - now, Duration::from_secs(90));
        assert_eq!(wake_deadline(now, false, 90) - now, Duration::from_secs(10));
        assert_eq!(scheduled_backlight(true, now, None, false, 65), Some(0));
        assert_eq!(
            scheduled_backlight(true, now, Some(deadline), false, 0),
            Some(35)
        );
        assert_eq!(
            scheduled_backlight(true, now, Some(deadline), false, 65),
            Some(65)
        );
        assert_eq!(
            scheduled_backlight(true, deadline, Some(deadline), false, 65),
            Some(0)
        );
        assert_eq!(
            scheduled_backlight(true, deadline, Some(deadline), true, 65),
            Some(65)
        );
        assert_eq!(
            scheduled_backlight(false, deadline, Some(deadline), false, 65),
            None
        );
    }

    #[test]
    fn persists_values_and_rejects_invalid_times() {
        let schedule = DisplaySchedule {
            enabled: true,
            off: 1439,
            on: 0,
            wake_seconds: 300,
        };
        let saved = DisplaySchedule::unpack(schedule.pack()).unwrap();
        assert!(saved.enabled);
        assert_eq!((saved.off, saved.on), (1439, 0));
        assert_eq!(saved.wake_seconds, 300);
        let legacy = DisplaySchedule::unpack(schedule.pack() & ((1 << 23) - 1)).unwrap();
        assert_eq!(
            (legacy.enabled, legacy.off, legacy.on, legacy.wake_seconds),
            (true, 1439, 0, 30)
        );
        assert!(!DisplaySchedule {
            wake_seconds: 301,
            ..schedule
        }
        .valid());
        assert!(!DisplaySchedule {
            on: 1439,
            ..schedule
        }
        .valid());
        assert!(!DisplaySchedule {
            off: 1440,
            ..schedule
        }
        .valid());
    }
}
