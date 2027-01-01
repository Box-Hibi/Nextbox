// The song is the master clock. The video worker never opens an audio output.
use super::*;
mod relay;
type FrameResult = Result<ColorImage, String>;
#[derive(Clone, PartialEq)]
pub enum Source {
    File(PathBuf),
    LocalFirst(PathBuf, Box<Source>),
    Missing(Id),
    Catalog(String, String, String, String, u16, u32),
}
impl Source {
    // The audio engine can report duration after video lookup has started.
    // Updating that hint must not cancel a running search or decoder.
    fn same_playback(&self, other:&Self)->bool {
        match (self,other) {
            (Self::Catalog(id,t,a,c,q,_),Self::Catalog(id2,t2,a2,c2,q2,_)) =>
                id==id2 && t==t2 && a==a2 && c==c2 && q==q2,
            (Self::LocalFirst(p,s),Self::LocalFirst(p2,s2)) => p==p2 && s.same_playback(s2),
            _=>self==other,
        }
    }
}

#[test]
fn duration_hint_keeps_video_but_quality_and_track_changes_restart_it() {
    let source=|id:&str,quality,seconds|Source::Catalog(id.into(),"Azul".into(),"Cielo".into(),String::new(),quality,seconds);
    let first=source("abcdefghijk",720,0);
    assert!(first.same_playback(&source("abcdefghijk",720,210)));
    assert!(!first.same_playback(&source("abcdefghijk",480,210)));
    assert!(!first.same_playback(&source("12345678901",720,210)));
}

type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;
#[derive(Default)]
struct Clips{
    items:Vec<catalog::Clip>,
    selected:Option<String>,
}
impl Clips{
    fn merge(&mut self,batch:&[catalog::Clip]){
        self.items.extend_from_slice(batch);
        self.items.sort_by_key(|c|c.0);
        let mut ids=std::collections::HashSet::new();
        self.items.retain(|c|ids.insert(c.1.clone()));
        self.items.truncate(12);
    }
}
type Choices=std::sync::Arc<std::sync::Mutex<Clips>>;
#[derive(Default)]
pub struct Video {
    choices:Choices,
    retry:Option<Option<String>>,
    menu_open:bool,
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
fn reader(file: &Source, stop: &Stop, at: f32,choices:Choices,manual:Option<String>) -> Result<Session, Box<dyn std::error::Error>> {
    if let Source::LocalFirst(path, fallback) = file {
        if manual.is_none() { if let Ok((r, pic)) = open_at(path, at) {
            return Ok((r, pic, None));
        }}
        if stop.load(std::sync::atomic::Ordering::Acquire) {
            return Err("cancel".into());
        }
        return reader(fallback, stop, at,choices,manual);
    }
    let Source::Catalog(key, title, artist, channel, quality, duration) = file else {
        let Source::File(path) = file else {
            return Err("missing".into());
        };
        let (r, pic) = open_at(path, at)?;
        return Ok((r, pic, None));
    };
    let begin = Instant::now();
    if let Some(id)=manual{
        choices.lock().unwrap().selected=Some(id.clone());
        return open_clip(&id,*quality,stop,at)
    }
    let song = catalog::Song {
        id: key.clone(),
        name: title.clone(),
        artist: artist.clone(),
        channel: channel.clone(),
        art: String::new(),
    };
    // Fetch metadata concurrently. Only the selected candidate opens a decoder.
    let (tx, rx) = mpsc::channel::<Vec<catalog::Clip>>();
    let seconds = *duration;
    let publish={
        let list=choices.clone();
        move |batch:Vec<catalog::Clip>|{
            if batch.is_empty(){return}
            list.lock().unwrap().merge(&batch);
            let _=tx.send(batch);
        }
    };
    if catalog::valid_id(key){
        let direct=publish.clone();
        let id=key.clone();
        let name=title.clone();
        let by=artist.clone();
        thread::spawn(move||{
            if let Some(clip)=catalog::video_id(&id){direct(vec![(0,clip,name,by)]);}
        });
    }
    let search=song.clone();
    let other=publish.clone();
    let signal=stop.clone();
    thread::spawn(move||other(catalog::find_videos(&search,seconds,&signal)));
    thread::spawn(move||publish(catalog::youtube_videos(&song,seconds).unwrap_or_default()));
    let cancelled = || stop.load(std::sync::atomic::Ordering::Acquire);
    let mut seen = Vec::new();
    let mut pending = Vec::new();
    let mut complete = false;
    let mut failure = "Sin coincidencia de video";
    while !cancelled() && seen.len()<5 && begin.elapsed()<Duration::from_secs(26) {
        for batch in rx.try_iter(){pending.extend(batch)}
        pending.sort_by_key(|v| v.0);
        // Briefly prefer the paired clip over an upload from a different channel.
        if !complete && (pending.is_empty() || (pending[0].0>1 && begin.elapsed()<Duration::from_millis(420))) {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(batch)=>pending.extend(batch),
                Err(mpsc::RecvTimeoutError::Timeout)=>{},
                Err(_)=>complete=true,
            }
            continue;
        }
        if pending.is_empty() {break}
        let (_,clip,_,_)=pending.remove(0);
        if seen.contains(&clip) || cancelled(){continue}
        seen.push(clip.clone());
        choices.lock().unwrap().selected=Some(clip.clone());
        match open_clip(&clip, *quality, stop, at) {
            Ok(session) => {
                audio_cache::log("video_imagen", begin, "ok");
                return Ok(session);
            }
            Err(e)
                if [
                    stream::LOGIN,
                    stream::RATE,
                    stream::MISSING,
                ]
                .contains(&e.to_string().as_str()) =>
            {
                return Err(e)
            }
            Err(e) => {
                failure = match e.to_string().as_str() {
                    stream::OFFLINE => stream::OFFLINE,
                    stream::DENIED | stream::RESTRICTED => stream::DENIED,
                    stream::UNAVAILABLE | stream::FORMAT => "Sin MP4 compatible",
                    _ => "No se pudo abrir el MP4",
                };
            }
        }
    }
    Err(failure.into())
}
static CLIPS: std::sync::LazyLock<std::sync::Mutex<stream::Hints>> =
    std::sync::LazyLock::new(Default::default);

