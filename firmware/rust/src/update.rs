const IMAGE_MARKER: &[u8] = b"~touch-screen-digital-clock/esp32/ota-v1";

#[derive(Default)]
struct ImageMarker {
    matched: usize,
    found: bool,
}

impl ImageMarker {
    fn inspect(&mut self, bytes: &[u8]) {
        if self.found {
            return;
        }
        for &byte in bytes {
            if byte == IMAGE_MARKER[self.matched] {
                self.matched += 1;
                if self.matched == IMAGE_MARKER.len() {
                    self.found = true;
                    return;
                }
            } else {
                // The opening marker byte does not appear again in the marker.
                self.matched = usize::from(byte == IMAGE_MARKER[0]);
            }
        }
    }
}

#[cfg(target_os = "espidf")]
pub(crate) use device::{
    confirm_running, pending_verification, receive, running_partition_label, slot_size,
};

#[cfg(target_os = "espidf")]
mod device {
    use std::{
        ffi::CStr,
        ptr,
        time::{Duration, Instant},
    };

    use anyhow::{ensure, Context, Result};
    use esp_idf_svc::{
        ota::{EspOta, SlotState},
        sys::{
            esp_ota_abort, esp_ota_begin, esp_ota_end, esp_ota_get_app_partition_count,
            esp_ota_get_next_update_partition, esp_ota_get_running_partition, esp_ota_handle_t,
            esp_ota_set_boot_partition, esp_ota_write, EspError, OTA_WITH_SEQUENTIAL_WRITES,
        },
    };

    use super::ImageMarker;

    pub(crate) fn slot_size() -> Option<usize> {
        if unsafe { esp_ota_get_app_partition_count() } < 2 {
            return None;
        }
        let next = unsafe { esp_ota_get_next_update_partition(ptr::null()).as_ref() }?;
        Some(next.size as usize)
    }

    pub(crate) fn running_partition_label() -> Option<&'static str> {
        // ESP-IDF owns this descriptor; it remains valid for the life of the application.
        let partition = unsafe { esp_ota_get_running_partition().as_ref() }?;
        unsafe { CStr::from_ptr(partition.label.as_ptr()) }
            .to_str()
            .ok()
    }

    pub(crate) fn pending_verification() -> Result<bool> {
        Ok(EspOta::new()?.get_running_slot()?.state == SlotState::Unverified)
    }

    pub(crate) fn confirm_running() -> Result<()> {
        EspOta::new()?.mark_running_slot_valid()?;
        Ok(())
    }

    struct PendingUpdate(Option<esp_ota_handle_t>);

    impl Drop for PendingUpdate {
        fn drop(&mut self) {
            if let Some(handle) = self.0.take() {
                unsafe { esp_ota_abort(handle) };
            }
        }
    }

    pub(crate) fn receive(
        length: usize,
        mut read: impl FnMut(&mut [u8]) -> Result<usize>,
    ) -> Result<()> {
        log::info!("OTA upload started: {length} bytes");
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut buffer = [0; 1024];
        let first = read(&mut buffer[..length.min(1024)])?;
        ensure!(
            first > 0 && buffer[0] == 0xe9,
            "Select the clock application .bin, not the merged USB image."
        );
        let mut marker = ImageMarker::default();
        marker.inspect(&buffer[..first]);

        let _ota = EspOta::new()?;
        let partition = unsafe { esp_ota_get_next_update_partition(ptr::null()) };
        let mut handle = 0;
        // The ESP-IDF sequential mode erases sectors as each write reaches them.
        EspError::convert(unsafe {
            esp_ota_begin(partition, OTA_WITH_SEQUENTIAL_WRITES as usize, &mut handle)
        })
        .context("Could not open the inactive OTA slot")?;
        let mut pending = PendingUpdate(Some(handle));
        let write = |bytes: &[u8]| {
            EspError::convert(unsafe { esp_ota_write(handle, bytes.as_ptr().cast(), bytes.len()) })
                .context("Could not write the inactive OTA slot")
        };
        write(&buffer[..first])?;
        log::info!("OTA first chunk written");
        let mut remaining = length - first;
        let mut next_report = 256 * 1024;
        while remaining != 0 {
            ensure!(Instant::now() < deadline, "Firmware upload timed out.");
            let size = remaining.min(buffer.len());
            let count = read(&mut buffer[..size])?;
            ensure!(count > 0, "Firmware upload ended early.");
            marker.inspect(&buffer[..count]);
            write(&buffer[..count])?;
            remaining -= count;
            let written = length - remaining;
            if written >= next_report {
                log::info!("OTA progress: {written}/{length} bytes");
                next_report += 256 * 1024;
            }
        }
        ensure!(
            marker.found,
            "This image is missing the clock firmware identifier."
        );
        log::info!("OTA upload received; verifying image");
        // esp_ota_end consumes the handle even if image validation fails.
        pending.0 = None;
        EspError::convert(unsafe { esp_ota_end(handle) })
            .context("OTA image verification failed")?;
        EspError::convert(unsafe { esp_ota_set_boot_partition(partition) })
            .context("Could not select the verified OTA image")?;
        log::info!("OTA image verified and selected for next boot");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_clock_image_marker_across_every_chunk_boundary() {
        for split in 0..=IMAGE_MARKER.len() {
            let mut marker = ImageMarker::default();
            marker.inspect(b"noise~partial");
            marker.inspect(&IMAGE_MARKER[..split]);
            marker.inspect(&IMAGE_MARKER[split..]);
            assert!(marker.found);
        }
    }

    #[test]
    fn rejects_foreign_and_incomplete_markers() {
        let mut marker = ImageMarker::default();
        marker.inspect(b"foreign firmware~touch-screen-digital-clock/esp32/ota");
        assert!(!marker.found);
    }
}
