// The song is the master clock. The video worker never opens an audio output.
use super::*;
type FrameResult = Result<ColorImage, String>;
#[derive(Clone, PartialEq)]
pub enum Source {
    File(PathBuf),
    Catalog(String, String, String, String, Option<String>, u16),
}
type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;
#[derive(Default)]
pub struct Video {
    started: Option<Instant>,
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
fn open_at(path: &std::path::Path, at: f32) -> Result<Opened, Box<dyn std::error::Error>> {
    let mut reader = native::Reader::open(path)?;
    let pic = reader.frame(at)?.ok_or("Sin imagen en esta posición")?;
    Ok((reader, pic))
}
fn reader(file: &Source, stop: &Stop, at: f32) -> Result<Opened, Box<dyn std::error::Error>> {
    match file {
        Source::File(path) => open_at(path, at),
        Source::Catalog(key, title, artist, channel, chosen, quality) => {
            // Race the two metadata lookups. Only resolve one candidate at a time.
            let (tx, rx) = mpsc::channel();
            if let Some(id) = chosen {
                let _ = tx.send(Some(id.clone()));
            } else {
                let song = catalog::Song {
                    id: key.clone(),
                    name: title.clone(),
                    artist: artist.clone(),
                    channel: channel.clone(),
                    art: String::new(),
                };
                let primary = tx.clone();
                let id = key.clone();
                thread::spawn(move || {
                    let _ = primary.send(catalog::video_id(&id));
                });
                let secondary = tx.clone();
                let cancelled = stop.clone();
                thread::spawn(move || {
                    if !cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                        let _ = secondary.send(catalog::find_video(&song));
                    }
                });
            }
            drop(tx);
            let mut attempted = Vec::new();
            let begin = Instant::now();
            let mut reason = "No hay coincidencia · Elige un videoclip";
            while let Ok(candidate) = rx.recv_timeout(Duration::from_secs(9)) {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let Some(clip) = candidate else { continue };
                if attempted.contains(&clip) {
                    continue;
                }
                attempted.push(clip.clone());
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                reason = "La fuente no ofreció video compatible";
                let Ok(urls) = stream::resolve(
                    &clip,
                    match quality {
                        480 => "video480",
                        720 => "video720",
                        1080 => "video1080",
                        _ => "video",
                    },
                    stop,
                ) else {
                    continue;
                };
                for url in urls {
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let path = std::path::Path::new(&url);
                    reason = "Windows no pudo abrir este video";
                    if let Ok(r) = open_at(path, at) {
                        crate::audio_cache::log("video_imagen", begin, "ok");
                        return Ok(r);
                    }
                    crate::audio_cache::log("video_imagen", begin, "fallo");
                }
            }
            Err(reason.into())
        }
    }
}
impl Video {
    pub fn update(&mut self, ctx: &Context, path: Option<&Source>, position: f32) {
        if self.path.as_ref() != path {
            *self = Self::default();
            if let Some(source) = path {
                let file = source.clone();
                let stop = self.stop.clone();
                self.path = Some(file.clone());
                self.started = Some(Instant::now());
                let (ask, requests) = mpsc::channel::<f32>();
                let (results, receive) = mpsc::sync_channel(1);
                let wake = ctx.clone();
                thread::spawn(move || {
                    let run = || -> Result<(), Box<dyn std::error::Error>> {
                        let (mut reader, first) = reader(&file, &stop, position)?;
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
                    if let Err(e) = run() {
                        let _ = results.send(Err(match file {
                            Source::Catalog(..) => match e.to_string().as_str() {
                                "No hay coincidencia · Elige un videoclip" => {
                                    "Sin coincidencia automática"
                                }
                                "La fuente no ofreció video compatible" => {
                                    "La fuente no ofreció video compatible"
                                }
                                _ => "Windows no pudo leer el videoclip",
                            },
                            _ => "No se pudo leer el video. Prueba un MP4 con H.264.",
                        }
                        .into()));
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
                .is_some_and(|t| t.elapsed() > Duration::from_secs(20))
        {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            self.worker = None;
            self.error = Some("Tiempo agotado · Reintenta desde ⋯".into());
        }
        if self.frame.is_none() && self.error.is_none() && self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let Some((ask, receive)) = &self.worker else {
            return;
        };
        if self.last.is_none_or(|v| (position - v).abs() >= 0.031) {
            self.last = Some(position);
            let _ = ask.send(position);
        }
        for result in receive.try_iter() {
            match result {
                Err(msg) => self.error = Some(msg),
                Ok(img) => {
                    if let Some(t) = &mut self.frame {
                        t.set(img, TextureOptions::LINEAR)
                    } else {
                        self.frame = Some(ctx.load_texture("Video", img, TextureOptions::LINEAR))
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
            let remote = path.to_str().is_some_and(crate::stream::permitted);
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
                    self.reader.SetCurrentPosition(
                        &GUID::zeroed(),
                        &PROPVARIANT::from((target * 10_000_000.) as i64),
                    )?;
                    self.last = None;
                    self.ended = false;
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

pub fn youtube_link(text: &str) -> Option<String> {
    let u = url::Url::parse(text.trim()).ok()?;
    if u.scheme() != "https"
        || u.port().is_some()
        || u.password().is_some()
        || !u.username().is_empty()
    {
        return None;
    }
    let id = match u.host_str()? {
        "youtu.be" => u.path().strip_prefix('/')?.to_owned(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com"
            if u.path().starts_with("/shorts/") || u.path().starts_with("/embed/") =>
        {
            u.path().split('/').nth(2)?.to_owned()
        }
        "youtube.com" | "www.youtube.com" | "music.youtube.com" | "m.youtube.com"
            if u.path() == "/watch" =>
        {
            u.query_pairs().find(|x| x.0 == "v")?.1.into_owned()
        }
        _ => return None,
    };
    catalog::valid_id(&id).then_some(id)
}
#[test]
fn clip_links() {
    assert_eq!(
        youtube_link("https://youtu.be/abcdefghijk?t=1").as_deref(),
        Some("abcdefghijk")
    );
    assert_eq!(
        youtube_link("https://www.youtube.com/shorts/abcdefghijk?si=abc").as_deref(),
        Some("abcdefghijk")
    );
    assert!(youtube_link("https://10.0.0.1/watch?v=abcdefghijk").is_none());
    assert!(youtube_link("https://youtube.com.evil.me/watch?v=abcdefghijk").is_none())
}

#[test]
fn stalled_video_releases_pending_requests() {
    let ctx = Context::default();
    let path = Source::File(PathBuf::from("silence.mp4"));
    let mut v = Video::default();
    v.path = Some(path.clone());
    v.started = Some(Instant::now() - Duration::from_secs(21));
    v.update(&ctx, Some(&path), 0.);
    assert!(v.error.is_some() && v.stop.load(std::sync::atomic::Ordering::Relaxed));
}
