fn subject_alt_names(hostname: &str, ip: [u8; 4]) -> Vec<u8> {
    let name = format!("{hostname}.local");
    let mut bytes = vec![0x30, (name.len() + 8) as u8, 0x82, name.len() as u8];
    bytes.extend_from_slice(name.as_bytes());
    bytes.extend_from_slice(&[0x87, 4]);
    bytes.extend_from_slice(&ip);
    bytes
}

pub(crate) fn redirect_location(host: &str, hostname: &str, ip: std::net::Ipv4Addr) -> String {
    let host = host.strip_suffix(":80").unwrap_or(host);
    // Never reflect an arbitrary Host header into a redirect.
    if host.eq_ignore_ascii_case(hostname) {
        format!("https://{hostname}/")
    } else {
        format!("https://{ip}/")
    }
}

#[cfg(target_os = "espidf")]
pub(crate) use device::{credentials, invalidate_saved_identity, Credentials};

#[cfg(target_os = "espidf")]
mod device {
    use std::{
        ffi::{c_void, CString},
        mem::MaybeUninit,
        net::Ipv4Addr,
        ptr,
        sync::OnceLock,
    };

    use anyhow::{bail, ensure, Result};
    use esp_idf_svc::{nvs::EspDefaultNvs, sys::*, tls::X509};

    use super::subject_alt_names;

    const NVS_KEY: &str = "web-tls-v1";
    static CERTIFICATE: OnceLock<Credentials> = OnceLock::new();

    pub(crate) struct Credentials {
        certificate: Vec<u8>,
        private_key: Vec<u8>,
    }

    impl Credentials {
        pub(crate) fn certificate(&'static self) -> X509<'static> {
            X509::der(&self.certificate)
        }

        pub(crate) fn private_key(&'static self) -> X509<'static> {
            X509::der(&self.private_key)
        }
    }

    pub(crate) fn invalidate_saved_identity(nvs: &mut EspDefaultNvs) -> Result<()> {
        nvs.remove(NVS_KEY)?;
        Ok(())
    }

    pub(crate) fn credentials(
        nvs: &mut EspDefaultNvs,
        hostname: &str,
        ip: Ipv4Addr,
    ) -> Result<&'static Credentials> {
        if let Some(credentials) = CERTIFICATE.get() {
            return Ok(credentials);
        }
        let identity = format!("{hostname}.local/{ip}\0");
        let mut buffer = vec![0; 1024];
        let saved = nvs
            .get_blob(NVS_KEY, &mut buffer)?
            .and_then(|blob| blob.strip_prefix(identity.as_bytes()))
            .and_then(|data| {
                let length = u16::from_be_bytes([*data.first()?, *data.get(1)?]) as usize;
                let (certificate, private_key) = data.get(2..)?.split_at_checked(length)?;
                if certificate.first() != Some(&0x30) || private_key.first() != Some(&0x30) {
                    return None;
                }
                Some(Credentials {
                    certificate: certificate.to_vec(),
                    private_key: private_key.to_vec(),
                })
            });
        let credentials = match saved {
            Some(credentials) => credentials,
            None => {
                let credentials = generate(hostname, ip.octets())?;
                let mut blob = identity.into_bytes();
                blob.extend_from_slice(&(credentials.certificate.len() as u16).to_be_bytes());
                blob.extend_from_slice(&credentials.certificate);
                blob.extend_from_slice(&credentials.private_key);
                ensure!(
                    blob.len() <= buffer.len(),
                    "TLS identity does not fit in storage"
                );
                nvs.set_blob(NVS_KEY, &blob)?;
                credentials
            }
        };
        let credentials = CERTIFICATE.get_or_init(|| credentials);
        let mut digest = [0; 32];
        checked(unsafe {
            mbedtls_sha256(
                credentials.certificate.as_ptr(),
                credentials.certificate.len(),
                digest.as_mut_ptr(),
                0,
            )
        })?;
        let fingerprint: Vec<String> = digest.iter().map(|byte| format!("{byte:02X}")).collect();
        log::info!("Web certificate SHA-256: {}", fingerprint.join(":"));
        Ok(credentials)
    }

    fn checked(result: i32) -> Result<()> {
        if result != 0 {
            bail!("Mbed TLS error {result}");
        }
        Ok(())
    }

    fn encoded(mut buffer: Vec<u8>, size: i32) -> Result<Vec<u8>> {
        if size <= 0 {
            bail!("Could not encode TLS identity (Mbed TLS error {size})");
        }
        let start = buffer.len() - size as usize;
        buffer.copy_within(start.., 0);
        buffer.truncate(size as usize);
        buffer.shrink_to_fit();
        Ok(buffer)
    }

