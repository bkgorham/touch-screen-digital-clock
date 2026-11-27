pub(crate) fn normalize_hostname(input: &str) -> Option<String> {
    let name = input.trim().to_ascii_lowercase();
    let bytes = name.as_bytes();
    if !(1..=30).contains(&bytes.len())
        || !bytes[0].is_ascii_alphanumeric()
        || !bytes[bytes.len() - 1].is_ascii_alphanumeric()
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        || !bytes.iter().any(u8::is_ascii_alphabetic)
    {
        return None;
    }
    Some(name)
}

pub(crate) fn valid_password(value: &str) -> bool {
    (8..=64).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_graphic())
}

#[cfg(target_os = "espidf")]
pub(crate) use device::*;

#[cfg(target_os = "espidf")]
mod device {
    use std::{
        ffi::CString,
        sync::{Arc, Mutex},
    };

    use anyhow::{ensure, Result};
    use esp_idf_svc::{
        handle::RawHandle,
        netif::EspNetif,
        nvs::EspDefaultNvs,
        sys::{
            esp_fill_random, esp_mac_type_t_ESP_MAC_WIFI_STA, esp_netif_set_hostname, esp_read_mac,
            mbedtls_sha256, EspError,
        },
    };

    use super::{normalize_hostname, valid_password};

    const PASSWORD_KEY: &str = "web-password";
    const HOST_KEY: &str = "web-hostname";
    const SETUP_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

    pub(crate) type SharedPassword = Arc<Mutex<Option<Password>>>;

    pub(crate) enum Password {
        Setup([u8; 8]),
        Custom([u8; 48]),
    }

    impl Password {
        pub(crate) fn load(nvs: &EspDefaultNvs) -> Result<Option<Self>> {
            let mut storage = [0; 48];
            let value = nvs.get_blob(PASSWORD_KEY, &mut storage)?;
            Ok(match value {
                Some(bytes)
                    if bytes.len() == 8
                        && bytes.iter().all(|byte| SETUP_ALPHABET.contains(byte)) =>
                {
                    Some(Self::Setup(bytes.try_into()?))
                }
                Some(bytes) if bytes.len() == 48 => Some(Self::Custom(bytes.try_into()?)),
                _ => None,
            })
        }

        pub(crate) fn initialize(nvs: &mut EspDefaultNvs) -> Result<Self> {
            let mut bytes: [u8; 8] = random();
            for byte in &mut bytes {
                *byte = SETUP_ALPHABET[usize::from(*byte & 31)];
            }
            nvs.set_blob(PASSWORD_KEY, &bytes)?;
            Ok(Self::Setup(bytes))
        }

        pub(crate) fn change(nvs: &mut EspDefaultNvs, value: &str) -> Result<Self> {
            ensure!(
                valid_password(value),
                "Password must be 8–64 printable ASCII characters without spaces."
            );
            let salt: [u8; 16] = random();
            let mut bytes = [0; 48];
            bytes[..16].copy_from_slice(&salt);
            bytes[16..].copy_from_slice(&digest(&salt, value)?);
            nvs.set_blob(PASSWORD_KEY, &bytes)?;
            Ok(Self::Custom(bytes))
        }

        pub(crate) fn setup_value(&self) -> Option<&str> {
            match self {
                Self::Setup(bytes) => std::str::from_utf8(bytes).ok(),
                Self::Custom(_) => None,
            }
        }

        pub(crate) fn verifies(&self, value: &str) -> bool {
            if !valid_password(value) {
                return false;
            }
            match self {
                Self::Setup(bytes) => same(bytes, value.as_bytes()),
                Self::Custom(bytes) => {
                    digest(&bytes[..16], value).is_ok_and(|hash| same(&bytes[16..], &hash))
                }
            }
        }
    }

    fn random<const N: usize>() -> [u8; N] {
        let mut bytes = [0; N];
        // Called while the Wi-Fi radio supplies entropy to the ESP32 RNG.
        unsafe { esp_fill_random(bytes.as_mut_ptr().cast(), N) };
        bytes
    }

    fn digest(salt: &[u8], value: &str) -> Result<[u8; 32]> {
        let mut input = [0; 80];
        input[..16].copy_from_slice(salt);
        input[16..16 + value.len()].copy_from_slice(value.as_bytes());
        let mut output = [0; 32];
        let result =
            unsafe { mbedtls_sha256(input.as_ptr(), 16 + value.len(), output.as_mut_ptr(), 0) };
        ensure!(result == 0, "Could not hash password.");
        Ok(output)
    }

    fn same(expected: &[u8], actual: &[u8]) -> bool {
        expected.len() == actual.len()
            && expected
                .iter()
                .zip(actual)
                .fold(0, |difference, (&a, &b)| difference | (a ^ b))
                == 0
    }

    pub(crate) fn hostname(nvs: &EspDefaultNvs) -> Result<String> {
        let mut buffer = [0; 31];
        if let Some(name) = nvs
            .get_str(HOST_KEY, &mut buffer)?
            .and_then(normalize_hostname)
        {
            return Ok(name);
        }
        let mut mac = [0; 6];
        EspError::check_and_return(
            unsafe { esp_read_mac(mac.as_mut_ptr(), esp_mac_type_t_ESP_MAC_WIFI_STA) },
            (),
        )?;
        let mut name = String::from("touch-clock-");
        for byte in mac {
            use std::fmt::Write;
            write!(&mut name, "{byte:02x}")?;
        }
        Ok(name)
    }

    pub(crate) fn set_hostname(nvs: &mut EspDefaultNvs, value: &str) -> Result<()> {
        nvs.set_str(HOST_KEY, value)?;
        Ok(())
    }

    pub(crate) fn apply_hostname(netif: &EspNetif, hostname: &str) -> Result<()> {
        let name = CString::new(hostname)?;
        EspError::check_and_return(
            unsafe { esp_netif_set_hostname(netif.handle(), name.as_ptr()) },
            (),
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_limits_hostnames() {
        assert_eq!(
            normalize_hostname(" Kitchen-Clock-2 "),
            Some("kitchen-clock-2".into())
        );
        for invalid in [
            "",
            "123",
            "-clock",
            "clock-",
            "clock.local",
            "name here",
            &"a".repeat(31),
        ] {
            assert_eq!(normalize_hostname(invalid), None);
        }
    }

    #[test]
    fn enforces_password_header_safe_characters() {
        assert!(valid_password("AB34CDE5"));
        assert!(valid_password("Mixed!Case-27"));
        assert!(!valid_password("short"));
        assert!(!valid_password("contains spaces"));
        assert!(!valid_password("abc\rdefg"));
        assert!(!valid_password(&"x".repeat(65)));
    }
}
