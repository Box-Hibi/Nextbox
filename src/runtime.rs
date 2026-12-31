// Installed copies keep their engine next to Nextbox.exe. The portable build
// carries it inside the binary and expands it into a per-user cache on demand.
use std::path::PathBuf;

#[cfg(not(feature="portable"))]
pub fn engine_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("motor"))
}

#[cfg(feature="portable")]
pub fn engine_dir() -> Option<PathBuf> {
    use std::sync::{Mutex,OnceLock};
    static CACHE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
    let mut cached = CACHE.get_or_init(Default::default).lock().ok()?;
    if cached.is_none() {
        let root = crate::library::location()?.parent()?.join("Portable");
        *cached = embedded::prepare(&root).ok();
    }
    cached.clone()
}

#[cfg(feature="portable")]
mod embedded {
    use super::*;
    use flate2::read::GzDecoder;
    use ring::digest::{Context,SHA256};
    use std::{fs,io::{self,Read,Write},path::{Component,Path}};

    const INDEX: &[u8] = include_bytes!("../dist-embedded/files.json");
    const ENGINE: &[u8] = include_bytes!("../dist-embedded/motor.gz");
    type Entry = (String,u64,String);
    fn hex(d: ring::digest::Digest) -> String {
        d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }
    fn valid(root: &Path, files: &[Entry]) -> bool {
        let mut buf = [0u8;65536];
        files.iter().all(|(name,size,hash)| {
            let path = root.join(name);
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len()==*size) {return false;}
            let Ok(mut f) = fs::File::open(path) else {return false};
            let mut digest = Context::new(&SHA256);
            loop {
                match f.read(&mut buf) {
                    Ok(0)=>break,
                    Ok(n)=>digest.update(&buf[..n]),
                    Err(_)=>return false,
                }
            }
            hex(digest.finish())==*hash
        })
    }
    fn expand(dir: &Path, files: &[Entry]) -> io::Result<()> {
        let mut gz = GzDecoder::new(ENGINE);
        for (name, size, _) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap())?;
            let mut out = fs::File::create_new(path)?;
            if io::copy(&mut gz.by_ref().take(*size), &mut out)? != *size {
                return Err(io::ErrorKind::UnexpectedEof.into())
            }
            out.flush()?;
        }
        if gz.read(&mut [0])? != 0 || !valid(dir,files) {return Err(io::ErrorKind::InvalidData.into())}
        Ok(())
    }
    pub(super) fn prepare(root: &Path) -> io::Result<PathBuf> {
        let files: Vec<Entry> = serde_json::from_slice(INDEX)?;
        if files.is_empty() || files.iter().any(|(path,_,_)| path.is_empty() || path.contains(':') ||
            !Path::new(path).components().all(|x| matches!(x,Component::Normal(_)))) {
            return Err(io::ErrorKind::InvalidData.into())
        }
        let hash = hex(ring::digest::digest(&SHA256,INDEX));
        let dir = root.join(format!("motor-{}", &hash[..20]));
        if valid(&dir,&files) {return Ok(dir)}
        fs::create_dir_all(root)?;
        let tmp = root.join(format!("stage-{:016x}",fastrand::u64(..)));
        fs::create_dir(&tmp)?;
        let result = (|| -> io::Result<()> {
            expand(&tmp,&files)?;
            if dir.exists() {
                if valid(&dir,&files) {return Ok(())}
                let broken = root.join(format!("invalid-{:016x}",fastrand::u64(..)));
                fs::rename(&dir,&broken)?;
                if let Err(e) = fs::rename(&tmp,&dir) {
                    let _ = fs::rename(&broken,&dir);
                    return Err(e)
                }
                let _ = fs::remove_dir_all(broken);
            } else if let Err(e) = fs::rename(&tmp,&dir) {
                if !valid(&dir,&files) {return Err(e)}
            }
            Ok(())
        })();
        if tmp.exists() {let _ = fs::remove_dir_all(&tmp);}
        result?;
        Ok(dir)
    }
    #[test]
    fn portable_roundtrip_and_repair() {
        let root = std::env::temp_dir().join(format!("nextbox-portable-{}",fastrand::u64(..)));
        let dir = prepare(&root).unwrap();
        let script = dir.join("extractor_worker.py");
        let bytes = fs::read(&script).unwrap();
        let mut bad = bytes.clone();
        bad[0] ^= 1;
        fs::write(&script,bad).unwrap();
        assert_eq!(prepare(&root).unwrap(),dir);
        assert_eq!(fs::read(script).unwrap(),bytes);
        assert_eq!(prepare(&root).unwrap(),dir);
        fs::remove_dir_all(root).unwrap();
    }
}
