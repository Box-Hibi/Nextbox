use super::*;
use std::{fs, io::Write};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "nextbox-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn wav(&self) -> PathBuf {
        let p = self.0.join("Señal de prueba.wav");
        let mut f = fs::File::create(&p).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&16036u32.to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data")
            .unwrap();
        f.write_all(&16000u32.to_le_bytes()).unwrap();
        f.write_all(&[0; 16000]).unwrap();
        p
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn folder_import_deduplicates_and_decodes() {
    let dir = Temp::new();
    let wav = dir.wav();
    fs::write(dir.0.join("bad.mp3"), b"broken").unwrap();
    let rx = library::scan(
        Context::default(),
        vec![wav.clone(), dir.0.clone()],
        Default::default(),
    );
    let songs: Vec<_> = rx.into_iter().flatten().collect();
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].title, "Señal de prueba");
    assert_eq!(songs[0].seconds, 1);
    let source = rodio::Decoder::try_from(fs::File::open(wav).unwrap()).unwrap();
    assert_eq!(source.count(), 8000);
}
#[test]
fn library_round_trip() {
    let dir = Temp::new();
    let path = dir.0.join("test.json");
    let mut db = Library::read(&path).unwrap();
    db.tracks.push(Track {
        path: dir.wav(),
        title: "Sol".into(),
        artist: "A".into(),
        album: "B".into(),
        seconds: 1,
    });
    let list = db.add_list(" Viaje ").unwrap();
    assert!(db.add_list("viaje").is_none() && db.add_list(" ").is_none());
    db.lists[list].ids.push(0);
    db.likes.insert(0);
    db.visit(0);
    db.visit(0);
    db.write(&path).unwrap();
    db.game = true;
    db.write(&path).unwrap();
    let db = Library::read(&path).unwrap();
    assert_eq!(db.lists[0].ids, [0]);
    assert!(db.likes.contains(&0));
    assert_eq!(db.history, [0]);
    assert_eq!(db.volume(), 0.25);
}
fn frame(ctx: &Context, app: &mut App, w: f32, h: f32, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
        events,
        ..Default::default()
    };
    ctx.run(input, |c| app.draw(c))
}
fn click(ctx: &Context, app: &mut App, pos: Pos2) {
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            850.,
            545.,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}
fn sample(ctx: &Context, dir: &Temp, n: usize) -> App {
    let mut app = App::new(ctx, Some(dir.0.join("db.json")), vec![]);
    for i in 0..n {
        app.db.tracks.push(Track {
            path: dir.0.join(format!("{i}.wav")),
            title: format!("Pista de prueba {}", i + 1),
            artist: "Artista local".into(),
            album: format!("Álbum {}", 1 + i / 10),
            seconds: 183,
        });
    }
    app.filter();
    app
}
#[test]
fn small_window_controls_and_large_library() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 10000);
    let _ = frame(&ctx, &mut app, 850., 545., vec![]);
    let output = frame(&ctx, &mut app, 850., 545., vec![]);
    assert!(
        output.shapes.len() < 500,
        "Only visible rows should be drawn"
    );
    click(&ctx, &mut app, pos2(710., 313.));
    assert!(app.db.likes.contains(&0));
    click(&ctx, &mut app, pos2(55., 232.));
    assert_eq!(app.visible, [0]);
    click(&ctx, &mut app, pos2(751., 32.));
    assert!(app.db.game);
    app.go(Page::Library);
    app.query = "ÁLBUM 1000".into();
    app.filter();
    assert_eq!(app.visible.len(), 10);
    app.query = "Pista de prueba 10000".into();
    app.filter();
    assert_eq!(app.visible, [9999]);
}
#[test]
fn volume_repeat_and_playlist_controls() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 30);
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(757., 503.));
    assert!(app.db.volume() > 0.44 && app.db.volume() < 0.47);
    click(&ctx, &mut app, pos2(517., 488.));
    assert_eq!(app.repeat, Repeat::All);
    click(&ctx, &mut app, pos2(800., 313.));
    assert_eq!(app.adding, Some(0));
    app.new_list = Some("Prueba".to_owned());
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    frame(
        &ctx,
        &mut app,
        850.,
        545.,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert_eq!(app.db.lists[0].ids, [0]);
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(100., 425.));
    assert_eq!(app.visible, [0]);
}
#[test]
fn desktop_paints_and_sleeps_without_opengl() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    let mut renderer = raster::Raster::default();
    let mut buffer = vec![0; 850 * 545];
    for i in 0..4 {
        let out = frame(&ctx, &mut app, 850., 545., vec![]);
        if i == 3 {
            assert_eq!(
                out.viewport_output[&ViewportId::ROOT].repaint_delay,
                Duration::MAX
            );
        }
        renderer.paint(&mut buffer, 850, &ctx, out);
        assert_ne!(buffer[0], buffer[850 * 201 + 27]);
        assert!(buffer.contains(&0x1ed760));
    }
}
#[test]
fn timed_lyrics_and_offset() {
    let w =
        media::lyrics("\u{feff}[ar:X]\n[00:04.00][00:01,50]Dos veces\n[00:03]Centro\n[offset:500]");
    assert!(w.timed);
    assert_eq!(
        w.lines.iter().map(|l| l.at).collect::<Vec<_>>(),
        [1., 2.5, 3.5]
    );
    assert_eq!(w.lines[1].words, "Centro");
    assert!(!media::lyrics("Verso sin reloj").timed);
}
#[test]
fn mp4_with_silent_audio() {
    let f = fs::File::open("fixtures/silence.mp4").unwrap();
    let samples = rodio::Decoder::try_from(f).unwrap().count();
    assert!(samples >= 8000);
}
#[test]
fn switch_tabs_preserves_local_song_and_clock() {
    use gallery::Mode;
    let ctx = Context::default();
    let dir = Temp::new();
    let mut app = sample(&ctx, &dir, 10);
    app.queue = (0..10).collect();
    app.now = Status {
        id: Some(5),
        pos: 24.2,
        duration: 198.,
        playing: true,
        ..Default::default()
    };
    app.gallery.transition(&app.queue, None, 5, 0.);
    assert_eq!(app.gallery.neighbors, [5, 6, 4, 7, 3, 8, 2]);
    for (x, mode) in [
        (758., Mode::Video),
        (1005., Mode::Lyrics),
        (563., Mode::Normal),
    ] {
        let pos = pos2(x * 0.6, 33.);
        for click in [None, Some(true), Some(false)] {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = click {
                events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                })
            }
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 600.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |c| app.player(c));
        }
        assert_eq!(app.db.mode, mode);
        assert_eq!(app.now.id, Some(5));
        assert_eq!(app.now.pos, 24.2);
        assert!(app.now.playing);
        assert_eq!(app.queue, (0..10).collect::<Vec<_>>());
    }
}
#[test]
fn online_cover_starts_native_queue() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    app.online.started = true;
    app.go(Page::Online);
    app.online.songs.push(catalog::Song {
        id: "abcdefghijk".into(),
        name: "Ejemplo".into(),
        artist: "Prueba".into(),
        art: String::new(),
    });
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(320., 154.));
    assert_eq!(app.queue, [0]);
    assert!(!app.gallery.open);
    assert_eq!(app.db.remote[&0].id, "abcdefghijk");
    assert!(app.db.tracks[0].path.as_os_str().is_empty());
    app.go(Page::Library);
    assert!(app.visible.is_empty());
    app.like(0);
    app.go(Page::Likes);
    assert_eq!(app.visible, [0]);
}

