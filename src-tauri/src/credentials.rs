//! API key storage — Windows Credential Manager, never plain text, never the
//! repo. Target: `Lopio/xKiroApiKey` (generic credential, current user).

const TARGET: &str = "Lopio/xKiroApiKey";

#[cfg(windows)]
pub fn store(key: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Security::Credentials::{
        CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    let target: Vec<u16> = TARGET.encode_utf16().chain(std::iter::once(0)).collect();
    let user: Vec<u16> = "lopio".encode_utf16().chain(std::iter::once(0)).collect();
    // The blob is raw bytes; store the key as UTF-16LE.
    let blob: Vec<u16> = key.encode_utf16().collect();
    let blob_bytes: Vec<u8> = blob.iter().flat_map(|w| w.to_le_bytes()).collect();

    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: windows::core::PWSTR(target.as_ptr() as *mut u16),
        CredentialBlobSize: blob_bytes.len() as u32,
        CredentialBlob: blob_bytes.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: windows::core::PWSTR(user.as_ptr() as *mut u16),
        ..Default::default()
    };
    unsafe {
        CredWriteW(&cred, 0).map_err(|e| format!("Credential Manager write failed: {e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn load() -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};

    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    let target_buf: Vec<u16> = TARGET.encode_utf16().chain(std::iter::once(0)).collect();
    let target = PCWSTR(target_buf.as_ptr());
    unsafe {
        if CredReadW(target, CRED_TYPE_GENERIC, 0, &mut ptr).is_err() || ptr.is_null() {
            return None;
        }
        let cred = &*ptr;
        let size = cred.CredentialBlobSize as usize;
        let bytes = std::slice::from_raw_parts(cred.CredentialBlob, size);
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        CredFree(ptr.cast());
        String::from_utf16(&units).ok()
    }
}

#[cfg(windows)]
pub fn delete() {
    use windows::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
    let target_buf: Vec<u16> = TARGET.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = CredDeleteW(
            windows::core::PCWSTR(target_buf.as_ptr()),
            CRED_TYPE_GENERIC,
            0,
        );
    }
}

#[cfg(not(windows))]
pub fn store(_key: &str) -> Result<(), String> {
    Err("Credentials are only supported on Windows".into())
}

#[cfg(not(windows))]
pub fn load() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn delete() {}
