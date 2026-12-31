// The song is the master clock. The video worker never opens an audio output.
use super::*;
mod relay;
type FrameResult = Result<ColorImage, String>;
#[derive(Clone, PartialEq)]
pub enum Source {
    File(PathBuf),
    Selected(String, u16),
    Missing(Id),
    Catalog(String, String, String, String, u16),
}
type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;
#[derive(Default)]
pub struct Video {
    started: Option<Instant>,
    failed_at: Option<Instant>,
    path: Option<Source>,
    stop: Stop,
    worker: Option<(mpsc::Sender<f32>, Receiver<FrameResult>)>,
    pub frame: Option<TextureHandle>,
    pub error: Option<String>,
    last: Option<f32>,
}
impl Drop for Video {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed)
    }
}
type Opened = (native::Reader, ColorImage);
type Session = (native::Reader, ColorImage, Option<relay::Relay>);
fn open_at(path: &std::path::Path, at: f32) -> Result<Opened, Box<dyn std::error::Error>> {
    let mut reader = native::Reader::open(path)?;
    let pic = reader.frame(at)?.ok_or("Sin imagen en esta posición")?;
    Ok((reader, pic))
}
fn reader(file: &Source, stop: &Stop, at: f32) -> Result<Session, Box<dyn std::error::Error>> {
    if let Source::Selected(key, quality) = file {
        return open_clip(key, *quality, stop, at);
    }
    let Source::Catalog(key, title, artist, channel, quality) = file else {
        let Source::File(path) = file else {
            return Err("missing".into());
        };
        let (r, pic) = open_at(path, at)?;
        return Ok((r, pic, None));
    };
    let begin = Instant::now();
    let song = catalog::Song {
        id: key.clone(),
        name: title.clone(),
        artist: artist.clone(),
        channel: channel.clone(),
        art: String::new(),
    };
    let (tx, rx) = mpsc::channel();
    let direct = tx.clone();
    let id = key.clone();
    thread::spawn(move || {
        let _ = direct.send(catalog::video_id(&id));
    });
    let search = song.clone();
    let other = tx.clone();
    thread::spawn(move || {
        let _ = other.send(catalog::find_video(&search));
    });
    let cancelled = || stop.load(std::sync::atomic::Ordering::Acquire);
    let mut seen = Vec::new();
    let mut failed = false;
    let mut fast = 2;
    let mut fallback = Some(tx);
    while !cancelled() && begin.elapsed() < Duration::from_secs(55) {
        if fast == 0 || begin.elapsed() >= Duration::from_secs(2) {
            if let Some(sender) = fallback.take() {
                let query = song.clone();
                thread::spawn(move || {
                    let _ = sender.send(catalog::youtube_video(&query));
                });
            }
        }
        let candidate = match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(v) => v,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        fast = usize::saturating_sub(fast, 1);
        let Some(clip) = candidate else { continue };
        if seen.contains(&clip) || cancelled() {
            continue;
        }
        seen.push(clip.clone());
        match open_clip(&clip, *quality, stop, at) {
            Ok(session) => {
                audio_cache::log("video_imagen", begin, "ok");
                return Ok(session);
            }
            Err(e)
                if [
                    stream::LOGIN,
                    stream::RATE,
                    stream::RESTRICTED,
                    stream::MISSING,
                ]
                .contains(&e.to_string().as_str()) =>
            {
                return Err(e)
            }
            Err(_) => {
                failed = true;
                continue;
            }
        }
    }
    Err(if failed {
        "No se pudo abrir el MP4"
    } else {
        "Sin coincidencia de video"
    }
    .into())
}
fn open_clip(
    clip: &str,
    quality: u16,
    stop: &Stop,
    at: f32,
) -> Result<Session, Box<dyn std::error::Error>> {
    let begin = Instant::now();
    let mode = match quality {
        480 => "video480",
        720 => "video720",
        1080 => "video1080",
        _ => "video",
    };
    // A foreground song request may preempt the single worker. Resume the same
    // video only once when that happens, within the original deadline.
    let links = match stream::resolve(clip, mode, stop) {
        Err(stream::OFFLINE)
            if !stop.load(std::sync::atomic::Ordering::Relaxed)
                && begin.elapsed() < Duration::from_secs(9) =>
        {
            stream::resolve(clip, mode, stop)?
        }
        r => r?,
    };
    let url = links.into_iter().next().ok_or("source")?;
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("cancel".into());
    }
    let relay = relay::Relay::start(url, stop.clone())?;
    let path = std::path::Path::new(&relay.url);
    let (r, pic) = open_at(path, at)?;
    Ok((r, pic, Some(relay)))
}
impl Video {
    pub fn has_unbound_frame(&self) -> bool {
        self.frame.is_some() && self.path.is_none()
    }
    pub fn badge(&self, ctx: &Context) -> Option<&'static str> {
        if self.frame.is_some() {
            return None;
        }
        if let Some(failed) = self.failed_at {
            let left = Duration::from_millis(2700).saturating_sub(failed.elapsed());
            if left.is_zero() {
                return None;
            }
            ctx.request_repaint_after(left);
            return Some("Video no disponible");
        }
        self.path.as_ref().map(|_| "Cargando video…")
    }
    fn fail(&mut self) {
        self.worker = None;
        self.frame = None;
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        self.error = Some("Video no disponible".into());
        self.failed_at = Some(Instant::now());
    }
    pub fn update(&mut self, ctx: &Context, path: Option<&Source>, position: f32) {
        if self.path.as_ref() != path {
            *self = Self::default();
            if let Some(source) = path {
                if matches!(source, Source::Missing(_)) {
                    self.path = Some(source.clone());
                    self.fail();
                    return;
                }
                let file = source.clone();
                let stop = self.stop.clone();
                self.path = Some(file.clone());
                self.started = Some(Instant::now());
                let (ask, requests) = mpsc::channel::<f32>();
                let (results, receive) = mpsc::sync_channel(1);
                let wake = ctx.clone();
                thread::spawn(move || {
                    let run = || -> Result<(), Box<dyn std::error::Error>> {
                        let (mut reader, first, _relay) = reader(&file, &stop, position)?;
                        if results.send(Ok(first)).is_err() {
                            return Ok(());
                        }
                        wake.request_repaint();
                        if stop.load(std::sync::atomic::Ordering::Relaxed) {
                            return Ok(());
                        }
                        while let Ok(mut at) = requests.recv() {
                            for latest in requests.try_iter() {
                                at = latest
                            }
                            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                                return Ok(());
                            }
                            if let Some(image) = reader.frame(at)? {
                                if results.send(Ok(image)).is_err() {
                                    return Ok(());
                                }
                                wake.request_repaint();
                            }
                        }
                        Ok(())
                    };
                    let started = Instant::now();
                    if let Err(e) = run() {
                        let message = match e.to_string().as_str() {
                            stream::MISSING => "Falta el motor de video",
                            stream::LOGIN | stream::RESTRICTED => {
                                "El proveedor restringió el video"
                            }
                            stream::RATE => "El proveedor pide esperar",
                            stream::OFFLINE => "Se interrumpió la conexión",
                            "Sin coincidencia de video" => "Sin coincidencia de video",
                            "No se pudo abrir el MP4" => "No se pudo abrir el MP4",
                            _ => "No se pudo leer el video",
                        };
                        audio_cache::log("video", started, "sin imagen");
                        let _ = results.send(Err(message.into()));
                        wake.request_repaint();
                    }
                });
                self.worker = Some((ask, receive));
            }
        }
        if self.frame.is_none()
            && self.error.is_none()
            && self
                .started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(60))
        {
            self.fail();
        }
        if self.frame.is_none() && self.error.is_none() && self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        let Some((ask, receive)) = &self.worker else {
            return;
        };
        if self.frame.is_some() && self.last.is_none_or(|v| (position - v).abs() >= 0.031) {
            self.last = Some(position);
            let _ = ask.send(position);
        }
        for result in receive.try_iter() {
            match result {
                Err(reason) => {
                    self.fail();
                    self.error = Some(reason);
                    return;
                }
                Ok(img) => {
                    if let Some(t) = &mut self.frame {
                        t.set(img, TextureOptions::LINEAR)
                    } else {
                        self.frame = Some(ctx.load_texture("Video", img, TextureOptions::LINEAR));
                        ctx.request_repaint();
                    }
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod native {
    use super::*;
    pub struct Reader;
    impl Reader {
        pub fn open(_: &std::path::Path) -> Result<Self, String> {
            Err("Media Foundation requiere Windows".into())
        }
        pub fn frame(&mut self, _: f32) -> Result<Option<ColorImage>, String> {
            Ok(None)
        }
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use libloading::os::windows::{Library as Dll, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows::{
        core::{Interface, GUID, HRESULT, HSTRING, PCWSTR, PROPVARIANT},
        Win32::{
            Media::MediaFoundation::*,
            System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
        },
    };
    type Res<T> = Result<T, Box<dyn std::error::Error>>;
    const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    struct Platform {
        plat: Dll,
        rw: Dll,
        stop: unsafe extern "system" fn() -> HRESULT,
    }
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    impl Drop for Platform {
        fn drop(&mut self) {
            unsafe {
                let _ = (self.stop)();
            }
        }
    }
    pub struct Reader {
        reader: IMFSourceReader,
        last: Option<f32>,
        ended: bool,
        _platform: Platform,
        _com: Com,
    }
    impl Reader {
        pub fn open(path: &std::path::Path) -> Res<Self> {
            let remote = path
                .to_str()
                .is_some_and(|s| s.starts_with("http://127.0.0.1:"));
            if !remote && !path.is_file() {
                return Err("Video inexistente".into());
            }
            // Load from System32 on demand. Windows N without the media pack can still run Nextbox.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                let com = Com;
                let plat = Dll::load_with_flags("mfplat.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
                let rw = Dll::load_with_flags("mfreadwrite.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
                let stop = *plat.get(b"MFShutdown\0")?;
                plat.get::<unsafe extern "system" fn(u32, u32) -> HRESULT>(b"MFStartup\0")?(
                    MF_VERSION,
                    MFSTARTUP_FULL,
                )
                .ok()?;
                let platform = Platform { plat, rw, stop };
                let mut attr = None;
                platform
                    .plat
                    .get::<unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT>(
                        b"MFCreateAttributes\0",
                    )?(&mut attr, 1)
                .ok()?;
                let attr = attr.ok_or("Atributos")?;
                attr.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let mut reader = None;
                let absolute = if remote {
                    path.to_owned()
                } else {
                    std::path::absolute(path)?
                };
                let mut local = absolute.as_os_str();
                if let Some(s) = absolute.to_str().and_then(|v| v.strip_prefix(r"\\?\")) {
                    if s.as_bytes().get(1) == Some(&b':') {
                        local = std::ffi::OsStr::new(s);
                    }
                }
                let name = HSTRING::from(local);
                platform.rw.get::<unsafe extern "system" fn(
                    PCWSTR,
                    *mut std::ffi::c_void,
                    *mut Option<IMFSourceReader>,
                ) -> HRESULT>(b"MFCreateSourceReaderFromURL\0")?(
                    PCWSTR(name.as_ptr()),
                    attr.as_raw(),
                    &mut reader,
                )
                .ok()?;
                let reader = reader.ok_or("Origen de video")?;
                reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
                reader.SetStreamSelection(V, true)?;
                let mut mt = None;
                platform
                    .plat
                    .get::<unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT>(
                        b"MFCreateMediaType\0",
                    )?(&mut mt)
                .ok()?;
                let mt = mt.ok_or("Tipo de video")?;
                mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                reader.SetCurrentMediaType(V, None, &mt)?;
                Ok(Self {
                    reader,
                    last: None,
                    ended: false,
                    _platform: platform,
                    _com: com,
                })
            }
        }
        pub fn frame(&mut self, target: f32) -> Res<Option<ColorImage>> {
            unsafe {
                let delta = target - self.last.unwrap_or(0.);
                if delta < -0.14 || (delta > 1.25 && !self.ended) {
                    let seek = self.reader.SetCurrentPosition(
                        &GUID::zeroed(),
                        &PROPVARIANT::from((target * 10_000_000.) as i64),
                    );
                    if seek.is_ok() {
                        self.last = None;
                        self.ended = false;
                    } else if delta < 0. || delta > 8. {
                        seek?
                    }
                    // A short initial offset can also be decoded sequentially.
                }
                if self.ended || self.last.is_some_and(|t| t >= target) {
                    return Ok(None);
                }
                for _ in 0..600 {
                    let (mut flags, mut stamp, mut sample) = (0, 0, None);
                    self.reader.ReadSample(
                        V,
                        0,
                        None,
                        Some(&mut flags),
                        Some(&mut stamp),
                        Some(&mut sample),
                    )?;
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        self.ended = true;
                        return Ok(None);
                    }
                    let Some(sample) = sample else { continue };
                    let at = stamp as f32 * 1e-7;
                    self.last = Some(at);
                    if at + 0.025 < target {
                        continue;
                    }
                    let format = self.reader.GetCurrentMediaType(V)?;
                    let dims = format.GetUINT64(&MF_MT_FRAME_SIZE)?;
                    let (w, h) = ((dims >> 32) as usize, dims as u32 as usize);
                    if w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > 8_400_000 {
                        return Err("Tamaño de video".into());
                    }
                    let stride = format
                        .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                        .unwrap_or((4 * w) as u32) as i32;
                    let pitch = stride.unsigned_abs() as usize;
                    let buffer = sample.ConvertToContiguousBuffer()?;
                    let (mut data, mut length) = (std::ptr::null_mut(), 0);
                    buffer.Lock(&mut data, None, Some(&mut length))?;
                    // No raw pointer escapes this lock. Validate pitch and total length before indexing.
                    let valid = !data.is_null() && pitch >= 4 * w && pitch * h <= length as usize;
                    let frame = if valid {
                        let bytes = std::slice::from_raw_parts(data, length as usize);
                        let down = 1.0_f32.min(1920. / w as f32).min(1080. / h as f32);
                        let (ow, oh) = (
                            ((w as f32 * down) as usize).max(1),
                            ((h as f32 * down) as usize).max(1),
                        );
                        let mut pixels = Vec::with_capacity(ow * oh);
                        for y in 0..oh {
                            let row = y * h / oh;
                            let base = if stride < 0 { h - row - 1 } else { row } * pitch;
                            for x in 0..ow {
                                let p = base + 4 * if ow == w { x } else { x * w / ow };
                                pixels.push(Color32::from_rgb(
                                    bytes[p + 2],
                                    bytes[p + 1],
                                    bytes[p],
                                ));
                            }
                        }
                        Some(ColorImage {
                            size: [ow, oh],
                            pixels,
                        })
                    } else {
                        None
                    };
                    buffer.Unlock()?;
                    return frame.map(Some).ok_or_else(|| "Formato de imagen".into());
                }
                Err("No se encontró un fotograma".into())
            }
        }
    }
}
#[cfg(all(test, windows))]
#[test]
fn decode_windows_mp4() {
    let path = std::path::Path::new("fixtures/silence.mp4");
    let mut reader = native::Reader::open(path).unwrap();
    let pic = reader.frame(0.).unwrap().unwrap();
    assert_eq!(pic.size, [96, 64]);
    assert!(pic.pixels[0].r() > 175);
    assert!(reader.frame(0.6).unwrap().is_some());
    assert!(reader.frame(0.1).unwrap().is_some());
    drop(reader);
    assert_eq!(open_at(path, 0.58).unwrap().1.size, [96, 64]);
}

#[test]
fn stalled_video_releases_pending_requests() {
    let ctx = Context::default();
    let path = Source::File(PathBuf::from("silence.mp4"));
    let mut v = Video::default();
    v.path = Some(path.clone());
    v.started = Some(Instant::now() - Duration::from_secs(61));
    v.update(&ctx, Some(&path), 0.);
    assert_eq!(v.badge(&ctx), Some("Video no disponible"));
    v.failed_at = Some(Instant::now() - Duration::from_secs(3));
    assert_eq!(v.badge(&ctx), None);
    assert!(v.error.is_some() && v.stop.load(std::sync::atomic::Ordering::Relaxed));
}

pub fn selected_id(input: &str) -> Option<String> {
    let input = input.trim();
    if catalog::valid_id(input) {
        return Some(input.into());
    }
    let url = url::Url::parse(input).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let key = match url.domain()? {
        "youtu.be" => url.path().strip_prefix('/')?.to_owned(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
            if url.path() == "/watch" =>
        {
            url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned()
        }
        _ => return None,
    };
    catalog::valid_id(&key).then_some(key)
}
#[test]
fn user_selected_clip_is_only_an_id() {
    for s in [
        "abcdefghijk",
        "https://youtu.be/abcdefghijk?si=xx",
        "https://www.youtube.com/watch?v=abcdefghijk&t=120",
    ] {
        assert_eq!(selected_id(s).as_deref(), Some("abcdefghijk"));
    }
    for s in [
        "https://127.0.0.1/watch?v=abcdefghijk",
        "http://youtu.be/abcdefghijk",
        "https://youtube.com.evil.org/watch?v=abcdefghijk",
        "file:///test.mp4",
    ] {
        assert!(selected_id(s).is_none())
    }
}