#[test]
fn video_links_are_scoped_to_resolution() {
    let mut cache = stream::Hints::default();
    cache.remember("abcdefghijk:video480", &"fixture".into());
    assert!(cache.lookup("abcdefghijk:video720").is_none());
    assert!(cache.lookup("abcdefghijk:video480").is_some());
    cache.forget("abcdefghijk:video480");
    assert!(cache.lookup("abcdefghijk:video480").is_none());
}

fn open_clip(
    clip: &str,
    quality: u16,
    stop: &Stop,
    at: f32,
) -> Result<Session, Box<dyn std::error::Error>> {
    let first = open_quality(clip, quality, stop, at);
    if quality == 480 || stop.load(std::sync::atomic::Ordering::Relaxed) {return first;}
    match first {
        Err(e) if matches!(e.to_string().as_str(), "No se pudo abrir el MP4" | stream::FORMAT)
            => open_quality(clip,480,stop,at),
        result => result,
    }
}
fn open_quality(clip:&str,quality:u16,stop:&Stop,at:f32)
    -> Result<Session, Box<dyn std::error::Error>> {
    let mode = match quality {
        480 => "video480",
        720 => "video720",
        1080 => "video1080",
        _ => "video",
    };
    let key = format!("{clip}:{mode}");
    // Release the cache lock before any IPC, HTTP or Media Foundation work.
    let cached = CLIPS.lock().ok().and_then(|h| h.lookup(&key)?.pop());
    if let Some(url) = cached {
        let started = Instant::now();
        if let Ok(session) = open_link(url, stop, at) {
            audio_cache::log("video_cache", started, "ok");
            return Ok(session);
        }
        if let Ok(mut h) = CLIPS.lock() { h.forget(&key); }
    } else {
        match crate::extractor_service::video_candidate(clip, mode, stop) {
            Ok(url) => {
                if let Ok(session) = open_link(url.clone(), stop, at) {
                    if let Ok(mut h) = CLIPS.lock() { h.remember(&key, &url); }
                    return Ok(session);
                }
            }
            Err(e @ (stream::LOGIN | stream::RATE | stream::RESTRICTED)) => return Err(e.into()),
            Err(_) => {}
        }
    }
    if stop.load(std::sync::atomic::Ordering::Acquire) { return Err("cancel".into()); }
    let links = stream::resolve(clip, mode, stop)?;
    let url = links.into_iter().next().ok_or("source")?;
    let session = open_link(url.clone(), stop, at).map_err(|_| "No se pudo abrir el MP4")?;
    if let Ok(mut h) = CLIPS.lock() { h.remember(&key, &url); }
    Ok(session)
}

