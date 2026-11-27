use std::ffi::CStr;

use anyhow::{anyhow, Result};

#[derive(Clone, Copy)]
pub(crate) struct Zone {
    pub name: &'static str,
    rule: &'static CStr,
}

impl Zone {
    const fn new(name: &'static str, rule: &'static CStr) -> Self {
        Self { name, rule }
    }

    pub(crate) fn apply(self) -> Result<()> {
        unsafe extern "C" {
            fn tzset();
        }
        unsafe {
            if libc::setenv(c"TZ".as_ptr(), self.rule.as_ptr(), 1) != 0 {
                return Err(anyhow!("could not set timezone"));
            }
            tzset();
        }
        Ok(())
    }
}

pub(crate) const KEY: &str = "timezone";
pub(crate) const DEFAULT: Zone = Zone::new("America/New_York", c"EST5EDT,M3.2.0,M11.1.0");

// Recurring POSIX rules from the IANA zoneinfo file footers. Fixed-offset
// zones with numeric abbreviations use an alphabetic label for ESP-IDF Newlib.
pub(crate) const ZONES: &[Zone] = &[
    Zone::new("Etc/UTC", c"UTC0"),
    Zone::new("America/St_Johns", c"NST3:30NDT,M3.2.0,M11.1.0"),
    Zone::new("America/Halifax", c"AST4ADT,M3.2.0,M11.1.0"),
    DEFAULT,
    Zone::new("America/Chicago", c"CST6CDT,M3.2.0,M11.1.0"),
    Zone::new("America/Denver", c"MST7MDT,M3.2.0,M11.1.0"),
    Zone::new("America/Phoenix", c"MST7"),
    Zone::new("America/Los_Angeles", c"PST8PDT,M3.2.0,M11.1.0"),
    Zone::new("America/Anchorage", c"AKST9AKDT,M3.2.0,M11.1.0"),
    Zone::new("Pacific/Honolulu", c"HST10"),
    Zone::new("America/Mexico_City", c"CST6"),
    Zone::new("America/Bogota", c"LOC5"),
    Zone::new("America/Lima", c"LOC5"),
    Zone::new("America/Sao_Paulo", c"LOC3"),
    Zone::new("America/Argentina/Buenos_Aires", c"LOC3"),
    Zone::new("Atlantic/Reykjavik", c"GMT0"),
    Zone::new("Europe/London", c"GMT0BST,M3.5.0/1,M10.5.0"),
    Zone::new("Europe/Paris", c"CET-1CEST,M3.5.0,M10.5.0/3"),
    Zone::new("Europe/Helsinki", c"EET-2EEST,M3.5.0/3,M10.5.0/4"),
    Zone::new("Africa/Johannesburg", c"SAST-2"),
    Zone::new("Asia/Dubai", c"LOC-4"),
    Zone::new("Asia/Kolkata", c"IST-5:30"),
    Zone::new("Asia/Kathmandu", c"LOC-5:45"),
    Zone::new("Asia/Bangkok", c"LOC-7"),
    Zone::new("Asia/Singapore", c"LOC-8"),
    Zone::new("Asia/Shanghai", c"CST-8"),
    Zone::new("Asia/Tokyo", c"JST-9"),
    Zone::new("Asia/Seoul", c"KST-9"),
    Zone::new("Australia/Perth", c"AWST-8"),
    Zone::new("Australia/Darwin", c"ACST-9:30"),
    Zone::new("Australia/Brisbane", c"AEST-10"),
    Zone::new("Australia/Adelaide", c"ACST-9:30ACDT,M10.1.0,M4.1.0/3"),
    Zone::new("Australia/Sydney", c"AEST-10AEDT,M10.1.0,M4.1.0/3"),
    Zone::new("Pacific/Auckland", c"NZST-12NZDT,M9.5.0,M4.1.0/3"),
];

pub(crate) fn find(name: &str) -> Option<Zone> {
    ZONES.iter().copied().find(|zone| zone.name == name)
}
