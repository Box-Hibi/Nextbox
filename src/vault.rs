//! Per-user secrets. No plaintext fallback on Windows.
use std::{fs, io, path::Path};
#[cfg(windows)]
fn protect(input: &[u8], write: bool) -> io::Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let b = CRYPT_INTEGER_BLOB {
        cbData: input.len() as _,
        pbData: input.as_ptr() as _,
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    unsafe {
        let ok = if write {
            CryptProtectData(
                &b,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &b,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let bytes = fs::read(path)?;
    #[cfg(windows)]
    return protect(&bytes, false);
    #[cfg(not(windows))]
    Ok(bytes)
}
pub fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    use io::Write;
    #[cfg(windows)]
    let data = &protect(data, true)?;
    let mut opt = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.mode(0o600);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("pending");
    let mut f = opt.create(true).truncate(true).write(true).open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)
}
#[test]
fn vault_roundtrip() {
    let path = std::env::temp_dir().join(format!("nextbox-{}.dat", fastrand::u64(..)));
    save(&path, b"dummy").unwrap();
    #[cfg(windows)]
    assert_ne!(std::fs::read(&path).unwrap(), b"dummy");
    assert_eq!(read(&path).unwrap(), b"dummy");
    std::fs::remove_file(path).unwrap();
}
