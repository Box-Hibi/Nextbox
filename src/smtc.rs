// The shell's media session is independent of Explorer's taskbar thumbnails.
use crate::{App, Command};
use std::{
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows::{
    core::{factory, Result, HSTRING},
    Foundation::{EventRegistrationToken, TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus as Status, MediaPlaybackType,
        PlaybackPositionChangeRequestedEventArgs as Seek, SystemMediaTransportControls as Controls,
        SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as Press,
        SystemMediaTransportControlsTimelineProperties as TimeLine,
    },
    Storage::Streams::{
        DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference as Picture,
    },
    Win32::{
        Foundation::HWND,
        System::WinRT::{
            ISystemMediaTransportControlsInterop, RoInitialize, RoUninitialize,
            RO_INIT_MULTITHREADED,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub(crate) struct Cover {
    pub picture: Picture,
    pub jpeg: Vec<u8>,
}
pub fn image(img: &egui::ColorImage) -> Option<Cover> {
    // Runs on the existing image worker. Reuse the same art, including embedded local covers.
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED).ok()?;
    }
    let out = encode(img);
    unsafe {
        RoUninitialize();
    }
    out
}
fn encode(img: &egui::ColorImage) -> Option<Cover> {
    let mut bytes = Vec::new();
    let rgb: Vec<u8> = img
        .pixels
        .iter()
        .flat_map(|c| [c.r(), c.g(), c.b()])
        .collect();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85)
        .encode(
            &rgb,
            img.width() as u32,
            img.height() as u32,
            image::ExtendedColorType::Rgb8,
        )
        .ok()?;
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let writer = DataWriter::CreateDataWriter(&stream).ok()?;
    writer.WriteBytes(&bytes).ok()?;
    writer.StoreAsync().ok()?.get().ok()?;
    writer.DetachStream().ok()?;
    stream.Seek(0).ok()?;
    Some(Cover{picture:Picture::CreateFromStream(&stream).ok()?,jpeg:bytes})
}
enum Action {
    Key(Button),
    Seek(f32),
}
pub struct Session {
    controls: Controls,
    button: EventRegistrationToken,
    seek: Option<EventRegistrationToken>,
    rx: Receiver<Action>,
    last: Option<(Option<usize>, Option<String>, bool)>,
    status: Option<Status>,
    time: Option<(Instant, f32, f32)>,
}
fn ticks(s: f32) -> TimeSpan {
    TimeSpan {
        Duration: (s.max(0.) as f64 * 10_000_000.) as i64,
    }
}
impl Session {
    pub fn new(w: &Window, ctx: &egui::Context) -> Option<Self> {
        let RawWindowHandle::Win32(h) = w.window_handle().ok()?.as_raw() else {
            return None;
        };
        let interop = factory::<Controls, ISystemMediaTransportControlsInterop>().ok()?;
        let controls: Controls = unsafe { interop.GetForWindow(HWND(h.hwnd.get())).ok()? };
        let (tx, rx) = mpsc::channel();
        let (wake, buttons) = (ctx.clone(), tx.clone());
        let button = controls
            .ButtonPressed(&TypedEventHandler::<Controls, Press>::new(
                move |_, args| {
                    if let Some(args) = args {
                        let _ = buttons.send(Action::Key(args.Button()?));
                        wake.request_repaint();
                    }
                    Ok(())
                },
            ))
            .ok()?;
        let wake = ctx.clone();
        let seek = controls
            .PlaybackPositionChangeRequested(&TypedEventHandler::<Controls, Seek>::new(
                move |_, args| {
                    if let Some(args) = args {
                        let _ = tx.send(Action::Seek(
                            args.RequestedPlaybackPosition()?.Duration as f32 / 1e7,
                        ));
                        wake.request_repaint();
                    }
                    Ok(())
                },
            ))
            .ok();
        Some(Self {
            controls,
            rx,
            button,
            seek,
            last: None,
            status: None,
            time: None,
        })
    }
    pub fn update(&mut self, app: &mut App) -> Result<()> {
        while let Ok(a) = self.rx.try_recv() {
            match a {
                Action::Key(Button::Next) => app.engine.send(Command::Next),
                Action::Key(Button::Previous) => app.engine.send(Command::Prev),
                Action::Key(Button::Play) if !app.now.playing && !app.now.loading => app.toggle(),
                Action::Key(Button::Pause | Button::Stop) if app.now.playing => app.toggle(),
                Action::Seek(s) if app.now.duration > 0. => app
                    .engine
                    .send(Command::Seek(s.clamp(0., app.now.duration))),
                _ => (),
            }
        }
        let c = &self.controls;
        let n = &app.now;
        let track = n.id.and_then(|i| app.db.tracks.get(i));
        if track.is_none() && n.live.is_none() {
            if self.status.is_some() {
                c.SetPlaybackStatus(Status::Stopped)?;
                c.SetIsEnabled(false)?;
                c.DisplayUpdater()?.ClearAll()?;
                self.last = None;
                self.status = None;
                self.time = None;
            }
            return Ok(());
        }
        let art =
            n.id.and_then(|i| app.cache.items.get(&i))
                .and_then(|a| a.shell.as_ref());
        let stamp = (n.id, n.live.clone(), art.is_some());
        let changed = self.last.as_ref() != Some(&stamp);
        if changed {
            c.SetIsPlayEnabled(true)?;
            c.SetIsPauseEnabled(true)?;
            c.SetIsNextEnabled(n.live.is_none())?;
            c.SetIsPreviousEnabled(n.live.is_none())?;
            c.SetIsEnabled(true)?;
            let d = c.DisplayUpdater()?;
            d.ClearAll()?;
            d.SetType(MediaPlaybackType::Music)?;
            let music = d.MusicProperties()?;
            music.SetTitle(&HSTRING::from(
                n.live
                    .as_deref()
                    .or_else(|| track.map(|t| t.title.as_str()))
                    .unwrap_or("Nextbox"),
            ))?;
            music.SetArtist(&HSTRING::from(
                track.map_or("Nextbox", |t| t.artist.as_str()),
            ))?;
            music.SetAlbumTitle(&HSTRING::from(track.map_or("", |t| t.album.as_str())))?;
            if let Some(pic) = art {
                let _ = d.SetThumbnail(&pic.picture);
            }
            d.Update()?;
            self.last = Some(stamp);
        }
        let status = if n.playing {
            Status::Playing
        } else if n.loading {
            Status::Changing
        } else {
            Status::Paused
        };
        let force = changed || self.status != Some(status);
        if force {
            c.SetPlaybackStatus(status)?;
            self.status = Some(status);
        }
        let duration = if n.duration > 0. {
            n.duration
        } else {
            track.map_or(0., |t| t.seconds as f32)
        };
        if force
            || self.time.is_none_or(|(t, p, d)| {
                d != duration
                    || (n.pos - p).abs() > 1.5
                    || n.playing && t.elapsed() >= Duration::from_secs(1)
            })
        {
            let t = TimeLine::new()?;
            t.SetStartTime(ticks(0.))?;
            t.SetMinSeekTime(ticks(0.))?;
            t.SetEndTime(ticks(duration))?;
            t.SetMaxSeekTime(ticks(duration))?;
            t.SetPosition(ticks(n.pos.min(duration)))?;
            c.UpdateTimelineProperties(&t)?;
            self.time = Some((Instant::now(), n.pos, duration));
        }
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.button);
        if let Some(t) = self.seek {
            let _ = self.controls.RemovePlaybackPositionChangeRequested(t);
        }
        let _ = self.controls.SetPlaybackStatus(Status::Closed);
        let _ = self.controls.SetIsEnabled(false);
    }
}
#[test]
fn shell_cover_and_clock() {
    assert_eq!(ticks(124.).Duration, 1_240_000_000);
    assert!(image(&egui::ColorImage::new([16, 16], egui::Color32::BLUE)).is_some());
}

