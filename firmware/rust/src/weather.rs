use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, ensure, Result};
use esp_idf_svc::{
    http::client::{Configuration, EspHttpConnection, FollowRedirectsPolicy},
    sys::{
        esp_crt_bundle_attach, heap_caps_get_free_size, heap_caps_get_largest_free_block,
        MALLOC_CAP_8BIT, MALLOC_CAP_INTERNAL,
    },
};
use serde_json::Value;

pub(crate) const DEFAULT_REFRESH_MINUTES: u16 = 15;
pub(crate) const REFRESH_RANGE: std::ops::RangeInclusive<u16> = 15..=240;
pub(crate) const REFRESH_KEY: &str = "weather-refresh";

pub(crate) fn valid_zip(zip: &str) -> bool {
    zip.is_empty() || (zip.len() == 5 && zip.bytes().all(|byte| byte.is_ascii_digit()))
}

pub(crate) struct Weather {
    pub(crate) zip: String,
    pub(crate) reading: Option<Reading>,
    pub(crate) location: Option<String>,
    pub(crate) refresh_minutes: u16,
    pub(crate) status: &'static str,
    attempted: Option<Instant>,
    measured: Option<Instant>,
    worker: Option<(SyncSender<String>, Receiver<WeatherResult>)>,
    pending: bool,
}

struct Location {
    zip: String,
    name: Option<String>,
    latitude: f64,
    longitude: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Reading {
    pub(crate) temperature: i32,
    pub(crate) humidity: Option<u8>,
}

type WeatherResult = (String, Option<String>, Result<Reading>);

impl Weather {
    pub(crate) fn new(zip: String, refresh_minutes: Option<u16>) -> Self {
        let mut weather = Self {
            zip: String::new(),
            reading: None,
            location: None,
            refresh_minutes: refresh_minutes
                .filter(|minutes| REFRESH_RANGE.contains(minutes))
                .unwrap_or(DEFAULT_REFRESH_MINUTES),
            status: "",
            attempted: None,
            measured: None,
            worker: None,
            pending: false,
        };
        weather.set_zip(zip);
        weather
    }

    pub(crate) fn set_zip(&mut self, zip: String) {
        self.zip = zip;
        self.reading = None;
        self.location = None;
        self.attempted = None;
        self.measured = None;
        self.status = if self.zip.is_empty() {
            "Set a US ZIP code in Settings"
        } else {
            "Waiting for weather"
        };
    }