    struct Key(mbedtls_pk_context);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe { mbedtls_pk_free(&mut self.0) };
        }
    }

    struct Certificate(mbedtls_x509write_cert);
    impl Drop for Certificate {
        fn drop(&mut self) {
            unsafe { mbedtls_x509write_crt_free(&mut self.0) };
        }
    }

    // Called only after the Wi-Fi radio is connected and providing hardware entropy.
    unsafe extern "C" fn random(_: *mut c_void, bytes: *mut u8, length: usize) -> i32 {
        unsafe { esp_fill_random(bytes.cast(), length) };
        0
    }

    fn generate(hostname: &str, ip: [u8; 4]) -> Result<Credentials> {
        let name = CString::new(format!("CN={hostname}.local"))?;
        let alternatives = subject_alt_names(hostname, ip);
        let mut raw_key = MaybeUninit::uninit();
        let mut raw_certificate = MaybeUninit::uninit();
        // Both Mbed TLS contexts are initialized by their respective constructors
        // and freed by the wrappers, including when a subsequent step fails.
        unsafe {
            mbedtls_pk_init(raw_key.as_mut_ptr());
            let mut key = Key(raw_key.assume_init());
            checked(mbedtls_pk_setup(
                &mut key.0,
                mbedtls_pk_info_from_type(mbedtls_pk_type_t_MBEDTLS_PK_ECKEY),
            ))?;
            checked(mbedtls_ecp_gen_key(
                mbedtls_ecp_group_id_MBEDTLS_ECP_DP_SECP256R1,
                key.0.private_pk_ctx.cast(),
                Some(random),
                ptr::null_mut(),
            ))?;
            mbedtls_x509write_crt_init(raw_certificate.as_mut_ptr());
            let mut certificate = Certificate(raw_certificate.assume_init());
            let ctx = &mut certificate.0;
            mbedtls_x509write_crt_set_version(ctx, 2);
            mbedtls_x509write_crt_set_md_alg(ctx, mbedtls_md_type_t_MBEDTLS_MD_SHA256);
            mbedtls_x509write_crt_set_subject_key(ctx, &mut key.0);
            mbedtls_x509write_crt_set_issuer_key(ctx, &mut key.0);
            checked(mbedtls_x509write_crt_set_subject_name(ctx, name.as_ptr()))?;
            checked(mbedtls_x509write_crt_set_issuer_name(ctx, name.as_ptr()))?;
            checked(mbedtls_x509write_crt_set_validity(
                ctx,
                c"20240101000000".as_ptr(),
                c"20491231235959".as_ptr(),
            ))?;
            let mut serial = [0; 16];
            esp_fill_random(serial.as_mut_ptr().cast(), serial.len());
            serial[0] = (serial[0] & 0x7f) | 1;
            checked(mbedtls_x509write_crt_set_serial_raw(
                ctx,
                serial.as_mut_ptr(),
                serial.len(),
            ))?;
            checked(mbedtls_x509write_crt_set_basic_constraints(ctx, 0, -1))?;
            checked(mbedtls_x509write_crt_set_key_usage(ctx, 0x80))?; // digitalSignature
            let san_oid = [0x55_u8, 0x1d, 0x11];
            checked(mbedtls_x509write_crt_set_extension(
                ctx,
                san_oid.as_ptr().cast(),
                san_oid.len(),
                0,
                alternatives.as_ptr(),
                alternatives.len(),
            ))?;
            let mut certificate_der = vec![0; 640];
            let certificate_size = mbedtls_x509write_crt_der(
                ctx,
                certificate_der.as_mut_ptr(),
                certificate_der.len(),
                Some(random),
                ptr::null_mut(),
            );
            let mut key_der = vec![0; 200];
            let key_size =
                mbedtls_pk_write_key_der(&mut key.0, key_der.as_mut_ptr(), key_der.len());
            Ok(Credentials {
                certificate: encoded(certificate_der, certificate_size)?,
                private_key: encoded(key_der, key_size)?,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_redirects_to_addresses_owned_by_the_clock() {
        let ip = std::net::Ipv4Addr::new(192, 168, 1, 8);
        assert_eq!(
            redirect_location("ROOM.local:80", "room.local", ip),
            "https://room.local/"
        );
        assert_eq!(
            redirect_location("other.example", "room.local", ip),
            "https://192.168.1.8/"
        );
    }

    #[test]
    fn encodes_hostname_and_ipv4_as_subject_alt_names() {
        assert_eq!(
            subject_alt_names("room", [192, 168, 1, 8]),
            b"\x30\x12\x82\x0aroom.local\x87\x04\xc0\xa8\x01\x08"
        );
    }
}