// The CI desktop may lack the Windows media broker. Run separately from codec tests.
#[test]
#[ignore = "requires a Windows interactive desktop with the shell media broker"]
#[allow(deprecated)]
fn shell_window_session() {
    use winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows};
    let events = EventLoop::builder().with_any_thread(true).build().unwrap();
    let w = events
        .create_window(Window::default_attributes().with_title("Nextbox"))
        .unwrap();
    let _bar = crate::taskbar::Bar::new(&w);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, None, vec![]);
    let mut session = Session::new(&w, &ctx).expect("SMTC GetForWindow");
    app.db.tracks.push(crate::Track {
        title: "Prueba de Windows".into(),
        artist: "Nextbox".into(),
        seconds: 309,
        path: Default::default(),
        album: "Pruebas".into(),
    });
    let cover=std::thread::spawn(||image(&egui::ColorImage::new([32,32],egui::Color32::BLUE))).join().unwrap().unwrap();
    app.cache.items.insert(0,crate::media::Art{
        shell:Some(cover),texture:None,palette:crate::glass::DEFAULT,
        words:Default::default(),clip:None,
    });
    app.now.id = Some(0);
    app.now.playing = true;
    app.now.pos = 124.;
    app.now.duration = 309.;
    session.update(&mut app).unwrap();
    assert!(session.controls.IsEnabled().unwrap());
    assert!(session.controls.DisplayUpdater().unwrap().Thumbnail().is_ok());
    assert!(session.controls.PlaybackStatus().unwrap() == Status::Playing);
    let d = session
        .controls
        .DisplayUpdater()
        .unwrap()
        .MusicProperties()
        .unwrap();
    assert_eq!(d.Title().unwrap().to_string(), "Prueba de Windows");
    assert_eq!(d.Artist().unwrap().to_string(), "Nextbox");
    app.now.playing = false;
    session.update(&mut app).unwrap();
    assert!(session.controls.PlaybackStatus().unwrap() == Status::Paused);
    app.now.id = None;
    session.update(&mut app).unwrap();
    assert!(!session.controls.IsEnabled().unwrap());
}
