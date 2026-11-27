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
