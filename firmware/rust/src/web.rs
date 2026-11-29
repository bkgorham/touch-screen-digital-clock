use std::{
    fmt::Write as _,
    net::Ipv4Addr,
    sync::{
        atomic::{AtomicBool, Ordering},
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

use crate::identity::SharedPassword;

#[derive(Default, Serialize)]
pub(crate) struct Status {
    pub diagnostics: crate::diagnostics::Diagnostics,
    pub timer_presets: Vec<crate::timer::Preset>,
    pub hostname: String,
    #[serde(skip)]
    pub address: Option<Ipv4Addr>,
    pub brightness: u32,
    pub display_schedule: (bool, u16, u16, u16),
    pub display_schedule_active: bool,
    pub auto_light: bool,
    pub light_raw: Option<u16>,
    pub light_dark: Option<u16>,
    pub light_bright: Option<u16>,
    pub light_error: Option<String>,
    pub light_status: &'static str,
    pub applied_brightness: u32,
    pub automatic_target: Option<u32>,
    pub twelve_hour: bool,
    pub timezone: &'static str,
    pub digit_colors: [u32; 4],
    pub colon_color: u32,
    pub alarm: (u16, bool, bool),
    pub bell_color: u32,
    pub stopwatch_color: u32,
    pub snooze_minutes: u8,
    pub alarm_ring_seconds: u16,
    pub snooze_active: bool,
    pub alarm_ringing: bool,
    pub next_alarm: Option<String>,
    pub zip: String,
    pub temperature: Option<i32>,
    pub weather: &'static str,
    pub weather_location: Option<String>,
    pub indoor_model: &'static str,
    pub indoor_status: &'static str,
    pub indoor: Option<(i32, u16)>,
    pub timer: (&'static str, u32),
    pub timer_default: u32,
    pub timer_ring_seconds: u16,
    pub timer_done: bool,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(crate) enum Command {
    ChangePassword {
        password: String,
    },
    Hostname {
        hostname: String,
    },
    Display {
        brightness: u32,
        twelve_hour: bool,
    },
    Timezone {
        name: String,
    },
    AutoLight {
        enabled: bool,
    },
    DisplaySchedule {
        enabled: bool,
        off: u16,
        on: u16,
        wake_seconds: Option<u16>,
    },
    CaptureLight {
        bright: bool,
    },
    DigitColors {
        colors: [u32; 4],
        colon: Option<u32>,
    },
    Alarm {
        minute: u16,
        enabled: bool,
        sound: bool,
        snooze_minutes: Option<u8>,
        ring_seconds: Option<u16>,
        bell_color: Option<u32>,
    },
    TestAlarm,
    SnoozeAlarm,
    Dismiss,
    Indoor {
        model: String,
    },
    Weather {
        zip: String,
    },
    TimerPresets {
        presets: [crate::timer::Preset; 3],
    },
    TimerDefault {
        seconds: u32,
    },
    TimerAlertDuration {
        seconds: u16,
        stopwatch_color: Option<u32>,
    },
    TimerStart {
        seconds: u32,
    },
    TimerPauseResume,
    TimerCancel,
    FactoryReset,
}

pub(crate) type Request = (Command, SyncSender<Result<(), &'static str>>);
pub(crate) type SharedStatus = Arc<Mutex<Status>>;

pub(crate) struct Servers {
    _secure: EspHttpServer<'static>,
    _redirect: EspHttpServer<'static>,
}

pub(crate) fn start(
    password: SharedPassword,
    status: SharedStatus,
    commands: SyncSender<Request>,
    reboot: Arc<AtomicBool>,
    maintenance: Arc<Mutex<()>>,
    tls: &'static crate::web_tls::Credentials,
    hostname: &str,
    ip: Ipv4Addr,
) -> Result<Servers> {
    const HTTPS_STACK_BYTES: usize = 16 * 1024;
    let mut server = EspHttpServer::new(&Configuration {
        stack_size: HTTPS_STACK_BYTES,
        max_open_sockets: 2,
        server_certificate: Some(tls.certificate()),
        private_key: Some(tls.private_key()),
        ..Default::default()
    })?;
    let boot_id = format!("{:08x}", unsafe { esp_idf_svc::sys::esp_random() });
    let probe_boot_id = boot_id.clone();
    server.fn_handler("/", Method::Head, move |request| -> Result<()> {
        request.into_response(
            204,
            None,
            &[
                ("Cache-Control", "no-store"),
                ("X-Clock-Boot", &probe_boot_id),
            ],
        )?;
        Ok(())
    })?;
    let logged_stack = AtomicBool::new(false);
    server.fn_handler("/", Method::Get, move |request| -> Result<()> {
        if !logged_stack.swap(true, Ordering::Relaxed) {
            let remaining =
                unsafe { esp_idf_svc::sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut()) };
            log::info!("HTTPS task minimum free stack after handshake: {remaining} bytes");
        }

        let (before, after) = include_str!("settings.html")
            .split_once("{{FIRMWARE_VERSION}}")
            .expect("settings page must include firmware version");
        let (before_zones, after_zones) = after
            .split_once("{{TIMEZONE_OPTIONS}}")
            .expect("settings page must include time zone options");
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
        response.write_all(before_zones.as_bytes())?;
        let mut options = String::new();
        for zone in crate::timezone::ZONES {
            write!(options, "<option>{}</option>", zone.name)?;
        }
        response.write_all(options.as_bytes())?;
        response.write_all(after_zones.as_bytes())?;
        Ok(())
    })?;
    server.fn_handler("/favicon.ico", Method::Get, |request| -> Result<()> {
        request
            .into_response(200, None, &[("Content-Type", "image/x-icon")])?
            .write_all(include_bytes!("favicon.ico"))?;
        Ok(())
    })?;
    let redirect_status = status.clone();
    let read_password = password.clone();
    server.fn_handler("/api/status", Method::Get, move |request| -> Result<()> {
        if !authorized(request.header("X-Clock-Code"), &read_password) {
            request
                .into_response(401, None, &[])?
                .write_all(b"Incorrect web password.")?;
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
    let write_password = password.clone();
    server.fn_handler(
        "/api/control",
        Method::Post,
        move |mut request| -> Result<()> {
            if !authorized(request.header("X-Clock-Code"), &write_password) {
                request
                    .into_response(401, None, &[])?
                    .write_all(b"Incorrect web password.")?;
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
            let success_message = if matches!(&command, Command::FactoryReset) {
                "Settings erased. The clock is restarting into first-run setup."
            } else {
                "Saved"
            };
            let (reply, answer) = mpsc::sync_channel(1);
            let outcome = if commands.try_send((command, reply)).is_ok() {
                answer.recv_timeout(Duration::from_secs(2)).ok()
            } else {
                None
            };
            let (status, text) = match outcome {
                Some(Ok(())) => (200, success_message),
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
    let update_password = password;
    server.fn_handler(
        "/api/firmware",
        Method::Post,
        move |mut request| -> Result<()> {
            // Keep a settings reset from racing flash writes.
            let maintenance_guard = maintenance.try_lock();
            let (status, message) = if !authorized(request.header("X-Clock-Code"), &update_password)
            {
                (401, "Incorrect web password.".to_owned())
            } else if maintenance_guard.is_err() {
                (409, "Clock maintenance is in progress.".to_owned())
            } else if reboot.load(Ordering::Acquire) {
                (
                    409,
                    "A firmware update is already ready to reboot.".to_owned(),
                )
            } else if request.header("Content-Type") != Some("application/octet-stream") {
                (415, "Select a clock application .bin file.".to_owned())
            } else if let Some(max_size) = crate::update::slot_size() {
                let size = request
                    .header("Content-Length")
                    .and_then(|value| value.parse::<usize>().ok());
                match size.filter(|size| (1..=max_size).contains(size)) {
                    Some(size) => {
                        match crate::update::receive(size, |buffer| Ok(request.read(buffer)?)) {
                            Ok(()) => (200, "Update verified. The clock is restarting.".to_owned()),
                            Err(error) => {
                                log::warn!("Firmware upload failed: {error:#}");
                                (400, format!("Update rejected: {error}"))
                            }
                        }
                    }
                    None => (
                        400,
                        format!("Firmware must fit in the {max_size}-byte OTA slot."),
                    ),
                }
            } else {
                (
                    409,
                    "Install the two-slot firmware over USB first.".to_owned(),
                )
            };
            if status == 200 {
                let sent = (|| -> Result<()> {
                    request
                        .into_response(
                            status,
                            None,
                            &[
                                ("Cache-Control", "no-store"),
                                ("Connection", "close"),
                                ("X-Clock-Boot", &boot_id),
                            ],
                        )?
                        .write_all(message.as_bytes())?;
                    Ok(())
                })();
                // A verified image remains scheduled even if the upload tab closes.
                reboot.store(true, Ordering::Release);
                sent?;
            } else {
                request
                    .into_response(status, None, &[("Cache-Control", "no-store")])?
                    .write_all(message.as_bytes())?;
            }
            Ok(())
        },
    )?;
    let redirect = start_redirect(hostname, ip, redirect_status)?;
    Ok(Servers {
        _secure: server,
        _redirect: redirect,
    })
}

fn start_redirect(
    hostname: &str,
    initial_ip: Ipv4Addr,
    status: SharedStatus,
) -> Result<EspHttpServer<'static>> {
    let mut server = EspHttpServer::new(&Configuration {
        ctrl_port: 32769,
        stack_size: 4096,
        max_open_sockets: 2,
        max_uri_handlers: 2,
        uri_match_wildcard: true,
        ..Default::default()
    })?;
    let hostname = format!("{hostname}.local");
    for method in [Method::Get, Method::Head] {
        let hostname = hostname.clone();
        let status = status.clone();
        server.fn_handler("/*", method, move |request| -> Result<()> {
            let host = request.header("Host").unwrap_or_default();
            let ip = status.lock().unwrap().address.unwrap_or(initial_ip);
            let location = crate::web_tls::redirect_location(host, &hostname, ip);
            request
                .into_response(
                    307,
                    Some("Temporary Redirect"),
                    &[("Location", &location), ("Cache-Control", "no-store")],
                )?
                .write_all(b"")?;
            Ok(())
        })?;
    }
    Ok(server)
}

fn authorized(received: Option<&str>, password: &SharedPassword) -> bool {
    received.is_some_and(|candidate| {
        password
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|stored| stored.verifies(candidate))
    })
}
