pub(crate) const BUTTON_Y: i32 = 191;
pub(crate) const BUTTON_HEIGHT: u32 = 40;
pub(crate) const CANCEL: (i32, u32) = (164, 146);
pub(crate) const ERASE: (i32, u32) = (10, 146);

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Cancel,
    Erase,
}

pub(crate) fn hit(x: i32, y: i32) -> Option<Action> {
    if !(BUTTON_Y..BUTTON_Y + BUTTON_HEIGHT as i32).contains(&y) {
        return None;
    }
    [(CANCEL, Action::Cancel), (ERASE, Action::Erase)]
        .into_iter()
        .find_map(|((left, width), action)| {
            (left..left + width as i32).contains(&x).then_some(action)
        })
}

#[cfg(target_os = "espidf")]
pub(crate) const SETTINGS_NAMESPACE: &std::ffi::CStr = c"touch-clock";

#[cfg(target_os = "espidf")]
pub(crate) fn erase_settings() -> Result<(), esp_idf_svc::sys::EspError> {
    use esp_idf_svc::sys::{
        nvs_close, nvs_commit, nvs_erase_all, nvs_open, nvs_open_mode_t_NVS_READWRITE, EspError,
    };

    // Use a second handle to the application's namespace. Leave the other
    // NVS namespaces, bootloader, and both application slots intact.
    let mut handle = 0;
    EspError::check_and_return(
        unsafe {
            nvs_open(
                SETTINGS_NAMESPACE.as_ptr(),
                nvs_open_mode_t_NVS_READWRITE,
                &mut handle,
            )
        },
        (),
    )?;
    let result = EspError::check_and_return(unsafe { nvs_erase_all(handle) }, ())
        .and_then(|()| EspError::check_and_return(unsafe { nvs_commit(handle) }, ()));
    unsafe { nvs_close(handle) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirms_only_inside_the_erase_button() {
        assert_eq!(hit(75, 210), Some(Action::Erase));
        // Tapping the same place as Reset on the clock face cancels.
        assert_eq!(hit(280, 210), Some(Action::Cancel));
        assert_eq!(hit(160, 210), None);
        assert_eq!(hit(250, 190), None);
        assert_eq!(hit(310, 210), None);
    }
}
