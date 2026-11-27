use std::{
    sync::{
        mpsc::{self, SyncSender},
        Arc, Mutex,
    },
    time::Duration,
};

use anyhow::Result;
use esp_idf_svc::http::{
    server::{Configuration, EspHttpServer},
    Method,
};
use esp_idf_svc::io::Write;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize)]
pub(crate) struct Status {
    pub brightness: u32,
    pub auto_light: bool,
    pub light_raw: Option<u16>,
    pub light_status: &'static str,
    pub applied_brightness: u32,
    pub twelve_hour: bool,
    pub digit_colors: [u32; 4],
    pub alarm: (u16, bool, bool),
    pub zip: String,
    pub temperature: Option<i32>,
    pub weather: &'static str,
    pub indoor_model: &'static str,
    pub indoor_status: &'static str,
    pub indoor: Option<(i32, u16)>,
    pub timer: (&'static str, u32),
    pub timer_done: bool,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(crate) enum Command {
    Display {
        brightness: u32,
        twelve_hour: bool,
    },
    AutoLight {
        enabled: bool,
    },
    CaptureLight {
        bright: bool,
    },
    DigitColors {
        colors: [u32; 4],
    },
    Alarm {
        minute: u16,
        enabled: bool,
        sound: bool,
    },
    TestAlarm,
    Dismiss,
    Indoor {
        model: String,
    },
    Weather {
        zip: String,
    },
    TimerStart {
        seconds: u32,
    },
    TimerPauseResume,
    TimerCancel,
}

pub(crate) type Request = (Command, SyncSender<Result<(), &'static str>>);
pub(crate) type SharedStatus = Arc<Mutex<Status>>;

pub(crate) fn start(
    code: &str,
    status: SharedStatus,
    commands: SyncSender<Request>,
) -> Result<EspHttpServer<'static>> {
    let mut server = EspHttpServer::new(&Configuration {
        stack_size: 8192,
        ..Default::default()
    })?;
    server.fn_handler("/", Method::Get, |request| -> Result<()> {
        let (before, after) = include_str!("settings.html")
            .split_once("{{FIRMWARE_VERSION}}")
            .expect("settings page must include firmware version");
        let version = env!("CARGO_PKG_VERSION");
        let mut response = request.into_response(
            200,
            None,
            &[
                ("Content-Type", "text/html; charset=utf-8"),
                ("Cache-Control", "no-store"),
                ("X-Content-Type-Options", "nosniff"),
                ("X-Frame-Options", "DENY"),
                ("X-Clock-Firmware", version),
            ],
        )?;
        response.write_all(before.as_bytes())?;
        response.write_all(version.as_bytes())?;
        response.write_all(after.as_bytes())?;
        Ok(())
    })?;
    let read_code = code.to_owned();
    server.fn_handler("/api/status", Method::Get, move |request| -> Result<()> {
        if !authorized(request.header("X-Clock-Code"), &read_code) {
            request
                .into_response(401, None, &[])?
                .write_all(b"Check the code on the clock.")?;
            return Ok(());
        }
        let body = serde_json::to_vec(&*status.lock().unwrap())?;
        request
            .into_response(
                200,
                None,
                &[
                    ("Content-Type", "application/json"),
                    ("Cache-Control", "no-store"),
                ],
            )?
            .write_all(&body)?;
        Ok(())
    })?;
    let write_code = code.to_owned();
    server.fn_handler(
        "/api/control",
        Method::Post,
        move |mut request| -> Result<()> {
            if !authorized(request.header("X-Clock-Code"), &write_code) {
                request
                    .into_response(401, None, &[])?
                    .write_all(b"Check the code on the clock.")?;
                return Ok(());
            }
            let size = request
                .header("Content-Length")
                .and_then(|value| value.parse::<usize>().ok());
            let Some(size) = size.filter(|size| (1..=384).contains(size)) else {
                request
                    .into_response(400, None, &[])?
                    .write_all(b"Invalid request size.")?;
                return Ok(());
            };
            let mut body = [0; 384];
            let mut read = 0;
            while read < size {
                let count = request.read(&mut body[read..size])?;
                if count == 0 {
                    break;
                }
                read += count;
            }
            let command = match serde_json::from_slice::<Command>(&body[..read]) {
                Ok(command) if read == size => command,
                _ => {
                    request
                        .into_response(400, None, &[])?
                        .write_all(b"Invalid settings.")?;
                    return Ok(());
                }
            };
            let (reply, answer) = mpsc::sync_channel(1);
            let outcome = if commands.try_send((command, reply)).is_ok() {
                answer.recv_timeout(Duration::from_secs(2)).ok()
            } else {
                None
            };
            let (status, text) = match outcome {
                Some(Ok(())) => (200, "Saved"),
                Some(Err(message)) => (400, message),
                None => (
                    503,
                    "Clock is busy. Check the current settings before retrying.",
                ),
            };
            request
                .into_response(status, None, &[("Cache-Control", "no-store")])?
                .write_all(text.as_bytes())?;
            Ok(())
        },
    )?;
    Ok(server)
}

fn authorized(received: Option<&str>, code: &str) -> bool {
    received.is_some_and(|received| {
        received.len() == code.len()
            && received
                .bytes()
                .zip(code.bytes())
                .fold(0, |difference, (a, b)| difference | (a ^ b))
                == 0
    })
}

pub(crate) fn new_code() -> String {
    let mut random = [0_u8; 8];
    // Called after Wi-Fi is up, when the ESP32 hardware RNG has an entropy source.
    unsafe { esp_idf_svc::sys::esp_fill_random(random.as_mut_ptr().cast(), random.len()) };
    random.iter().map(|byte| format!("{byte:02X}")).collect()
}
