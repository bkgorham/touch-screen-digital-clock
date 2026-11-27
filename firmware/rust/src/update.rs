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
pub(crate) use device::{confirm_running, pending_verification, receive, slot_size};

#[cfg(target_os = "espidf")]
mod device {
    use std::{
        ptr,
        time::{Duration, Instant},
    };

    use anyhow::{ensure, Result};
    use esp_idf_svc::{
        ota::{EspOta, SlotState},
        sys::{esp_ota_get_app_partition_count, esp_ota_get_next_update_partition},
    };

    use super::ImageMarker;

    pub(crate) fn slot_size() -> Option<usize> {
        if unsafe { esp_ota_get_app_partition_count() } < 2 {
            return None;
        }
        let next = unsafe { esp_ota_get_next_update_partition(ptr::null()).as_ref() }?;
        Some(next.size as usize)
    }

    pub(crate) fn pending_verification() -> Result<bool> {
        Ok(EspOta::new()?.get_running_slot()?.state == SlotState::Unverified)
    }

    pub(crate) fn confirm_running() -> Result<()> {
        EspOta::new()?.mark_running_slot_valid()?;
        Ok(())
    }

    pub(crate) fn receive(
        length: usize,
        mut read: impl FnMut(&mut [u8]) -> Result<usize>,
    ) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut buffer = [0; 1024];
        let first = read(&mut buffer[..length.min(1024)])?;
        ensure!(
            first > 0 && buffer[0] == 0xe9,
            "Select the clock application .bin, not the merged USB image."
        );
        let mut marker = ImageMarker::default();
        marker.inspect(&buffer[..first]);

        let mut ota = EspOta::new()?;
        let mut update = ota.initiate_update()?;
        update.write(&buffer[..first])?;
        let mut remaining = length - first;
        while remaining != 0 {
            ensure!(Instant::now() < deadline, "Firmware upload timed out.");
            let size = remaining.min(buffer.len());
            let count = read(&mut buffer[..size])?;
            ensure!(count > 0, "Firmware upload ended early.");
            marker.inspect(&buffer[..count]);
            update.write(&buffer[..count])?;
            remaining -= count;
        }
        ensure!(
            marker.found,
            "This image is missing the clock firmware identifier."
        );
        // ESP-IDF checks the complete image before changing the next boot slot.
        update.complete()?;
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