#[test]
fn style_upgrades_and_persists() {
    let dir = Temp::new();
    let path = dir.0.join("db.json");
    fs::write(&path, r#"{"tracks":[],"game":true,"mode":"Lyrics"}"#).unwrap();
    let mut db = Library::read(&path).unwrap();
    assert!(db.game && db.tone == glass::Tone::Mint);
    assert_eq!(db.density, 15);
    db.tone = glass::Tone::Cherry;
    db.density = 35;
    db.classic = true;
    db.write(&path).unwrap();
    let db = Library::read(&path).unwrap();
    assert!(db.classic && db.tone == glass::Tone::Cherry);
    assert_eq!(db.density, 35);
    assert_eq!(db.mode, gallery::Mode::Lyrics);
}

#[test]
fn browse_and_style_controls_are_interactive() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    app.online.started = true;
    app.go(Page::Online);
    for i in 0..12 {
        app.online.songs.push(catalog::Song {
            id: format!("abcdefgh{i:03}"),
            name: format!("Demo {i}"),
            artist: "Intérprete".into(),
            art: String::new(),
        });
    }
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(473., 488.));
    assert_eq!(app.scene.focus, 1);
    assert!(app.queue.is_empty());
    click(&ctx, &mut app, pos2(806., 32.));
    assert!(app.scene.settings);
    for _ in 0..2 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    assert!(app.scene.settings);
}

#[test]
fn desktop_preferences_survive_restart() {
    let dir = Temp::new();
    let path = dir.0.join("db.json");
    let db = Library {
        compact: true,
        flat: true,
        reduce_motion: true,
        hide_panel: true,
        ..Default::default()
    };
    db.write(&path).unwrap();
    let read = Library::read(&path).unwrap();
    assert!(read.compact && read.flat && read.reduce_motion && read.hide_panel);
}
#[test]
fn responsive_panel_and_library() {
    let ctx = Context::default();
    let dir = Temp::new();
    let mut app = sample(&ctx, &dir, 60);
    for _ in 0..3 {
        frame(&ctx, &mut app, 1280., 800., vec![]);
    }
    for pos in [pos2(1244., 93.), pos2(36., 94.)] {
        for pressed in [true, false] {
            frame(
                &ctx,
                &mut app,
                1280.,
                800.,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }
    assert!(app.db.hide_panel && app.db.compact);
    assert_eq!(app.visible.len(), 60);
}
