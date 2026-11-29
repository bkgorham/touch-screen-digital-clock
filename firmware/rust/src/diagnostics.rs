use esp_idf_svc::{
    nvs::EspDefaultNvs,
    sys::{
        esp_reset_reason_t, esp_reset_reason_t_ESP_RST_BROWNOUT as ESP_RST_BROWNOUT,
        esp_reset_reason_t_ESP_RST_DEEPSLEEP as ESP_RST_DEEPSLEEP,
        esp_reset_reason_t_ESP_RST_EXT as ESP_RST_EXT,
        esp_reset_reason_t_ESP_RST_INT_WDT as ESP_RST_INT_WDT,
        esp_reset_reason_t_ESP_RST_PANIC as ESP_RST_PANIC,
        esp_reset_reason_t_ESP_RST_POWERON as ESP_RST_POWERON,
        esp_reset_reason_t_ESP_RST_SDIO as ESP_RST_SDIO,
        esp_reset_reason_t_ESP_RST_SW as ESP_RST_SW,
        esp_reset_reason_t_ESP_RST_TASK_WDT as ESP_RST_TASK_WDT,
        esp_reset_reason_t_ESP_RST_WDT as ESP_RST_WDT,
    },
};
use serde::Serialize;

const CRASH_KEY: &str = "diag-crash";
const IMAGE_KEY: &str = "diag-image";

#[derive(Default, Serialize)]
pub(crate) struct Diagnostics {
    pub firmware: &'static str,
    pub slot: Option<&'static str>,
    pub uptime_seconds: u64,
    pub reset: &'static str,
    pub last_abnormal_reset: Option<&'static str>,
    pub wifi: &'static str,
    pub rssi: Option<i8>,
    pub last_sync: Option<u64>,
    pub last_healthy_image: Option<String>,
}

fn reset_label(reason: esp_reset_reason_t) -> &'static str {
    match reason {
        ESP_RST_POWERON => "Power on",
        ESP_RST_EXT => "External reset",
        ESP_RST_SW => "Software restart",
        ESP_RST_PANIC => "Panic",
        ESP_RST_INT_WDT => "Interrupt watchdog",
        ESP_RST_TASK_WDT => "Task watchdog",
        ESP_RST_WDT => "Other watchdog",
        ESP_RST_DEEPSLEEP => "Deep sleep wake",
        ESP_RST_BROWNOUT => "Brownout",
        ESP_RST_SDIO => "SDIO reset",
        _ => "Unknown",
    }
}

impl Diagnostics {
    pub(crate) fn load(nvs: &EspDefaultNvs, reason: esp_reset_reason_t) -> Self {
        let abnormal = matches!(
            reason,
            ESP_RST_PANIC | ESP_RST_INT_WDT | ESP_RST_TASK_WDT | ESP_RST_WDT | ESP_RST_BROWNOUT
        );
        if abnormal {
            if let Err(error) = nvs.set_u32(CRASH_KEY, reason) {
                log::warn!("Could not save reset diagnostics: {error}");
            }
        }
        Self {
            firmware: env!("CARGO_PKG_VERSION"),
            slot: crate::update::running_partition_label(),
            reset: reset_label(reason),
            last_abnormal_reset: if abnormal {
                Some(reset_label(reason))
            } else {
                nvs.get_u32(CRASH_KEY).ok().flatten().map(reset_label)
            },
            last_healthy_image: nvs
                .get_str(IMAGE_KEY, &mut [0; 64])
                .ok()
                .flatten()
                .map(str::to_owned),
            ..Self::default()
        }
    }

    pub(crate) fn record_healthy_image(&mut self, nvs: &mut EspDefaultNvs) {
        let image = format!(
            "{} ({})",
            self.firmware,
            self.slot.unwrap_or("unknown slot")
        );
        if self.last_healthy_image.as_deref() == Some(&image) {
            return;
        }
        match nvs.set_str(IMAGE_KEY, &image) {
            Ok(()) => self.last_healthy_image = Some(image),
            Err(error) => log::warn!("Could not save firmware diagnostics: {error}"),
        }
    }
}