    #[inline(never)]
    pub(crate) fn tick(&mut self, ready: bool) {
        if let Some((_, results)) = &self.worker {
            match results.try_recv() {
                Ok((zip, location, result)) => {
                    self.pending = false;
                    if zip == self.zip {
                        self.location = location;
                        match result {
                            Ok(reading) => {
                                self.reading = Some(reading);
                                self.measured = Some(Instant::now());
                                self.status = "Updated";
                            }
                            Err(error) => {
                                log::warn!("Weather update: {error}");
                                self.status = "Weather unavailable";
                            }
                        }
                    } else {
                        self.attempted = None;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                    self.pending = false;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        let refresh = Duration::from_secs(u64::from(self.refresh_minutes) * 60);
        if self.measured.is_some_and(|at| at.elapsed() >= refresh * 2) {
            self.reading = None;
            self.measured = None;
            self.status = "Weather unavailable";
        }

        if !ready || self.zip.is_empty() || self.pending {
            return;
        }
        let interval = if self.status == "Updated" {
            refresh
        } else {
            Duration::from_secs(300)
        };
        if self.attempted.is_some_and(|at| at.elapsed() < interval) {
            return;
        }
        self.attempted = Some(Instant::now());
        if self.worker.is_none() {
            match spawn_worker() {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    log::warn!("Could not start weather worker: {error}");
                    self.status = "Weather unavailable";
                    return;
                }
            }
        }
        if let Some((requests, _)) = &self.worker {
            self.pending = requests.try_send(self.zip.clone()).is_ok();
        }
    }
}

fn spawn_worker() -> std::io::Result<(SyncSender<String>, Receiver<WeatherResult>)> {
    let (requests, jobs) = mpsc::sync_channel::<String>(1);
    let (output, results) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("weather".into())
        .stack_size(10 * 1024)
        .spawn(move || {
            let mut coordinates = None;
            let mut last_stack = None;
            while let Ok(zip) = jobs.recv() {
                let caps = MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT;
                let (free, largest) = unsafe {
                    (heap_caps_get_free_size(caps), heap_caps_get_largest_free_block(caps))
                };
                log::info!("Weather fetch starting: internal heap {free} bytes free, largest block {largest} bytes");
                let result = fetch_weather(&zip, &mut coordinates);
                let free_stack = crate::task_stack_headroom();
                if last_stack.is_none_or(|previous| free_stack < previous) {
                    log::info!("Weather task minimum free stack: {free_stack} bytes");
                    last_stack = Some(free_stack);
                }
                let name = coordinates
                    .as_ref()
                    .filter(|location| location.zip == zip)
                    .and_then(|location| location.name.clone());
                if output.send((zip, name, result)).is_err() {
                    break;
                }
            }
        })?;
    Ok((requests, results))
}

fn fetch_weather(zip: &str, coordinates: &mut Option<Location>) -> Result<Reading> {
    if !coordinates
        .as_ref()
        .is_some_and(|location| location.zip == zip)
    {
        let response = get_json(&format!("https://api.zippopotam.us/us/{zip}"))?;
        let place = &response["places"][0];
        let coordinate = |field: &str, limit: f64| -> Result<f64> {
            let value: f64 = place[field]
                .as_str()
                .ok_or_else(|| anyhow!("ZIP lookup missing coordinates"))?
                .parse()?;
            ensure!(
                value.is_finite() && value.abs() <= limit,
                "invalid ZIP coordinates"
            );
            Ok(value)
        };
        let name = place["place name"]
            .as_str()
            .zip(place["state"].as_str())
            .filter(|(city, state)| !city.is_empty() && !state.is_empty())
            .map(|(city, state)| format!("{city}, {state}"));
        *coordinates = Some(Location {
            zip: zip.to_owned(),
            name,
            latitude: coordinate("latitude", 90.0)?,
            longitude: coordinate("longitude", 180.0)?,
        });
    }
    let Location {
        latitude: lat,
        longitude: lon,
        ..
    } = coordinates.as_ref().unwrap();
    let response = get_json(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m&temperature_unit=fahrenheit"
    ))?;
    let value = response["current"]["temperature_2m"]
        .as_f64()
        .filter(|value| (-99.0..=200.0).contains(value))
        .ok_or_else(|| anyhow!("invalid outdoor temperature"))?;
    let humidity = response["current"]["relative_humidity_2m"]
        .as_f64()
        .filter(|value| (0.0..=100.0).contains(value))
        .map(|value| value.round() as u8);
    Ok(Reading {
        temperature: value.round() as i32,
        humidity,
    })
}

fn get_json(url: &str) -> Result<Value> {
    use embedded_svc::http::client::Client;
    let mut client = Client::wrap(EspHttpConnection::new(&Configuration {
        timeout: Some(Duration::from_secs(5)),
        follow_redirects_policy: FollowRedirectsPolicy::FollowNone,
        crt_bundle_attach: Some(esp_crt_bundle_attach),
        ..Default::default()
    })?);
    let mut response = client.get(url)?.submit()?;
    ensure!(response.status() == 200, "HTTP {}", response.status());
    let mut body = Vec::new();
    let mut buffer = [0; 512];
    loop {
        let count = response.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        ensure!(body.len() + count <= 4096, "weather response too large");
        body.extend_from_slice(&buffer[..count]);
    }
    Ok(serde_json::from_slice(&body)?)
}
