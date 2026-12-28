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
    click(&ctx, &mut app, pos2(753., 255.));
    assert!(app.db.likes.contains(&0));
    click(&ctx, &mut app, pos2(55., 149.));
    assert_eq!(app.visible, [0]);
    click(&ctx, &mut app, pos2(75., 413.));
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
    click(&ctx, &mut app, pos2(740., 486.));
    assert!(app.db.volume() > 0.44 && app.db.volume() < 0.47);
    click(&ctx, &mut app, pos2(516., 484.));
    assert_eq!(app.repeat, Repeat::All);
    click(&ctx, &mut app, pos2(797., 255.));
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
    click(&ctx, &mut app, pos2(100., 345.));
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
        assert_eq!(buffer[0], 0x15151b);
        assert!(buffer.contains(&0xc8adff));
    }
}