fn open_link(url: stream::MediaLink, stop: &Stop, at: f32)
    -> Result<Session, Box<dyn std::error::Error>> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("cancel".into());
    }
    let relay = relay::Relay::start(url, stop.clone())?;
    let path = std::path::Path::new(&relay.url);
    let (r, pic) = open_at(path, at)?;
    Ok((r, pic, Some(relay)))
}
impl Video {
    pub fn picker(&mut self,ctx:&Context,crystal:bool){
        let Some(path)=&self.path else{return};
        if !matches!(path,Source::Catalog(..)|Source::LocalFirst(..)){return}
        // Match Gallery::tools at every scale, leaving 14 px after the tabs.
        let screen=ctx.screen_rect();
        let scale=(screen.width()/1600.).min(screen.height()/900.);
        let x=if crystal{-134.*scale}else{80.*scale.clamp(0.78,1.12)+68.};
        let top=if crystal{17.}else{(41.*scale).max(26.)-16.5};
        Area::new("clip-switch".into()).anchor(Align2::CENTER_TOP,vec2(x,top)).default_size(vec2(108.,33.)).order(Order::Foreground).show(ctx,|ui|{
            let btn=Button::new(RichText::new(" •••   Videos ").size(14.).color(Color32::WHITE))
                .fill(Color32::from_black_alpha(167)).corner_radius(17).min_size(vec2(108.,33.));
            if ui.add(btn).on_hover_text("Elegir otra versión de video").clicked(){self.menu_open=true;}
        });
        if !self.menu_open{return}
        let (items,selected)={let list=self.choices.lock().unwrap();(list.items.clone(),list.selected.clone())};
        let mut close=false;
        let popup=Modal::new("clip-choices".into()).frame(view::prefs::surface(ctx)).show(ctx,|ui|{
            ui.set_width(400.);
            ui.spacing_mut().item_spacing.y=10.;
            ui.horizontal(|ui|{
                ui.heading("Videos de esta canción");
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{close=ui.button("Cerrar").clicked();});
            });
            ui.weak("El audio y la posición de reproducción se conservan.");
            if items.is_empty(){
                if self.frame.is_some(){ui.label("Se está usando el archivo local.");}
                else if let Some(reason)=&self.error {ui.label(reason);}
                else{ui.horizontal(|ui|{ui.spinner();ui.label("Buscando versiones…");});}
            }
            ScrollArea::vertical().max_height((ctx.screen_rect().height()*0.49).min(380.)).show(ui,|ui|{
                for (rank,id,title,by) in items {
                    let kind=match rank {0=>"Vinculado",1|2=>"Videoclip",4=>"Visualizador",5=>"Letra",6=>"En vivo",_=>"Relacionado"};
                    let label=format!("{}\n{}  ·  {}",title.chars().take(68).collect::<String>(),kind,by.chars().take(48).collect::<String>());
                    if ui.add_sized([ui.available_width()-8.,58.],SelectableLabel::new(selected.as_ref()==Some(&id),label)).clicked(){
                        self.retry=Some(Some(id));
                        close=true;
                    }
                }
            });
            if view::prefs::action(ui,egui_phosphor::regular::ARROWS_CLOCKWISE,"Buscar de nuevo en automático",false){
                self.retry=Some(None);
                close=true;
            }
        });
        if close||popup.should_close(){self.menu_open=false;ctx.request_repaint();}
        else if self.frame.is_some(){ctx.request_repaint_after(Duration::from_millis(600));}
    }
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
        let unchanged=match (self.path.as_ref(),path) {
            (Some(a),Some(b))=>a.same_playback(b),
            (None,None)=>true,
            _=>false,
        };
        let request=if unchanged {self.retry.take()}else{None};
        if !unchanged || request.is_some() {
            let manual=request.flatten();
            let choices=if manual.is_some(){self.choices.clone()}else{Choices::default()};
            *self = Self::default();
            self.choices=choices.clone();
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
                        let (mut reader, first, _relay) = reader(&file, &stop, position,choices,manual)?;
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
                            stream::LOGIN | stream::RESTRICTED | stream::DENIED => {
                                "El proveedor restringió el video"
                            }
                            stream::RATE => "El proveedor pide esperar",
                            stream::OFFLINE => "Se interrumpió la conexión",
                            "Sin coincidencia de video" => "Sin coincidencia de video",
                            "Sin MP4 compatible" => "Sin MP4 compatible",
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
                .is_some_and(|t| t.elapsed() > Duration::from_secs(30))
        {
            self.fail();
            self.error = Some("Tiempo de espera agotado".into());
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct RectPx { x: usize, y: usize, w: usize, h: usize }
impl RectPx {
    fn full(w: usize, h: usize) -> Self { Self { x: 0, y: 0, w, h } }
    fn from_area(data: &[u8; 16], width: usize, height: usize) -> Option<Self> {
        // MFVideoArea = two signed 16.16 MFOffsets followed by a SIZE.
        let value = |i: usize| i32::from_le_bytes(data[i..i+4].try_into().unwrap());
        let x = usize::try_from(value(0)).ok()?.checked_add(32768)? >> 16;
        let y = usize::try_from(value(4)).ok()?.checked_add(32768)? >> 16;
        let w = usize::try_from(value(8)).ok()?;
        let h = usize::try_from(value(12)).ok()?;
        (w > 0 && h > 0 && x.checked_add(w)? <= width && y.checked_add(h)? <= height)
            .then_some(Self { x, y, w, h })
    }
}

// Address the coded surface even when the visible image has a different height.
fn rgb32(bytes: &[u8], pitch: usize, bottom_up: bool, width: usize, height: usize, view: &mut RectPx) -> ColorImage {
    let row = |y: usize| if bottom_up { height - y - 1 } else { y };
    // Some H.264 decoders lose the aperture during RGB conversion. Only trim a
    // small uniform zero-YUV tail at a known alignment boundary. Keep that
    // decision for this stream so intermittent padding never changes the zoom.
    if *view == RectPx::full(width, height) && height % 16 == 0 && width >= 160 {
        let green = |y: usize| {
            let base = row(y) * pitch;
            let g = bytes[base+1];
            (78..=160).contains(&g) && (0..32).all(|i| {
                let p = base + (i * (width - 1) / 31) * 4;
                bytes[p] <= 8 && bytes[p+2] <= 8 && bytes[p+1].abs_diff(g) <= 5
            })
        };
        for expected in [width * 3 / 4, width * 9 / 16] {
            if expected < height && height - expected < 16 && expected > 0
                && green(height - 1) && !green(expected - 1)
                && (expected + 1..height).all(green) {
                view.h = expected;
                break;
            }
        }
    }
    let RectPx {x: left, y: top, w, h} = *view;
    let down = 1.0_f32.min(1920. / w as f32).min(1080. / h as f32);
    let ow = ((w as f32 * down) as usize).max(1);
    let oh = ((h as f32 * down) as usize).max(1);
    let mut pixels = Vec::with_capacity(ow * oh);
    for y in 0..oh {
        let base = row(top + y * h / oh) * pitch + 4 * left;
        for x in 0..ow {
            let p = base + 4 * if ow == w { x } else { x * w / ow };
            pixels.push(Color32::from_rgb(bytes[p+2], bytes[p+1], bytes[p]));
        }
    }
    ColorImage { size: [ow, oh], pixels }
}

#[test]
fn visible_aperture_handles_padding_in_both_orientations() {
    let (w, h) = (480, 368);
    let pitch = w * 4 + 16;
    for reversed in [false, true] {
        let mut buf = vec![0u8; pitch * h];
        for y in 0..h {
            let base = if reversed { h - y - 1 } else { y } * pitch;
            for x in 0..w {
                let i = base + x * 4;
                if y >= 360 {
                    // Decoded zero YUV and the darker green seen in the screen capture.
                    let bgr = if reversed { [1,89,4] } else { [0,135,0] };
                    buf[i..i+3].copy_from_slice(&bgr);
                } else {
                    buf[i+1] = 24;
                    buf[i+2] = if y == 0 { 220 } else { 0 };
                }
            }
        }
        let mut crop = RectPx::full(w, h);
        let frame = rgb32(&buf, pitch, reversed, w, h, &mut crop);
        assert_eq!(frame.size, [480, 360]);
        assert_eq!(frame.pixels[0].r(), 220);
        assert_eq!(frame.pixels.last().unwrap().g(), 24);
        buf.fill(0);
        assert_eq!(rgb32(&buf, pitch, reversed, w, h, &mut crop).size, [480,360]);
        assert_eq!(rgb32(&buf, pitch, reversed, w, h, &mut RectPx::full(w,h)).size, [w,h]);
    }
}
#[test]
fn validate_offsets_and_keep_real_green_frames() {
    let data: [u8;16] = [1i32 << 16, 2 << 16, 478, 360].map(i32::to_le_bytes).concat().try_into().unwrap();
    let rect = RectPx::from_area(&data, 480, 368).unwrap();
    assert_eq!((rect.x,rect.y,rect.w,rect.h), (1,2,478,360));
    assert!(RectPx::from_area(&data, 480, 360).is_none());
    assert!(RectPx::from_area(&[0;16], 480, 368).is_none());
    let green = [0,135,0,0].repeat(480*368);
    assert_eq!(rgb32(&green,1920,false,480,368,&mut RectPx::full(480,368)).size,[480,368]);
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
    unsafe fn aperture(mt: &IMFMediaType, w: usize, h: usize) -> Option<RectPx> {
        let pan = mt.GetUINT32(&MF_MT_PAN_SCAN_ENABLED).unwrap_or(0) != 0;
        for key in [pan.then_some(MF_MT_PAN_SCAN_APERTURE), Some(MF_MT_MINIMUM_DISPLAY_APERTURE), Some(MF_MT_GEOMETRIC_APERTURE)].into_iter().flatten() {
            let mut data = [0u8; 16];
            if mt.GetBlobSize(&key).ok() == Some(16) && mt.GetBlob(&key, &mut data, None).is_ok() {
                if let Some(view) = RectPx::from_area(&data, w, h) { return Some(view); }
            }
        }
        None
    }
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
        geometry: Option<((usize, usize), RectPx)>,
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
                    geometry: None,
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
                    if self.geometry.as_ref().map(|v| v.0) != Some((w, h))
                        || flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                        let view = aperture(&format, w, h).or_else(|| {
                            let input = self.reader.GetNativeMediaType(V, 0).ok()?;
                            let size = input.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
                            let (nw, nh) = ((size >> 32) as usize, size as u32 as usize);
                            if nw == w && nh <= h && h - nh < 16 && nh > 0 {
                                aperture(&input, nw, nh).or_else(|| (nh < h).then_some(RectPx::full(nw, nh)))
                            } else { None }
                        }).unwrap_or(RectPx::full(w, h));
                        self.geometry = Some(((w, h), view));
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
                        let view = &mut self.geometry.as_mut().unwrap().1;
                        Some(rgb32(bytes, pitch, stride < 0, w, h, view))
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

#[cfg(all(test,windows))]
#[test]
fn local_video_and_missing_file_fallback_open_without_a_prompt() {
    let path = PathBuf::from("fixtures/silence.mp4");
    let stop = Stop::default();
    for source in [
        Source::LocalFirst(path.clone(), Box::new(Source::Missing(0))),
        Source::LocalFirst(PathBuf::from("absent.mp4"), Box::new(Source::File(path))),
    ] {
        let (_, pic, _) = reader(&source, &stop, 0.0,Choices::default(),None).unwrap();
        assert_eq!(pic.size, [96,64]);
    }
}

#[test]
fn picker_deduplicates_and_keeps_preferred_match(){
    let mut c=Clips::default();
    let clip=|rank,id:&str|(rank,id.to_owned(),"Luz".to_owned(),"Mar".to_owned());
    c.merge(&[clip(6,"a"),clip(2,"b")]);
    c.merge(&[clip(0,"a")]);
    assert_eq!(c.items,vec![clip(0,"a"),clip(2,"b")]);
}
