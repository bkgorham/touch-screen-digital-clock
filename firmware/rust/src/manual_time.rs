#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DateTime {
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    minute: i32,
}

impl DateTime {
    fn adjust(&mut self, field: usize, delta: i32) {
        match field {
            0 => self.year = (self.year + delta).clamp(2024, 2099),
            1 => self.month = (self.month - 1 + delta).rem_euclid(12) + 1,
            2 => self.day = (self.day - 1 + delta).rem_euclid(days(self.year, self.month)) + 1,
            3 => self.hour = (self.hour + delta).rem_euclid(24),
            4 => self.minute = (self.minute + delta).rem_euclid(60),
            _ => {}
        }
        self.day = self.day.min(days(self.year, self.month));
    }
}

fn days(year: i32, month: i32) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(target_os = "espidf")]
pub(crate) use device::{Action, Editor};

#[cfg(target_os = "espidf")]
mod device {
    use std::{mem::MaybeUninit, ptr};

    use crate::{
        setup::{key, label},
        Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY,
    };

    use super::DateTime;

    pub(crate) enum Action {
        Back,
        Save,
        Redraw,
        None,
    }

    pub(crate) struct Editor {
        value: DateTime,
        error: Option<&'static str>,
    }

    impl Editor {
        pub(crate) fn new(local: Option<&libc::tm>) -> Self {
            let mut default_local = MaybeUninit::uninit();
            let fallback = env!("CLOCK_BUILD_UNIX")
                .parse::<libc::time_t>()
                .unwrap_or(1_767_225_600);
            let local = local.or_else(|| {
                let result = unsafe { libc::localtime_r(&fallback, default_local.as_mut_ptr()) };
                (!result.is_null()).then(|| unsafe { default_local.assume_init_ref() })
            });
            let value = local.map_or(
                DateTime {
                    year: 2026,
                    month: 1,
                    day: 1,
                    hour: 12,
                    minute: 0,
                },
                |time| DateTime {
                    year: (time.tm_year + 1900).clamp(2024, 2099),
                    month: time.tm_mon + 1,
                    day: time.tm_mday,
                    hour: time.tm_hour,
                    minute: time.tm_min,
                },
            );
            Self { value, error: None }
        }

        pub(crate) fn tap(&mut self, x: i32, y: i32) -> Action {
            if (191..231).contains(&y) {
                return match x {
                    10..=155 => Action::Back,
                    164..=309 => Action::Save,
                    _ => Action::None,
                };
            }
            let delta = match y {
                67..=103 => 1,
                133..=169 => -1,
                _ => return Action::None,
            };
            if (10..310).contains(&x) && (x - 10) % 60 < 56 {
                self.value.adjust(((x - 10) / 60) as usize, delta);
                self.error = None;
                Action::Redraw
            } else {
                Action::None
            }
        }

        pub(crate) fn save(&mut self) -> bool {
            let value = self.value;
            let mut time: libc::tm = unsafe { std::mem::zeroed() };
            time.tm_year = value.year - 1900;
            time.tm_mon = value.month - 1;
            time.tm_mday = value.day;
            time.tm_hour = value.hour;
            time.tm_min = value.minute;
            time.tm_isdst = -1;
            let seconds = unsafe { libc::mktime(&mut time) };
            if seconds < 0
                || (
                    time.tm_year + 1900,
                    time.tm_mon + 1,
                    time.tm_mday,
                    time.tm_hour,
                    time.tm_min,
                ) != (value.year, value.month, value.day, value.hour, value.minute)
            {
                self.error = Some("That local time is invalid. Check the hour.");
                return false;
            }
            let wall_time = esp_idf_svc::sys::timeval {
                tv_sec: seconds,
                tv_usec: 0,
            };
            if unsafe { esp_idf_svc::sys::settimeofday(&wall_time, ptr::null()) } != 0 {
                self.error = Some("Could not set the clock time.");
                return false;
            }
            true
        }

        pub(crate) fn draw(&self, canvas: &mut Canvas) {
            let value = self.value;
            canvas.reset(BACKGROUND);
            label(canvas, 160, 28, "Set local date and time", ACCENT, true);
            let fields = [
                ("Year", value.year.to_string()),
                ("Month", format!("{:02}", value.month)),
                ("Day", format!("{:02}", value.day)),
                ("Hour", format!("{:02}", value.hour)),
                ("Minute", format!("{:02}", value.minute)),
            ];
            for (index, (field, value)) in fields.into_iter().enumerate() {
                let x = 10 + index as i32 * 60;
                label(canvas, x + 28, 59, field, FOREGROUND, false);
                key(canvas, x, 67, 56, 37, "+", KEY);
                label(canvas, x + 28, 123, &value, FOREGROUND, true);
                key(canvas, x, 133, 56, 37, "-", KEY);
            }
            label(
                canvas,
                160,
                185,
                self.error.unwrap_or("Enter the hour in 24-hour format."),
                FOREGROUND,
                false,
            );
            key(canvas, 10, 191, 146, 40, "Back", KEY);
            key(canvas, 164, 191, 146, 40, "Set time", ACCENT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_days_when_month_or_year_changes() {
        let mut time = DateTime {
            year: 2024,
            month: 1,
            day: 31,
            hour: 23,
            minute: 59,
        };
        time.adjust(1, 1);
        assert_eq!((time.month, time.day), (2, 29));
        time.adjust(0, 1);
        assert_eq!(time.day, 28);
        time.adjust(3, 1);
        time.adjust(4, 1);
        assert_eq!((time.hour, time.minute), (0, 0));
    }
}
