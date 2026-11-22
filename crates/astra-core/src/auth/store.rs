//! The saved sign-in: Microsoft refresh token + last known profile, encrypted with Windows DPAPI
//! (current user scope). Only this Windows user can decrypt it; nothing is stored in plain text.
#![allow(unsafe_code)]

use std::io;
use std::path::{Path, PathBuf};

use super::Profile;

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    refresh_token: String,
    profile: Profile,
}

pub fn file(root: &Path) -> PathBuf {
    root.join("account.dat")
}

pub fn save(root: &Path, refresh_token: &str, profile: &Profile) -> io::Result<()> {
    let saved = Saved {
        refresh_token: refresh_token.to_owned(),
        profile: profile.clone(),
    };
    let plain = toml::to_string(&saved).map_err(io::Error::other)?;
    crate::fs::write_atomic(&file(root), &dpapi::protect(plain.as_bytes())?)
}

/// `None` when nothing is saved, or the file is unreadable (other user, corrupt): sign in again.
pub fn load(root: &Path) -> Option<(String, Profile)> {
    let bytes = std::fs::read(file(root)).ok()?;
    let saved = dpapi::unprotect(&bytes)
        .ok()
        .and_then(|plain| String::from_utf8(plain).ok())
        .and_then(|text| toml::from_str::<Saved>(&text).ok());
    if saved.is_none() {
        tracing::warn!("saved sign-in is unreadable, ignoring it");
    }
    saved.map(|s| (s.refresh_token, s.profile))
}

pub fn delete(root: &Path) -> io::Result<()> {
    match std::fs::remove_file(file(root)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(windows)]
mod dpapi {
    use std::io;

    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    pub fn protect(data: &[u8]) -> io::Result<Vec<u8>> {
        run(data, true)
    }

    pub fn unprotect(data: &[u8]) -> io::Result<Vec<u8>> {
        run(data, false)
    }

    fn run(data: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(data.len()).map_err(io::Error::other)?,
            pbData: data.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: `input` points to `data`, which outlives the call and is only read. On success
        // Windows allocates `output` with LocalAlloc; it is copied and freed exactly once below.
        let ok = unsafe {
            if encrypt {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            }
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: on success `output` describes `cbData` valid bytes owned by us.
        let bytes =
            unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        // SAFETY: allocated by DPAPI with LocalAlloc, not used after this.
        unsafe { LocalFree(output.pbData.cast()) };
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        Profile {
            id: "0123abcd".into(),
            name: "Tester".into(),
            skin_url: None,
            slim: true,
        }
    }

    #[test]
    fn round_trips_and_never_stores_the_token_in_plain_text() {
        let root = crate::tests::temp_dir("auth_store");
        assert!(load(&root).is_none());
        save(&root, "M.C507_secret-refresh-token", &profile()).unwrap();
        let raw = std::fs::read(file(&root)).unwrap();
        let raw = String::from_utf8_lossy(&raw);
        assert!(!raw.contains("secret-refresh-token") && !raw.contains("Tester"));
        assert_eq!(
            load(&root),
            Some(("M.C507_secret-refresh-token".into(), profile()))
        );
        delete(&root).unwrap();
        delete(&root).unwrap(); // already gone is fine
        assert!(load(&root).is_none());
    }

    #[test]
    fn corrupt_file_counts_as_signed_out() {
        let root = crate::tests::temp_dir("auth_store_corrupt");
        std::fs::write(file(&root), b"garbage").unwrap();
        assert!(load(&root).is_none());
    }
}
