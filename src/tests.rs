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
    assert!(!db.fast_playback);
    db.fast_playback = true;
    let list = db.add_list(" Viaje ").unwrap();
    assert!(db.add_list("viaje").is_none() && db.add_list(" ").is_none());
    db.lists[list].ids.push(0);
    db.likes.insert(0);
    db.visit(0);
    db.visit(0);
    db.write(&path).unwrap();
    db.volumes[0] = 0.25;
    db.write(&path).unwrap();
    let db = Library::read(&path).unwrap();
    assert_eq!(db.lists[0].ids, [0]);
    assert!(db.likes.contains(&0));
    assert_eq!(db.history, [0]);
    assert_eq!(db.volume(), 0.25);
    assert!(db.fast_playback);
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
    click(&ctx, &mut app, pos2(800., 313.));
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    let y = 195.;
    click(&ctx, &mut app, pos2(690., y));
    assert!(app.db.likes.contains(&0));
    click(&ctx, &mut app, pos2(55., 194.));
    assert_eq!(app.visible, [0]);
    click(&ctx, &mut app, pos2(36., 80.));
    assert!(app.db.compact);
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
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(694., 230.));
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
    click(&ctx, &mut app, pos2(100., 394.));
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
        assert_ne!(buffer[0], buffer[850 * 201 + 251]);
        assert!(buffer.contains(&0xffffff));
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
    assert_eq!(app.gallery.neighbors, [5, 6, 4, 7, 3, 8, 2, 9, 1]);
    for (x, mode) in [
        (800., Mode::Video),
        (866., Mode::Lyrics),
        (734., Mode::Normal),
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
        channel: String::new(),
    });
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(670., 182.));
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
    assert!(!db.player.minimal);
    db.player.minimal = true;
    db.player.zoom = 1.6;
    db.player.lyrics = [0.6, 0.7];
    db.player.font = 1.4;
    db.follows.push(("UC1".into(), "Prueba".into()));
    db.write(&path).unwrap();
    let db = Library::read(&path).unwrap();
    assert!(db.player.minimal);
    assert_eq!(db.player.zoom, 1.6);
    assert_eq!(db.player.lyrics, [0.6, 0.7]);
    assert_eq!(db.player.font, 1.4);
    assert_eq!(db.follows[0].1, "Prueba");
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
            channel: String::new(),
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

        reduce_motion: true,
        hide_panel: true,
        ..Default::default()
    };
    db.write(&path).unwrap();
    let read = Library::read(&path).unwrap();
    assert!(read.compact && read.reduce_motion && read.hide_panel);
}
#[test]
fn responsive_panel_and_library() {
    let ctx = Context::default();
    let dir = Temp::new();
    let mut app = sample(&ctx, &dir, 60);
    app.db.hide_panel = false;
    for _ in 0..3 {
        frame(&ctx, &mut app, 1280., 800., vec![]);
    }
    for pos in [pos2(1244., 93.), pos2(36., 81.)] {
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

fn player_pointer(ctx: &Context, app: &mut App, pos: Pos2, pressed: Option<bool>, time: f64) {
    let mut events = vec![Event::PointerMoved(pos)];
    if let Some(pressed) = pressed {
        events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
        events,
        time: Some(time),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.player(ctx));
}
#[test]
fn lyrics_and_video_hit_targets_are_independent() {
    for (at, lyrics) in [(pos2(924., 180.), true), (pos2(287., 314.), false)] {
        let ctx = Context::default();
        let dir = Temp::new();
        let mut app = sample(&ctx, &dir, 4);
        app.queue = vec![0, 1, 2, 3];
        app.db.mode = gallery::Mode::Video;
        assert!(!app.db.player.subtitles);
        app.db.player.subtitles = true;
        app.db.player.minimal = true;
        app.now = Status {
            id: Some(1),
            pos: 14.,
            duration: 120.,
            ..Default::default()
        };
        let art = ctx.load_texture(
            "demo",
            ColorImage::new([32, 18], Color32::DARK_RED),
            TextureOptions::LINEAR,
        );
        app.gallery.video.frame = Some(art.clone());
        app.cache.items.insert(
            1,
            media::Art {
                #[cfg(windows)]
                shell: None,
                texture: Some(art),
                palette: glass::DEFAULT,
                clip: None,
                words: media::lyrics("[00:10]Una línea\n[00:15]Otra línea"),
            },
        );
        let dest = at + vec2(42., 36.);
        for (n, (pos, state)) in [
            (at, None),
            (at, None),
            (at, Some(true)),
            (dest, None),
            (dest, Some(false)),
            (dest, None),
            (dest, Some(true)),
            (dest, Some(false)),
            (dest, Some(true)),
            (dest, Some(false)),
        ]
        .into_iter()
        .enumerate()
        {
            player_pointer(&ctx, &mut app, pos, state, n as f64 * 0.045);
        }
        if lyrics {
            assert!(app.db.player.captions[1] > 0.29);
            assert_eq!(app.db.player.offset, [0., 0.]);
            assert!(app.gallery.edit == Some(gallery::Edit::Text));
        } else {
            assert!(app.db.player.offset[0] > 0.);
            assert_eq!(app.db.player.captions, [0.74, 0.27]);
            assert!(app.gallery.edit == Some(gallery::Edit::Video));
        }
        assert_eq!(app.now.pos, 14.);
    }
}
#[test]
fn artwork_palette_follows_image_not_track_name() {
    let a = media::palette(&ColorImage::new([32, 32], Color32::from_rgb(216, 13, 30)));
    let b = media::palette(&ColorImage::new([32, 32], Color32::from_rgb(20, 70, 210)));
    assert!(a[0].r() > a[0].b() && b[0].b() > b[0].r());
    assert_ne!(a, b);
}
#[test]
fn artist_details_are_optional_and_sourced() {
    let value = serde_json::json!({"header":{"musicImmersiveHeaderRenderer":{"title":{"runs":[{"text":"Sol"}]},"monthlyListenerCount":{"runs":[{"text":"123 al mes"}]},"subscriptionButton":{"subscriberCountText":{"runs":[{"text":"42"}]}}}},"contents":{"musicDescriptionShelfRenderer":{"description":{"runs":[{"text":"Ficha breve"}]}},"albums":[{"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"Día"}]},"navigationEndpoint":{"browseEndpoint":{"browseId":"MPRE123"}}}}]}});
    let profile = catalog::artist_profile(&value, "UCdemo", "Nombre alternativo");
    assert_eq!(profile.name, "Sol");
    assert_eq!(profile.monthly, "123 al mes");
    assert_eq!(profile.subs, "42");
    assert_eq!(profile.bio, "Ficha breve");
    assert_eq!(profile.albums[0].1, "Día");
    let empty = catalog::artist_profile(&serde_json::Value::Null, "UCdemo", "Sol");
    assert!(empty.subs.is_empty() && empty.bio.is_empty());
}

#[test]
fn favorite_and_playlist_survive_restart_without_playing() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    app.online.started = true;
    app.go(Page::Online);
    app.online.songs.push(catalog::Song {
        id: "abcdefghijk".into(),
        name: "Luz".into(),
        artist: "Mar".into(),
        channel: "UC123".into(),
        art: String::new(),
    });
    app.db.add_list("Mar");
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    // Featured actions are now inside the three-dot menu.
    click(&ctx, &mut app, pos2(427., 259.));
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(330., 135.));
    assert_eq!(app.db.likes.len(), 1);
    assert!(app.queue.is_empty());
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(427., 259.));
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(330., 171.));
    assert_eq!(app.adding, Some(0));
    for _ in 0..4 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(421., 330.));
    assert_eq!(app.db.lists[0].ids, [0]);
    click(&ctx, &mut app, pos2(421., 330.));
    assert!(app.db.lists[0].ids.is_empty());
    click(&ctx, &mut app, pos2(421., 330.));
    click(&ctx, &mut app, pos2(421., 397.));
    assert!(app.adding.is_none());
    let mut again = App::new(&Context::default(), app.path.clone(), vec![]);
    again.go(Page::Likes);
    assert_eq!(again.visible, [0]);
    again.go(Page::List(0));
    assert_eq!(again.visible, [0]);
    assert_eq!(again.db.remote[&0].id, "abcdefghijk");
    for _ in 0..2 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(55., 194.));
    assert!(app.page == Page::Likes);
    for _ in 0..2 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(800., 313.));
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    // Seven menu actions, anchored above the first row.
    let y = 160.;
    click(&ctx, &mut app, pos2(690., y));
    assert!(app.visible.is_empty() && app.db.likes.is_empty());
    assert_eq!(app.db.lists[0].ids, [0]);
}

#[test]
fn artwork_is_matched_to_artist_releases() {
    let root = serde_json::json!({"contents":[{"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"Sol"}]},"navigationEndpoint":{"browseEndpoint":{"browseId":"MPRE1"}},"thumbnailRenderer":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"small"},{"url":"large"}]}}}}}]});
    let info = catalog::artist_profile(&root, "UCtest", "Sol");
    assert_eq!(info.artwork, vec![("MPRE1".to_owned(), "large".to_owned())]);
}
#[test]
fn search_is_centered_in_compact_layout() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    app.db.compact = true;
    frame(&ctx, &mut app, 850., 545., vec![]);
    click(&ctx, &mut app, pos2(425., 30.));
    frame(&ctx, &mut app, 850., 545., vec![Event::Text("Sol".into())]);
    assert_eq!(app.online.input, "Sol");
    assert!(app.db.compact);
}
#[test]
fn expanded_add_and_like_controls_work_in_both_layouts() {
    for minimal in [false, true] {
        let dir = Temp::new();
        let ctx = Context::default();
        let mut app = sample(&ctx, &dir, 2);
        app.db.player.minimal = minimal;
        app.queue = vec![0, 1];
        app.now.id = Some(1);
        app.gallery.open = true;
        app.db.tracks[1].title = "Sol".into();
        let mut t = 0.;
        for p in [
            pos2(681., if minimal { 492. } else { 496. }),
            pos2(1248., 33.),
            pos2(1140., 80.),
        ] {
            for pressed in [None, None, None, Some(true), Some(false)] {
                t += 0.08;
                player_pointer(&ctx, &mut app, p, pressed, t);
            }
        }
        assert!(app.db.likes.contains(&1));
        assert_eq!(app.adding, Some(1));
        assert!(app.gallery.open);
        assert_eq!(app.queue, [0, 1]);
    }
}
#[test]
fn mini_controls_work_for_a_suggestion_before_playback() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 0);
    app.online.started = true;
    app.online.songs = vec![catalog::Song {
        id: "abcdefghijk".into(),
        name: "Arena".into(),
        artist: "Costa".into(),
        channel: "UC123".into(),
        art: String::new(),
    }];
    app.go(Page::Online);
    for _ in 0..3 {
        frame(&ctx, &mut app, 850., 545., vec![]);
    }
    click(&ctx, &mut app, pos2(560., 488.));
    assert!(app.db.likes.contains(&0));
    click(&ctx, &mut app, pos2(290., 488.));
    assert_eq!(app.adding, Some(0));
    assert!(app.queue.is_empty());
    assert_eq!(app.db.tracks.len(), 1);
}

#[test]
fn double_click_locks_and_unlocks_lyrics_without_zoom() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &dir, 2);
    app.now.id = Some(1);
    app.gallery.open = true;
    app.db.mode = gallery::Mode::Lyrics;
    app.db.player.minimal = true;
    let start = app.db.player.lyrics;
    let p = pos2(851., 355.);
    let q = p + vec2(-89., 55.);
    let mut t = 0.;
    let mut gesture = |app: &mut App, from: Pos2, to: Pos2, click: bool| {
        t += 0.55;
        for (point, state) in [
            (from, None),
            (from, None),
            (from, Some(true)),
            (if click { from } else { to }, None),
            (to, Some(false)),
        ] {
            t += 0.04;
            player_pointer(&ctx, app, point, state, t);
        }
        if click {
            for state in [true, false] {
                t += 0.04;
                player_pointer(&ctx, app, to, Some(state), t);
            }
        }
    };
    gesture(&mut app, p, q, false);
    assert_eq!(start, app.db.player.lyrics);
    gesture(&mut app, p, p, true);
    assert!(app.gallery.moving);
    gesture(&mut app, p, q, false);
    let end = app.db.player.lyrics;
    assert_ne!(end, start);
    gesture(&mut app, q, q, true);
    assert!(!app.gallery.moving);
    gesture(&mut app, q, p, false);
    assert_eq!(end, app.db.player.lyrics);
    assert!(app.gallery.edit.is_none());
}

#[test]
fn old_playlists_migrate_and_custom_order_survives() {
    let dir = Temp::new();
    let p = dir.0.join("db.json");
    fs::write(
        &p,
        br#"{"lists":[{"name":"Brisa","ids":[]},{"name":"Arena","ids":[]}]}"#,
    )
    .unwrap();
    let mut db = Library::read(&p).unwrap();
    assert_eq!(db.ordered_lists(), [1, 0]);
    db.add_list("Costa");
    db.list_order = vec![0, 2, 1];
    db.region = "MX".into();
    db.list_sort = 2;
    assert_eq!(db.ordered_lists(), [1, 0, 2]);
    db.list_sort = 0;
    db.write(&p).unwrap();
    let db = Library::read(&p).unwrap();
    assert_eq!(db.ordered_lists(), [0, 2, 1]);
    assert_eq!(db.region, "MX");
    assert_eq!(db.lists[0].name, "Brisa");
}
#[test]
fn playlist_sort_does_not_mutate_custom_order() {
    let ctx = Context::default();
    let d = Temp::new();
    let mut app = sample(&ctx, &d, 4);
    app.db.add_list("Ruta");
    app.db.lists[0].ids = vec![2, 0, 3, 1];
    app.db.lists[0].order = 2;
    app.go(Page::List(0));
    assert_eq!(app.visible, [0, 1, 2, 3]);
    app.db.lists[0].order = 0;
    app.filter();
    assert_eq!(app.visible, [2, 0, 3, 1]);
}

#[test]
fn drag_playlist_and_song_from_sidebar_and_collection() {
    let d = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &d, 3);
    app.db.add_list("Primera");
    app.db.add_list("Segunda");
    app.db.lists[0].ids = vec![0, 1, 2];
    app.go(Page::List(0));
    let mut drag = |a: Pos2, b: Pos2| {
        for (p, press) in [
            (a, None),
            (a, None),
            (a, Some(true)),
            (a + vec2(1., 12.), None),
            (b, None),
            (b, Some(false)),
            (b, None),
        ] {
            let mut ev = vec![Event::PointerMoved(p)];
            if let Some(pressed) = press {
                ev.push(Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                })
            }
            frame(&ctx, &mut app, 850., 545., ev);
        }
    };
    drag(pos2(100., 394.), pos2(100., 442.));
    drag(pos2(390., 313.), pos2(390., 369.));
    assert_eq!(app.db.list_order, [0, 1]);
    assert_eq!(app.visible, [1, 0, 2]);
    assert!(app.queue.is_empty());
}
#[test]
fn mini_buttons_switch_size_and_exit() {
    let d = Temp::new();
    let ctx = Context::default();
    let mut app = sample(&ctx, &d, 1);
    app.now.id = Some(0);
    app.desk.mini = true;
    let mut activate = |p: Pos2, h: f32| {
        for press in [None, None, Some(true), Some(false)] {
            let mut ev = vec![Event::PointerMoved(p)];
            if let Some(pressed) = press {
                ev.push(Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                })
            }
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(482., h))),
                events: ev,
                ..Default::default()
            };
            let _ = ctx.run(input, |c| app.miniature(c));
        }
    };
    activate(pos2(394., 42.), 84.);
    activate(pos2(428., 176.), 218.);
    assert!(app.desk.mini_lyrics && !app.desk.mini);
}
#[test]
fn video_does_not_restore_caption_overlay() {
    let p: gallery::Preferences = serde_json::from_str(r#"{"subtitles":true}"#).unwrap();
    assert!(!p.subtitles);
}

#[test]
fn likes_sort_and_removal() {
    let dir = Temp::new();
    let ctx = Context::default();
    let mut a = sample(&ctx, &dir, 4);
    a.like(3);
    a.like(0);
    a.like(2);
    a.go(Page::Likes);
    assert_eq!(a.visible, [3, 0, 2]);
    a.db.favorites.order = 2;
    a.filter();
    assert_eq!(a.visible, [0, 2, 3]);
    a.db.favorites.order = 1;
    a.filter();
    assert_eq!(a.visible, [2, 0, 3]);
    a.like(0);
    assert_eq!(a.visible, [2, 3]);
    a.like(0);
    assert_eq!(a.visible, [0, 2, 3]);
}

#[test]
fn onda_optional_layouts() {
    let dir=Temp::new();
    let ctx=Context::default();
    let mut app=sample(&ctx,&dir,1);
    assert!(!app.db.onda);
    app.db.onda=true;
    app.db.reduce_motion=true;
    motion::reduced(&ctx,true);
    app.db.player.select(gallery::Style::Desktop);
    app.db.tracks[0].title="Horizonte".into();
    app.db.tracks[0].artist="Costa Norte".into();
    app.online.started=true;
    app.online.feed=catalog::Feed::Home;
    app.page=Page::Online;
    let artists=["Costa Norte","Mar Abierto","Selva","Astral","Eclipse","El Faro","Iris","Sur"];
    let titles=["Horizonte","La orilla","Verde","Sin gravedad","Media luz","La bahía","Colores","Entre montañas"];
    let palette=[Color32::from_rgb(112,167,240),Color32::from_rgb(39,89,188)];
    for i in 0..artists.len(){
        let id=format!("{i:011}");
        let mut pixels=ColorImage::new([288,288],Color32::BLACK);
        for (j,p) in pixels.pixels.iter_mut().enumerate(){
            let x=(j%288) as f32/288.;
            let y=(j/288) as f32/288.;
            let t=i as f32;
            let wave=0.6+0.08*(x*7.+t).sin()+0.035*(x*12.+t).cos();
            let phase=(x+0.3*t)*4.2;
            let glow=(1.-(x-0.54).hypot(y-0.43)*1.65).max(0.);
            let light=if (x-0.54).hypot(y-0.43)<0.19 {1.}else if y>wave {0.12+0.37*glow+0.07*(y*52.+phase).sin()}else{0.24+glow*0.78};
            *p=Color32::from_rgb(((153.+99.*(phase+0.6).sin())*light) as u8,((171.+64.*(phase+2.).cos())*light) as u8,((180.+75.*(phase-2.).cos())*light) as u8);
        }
        app.online.pics.insert(id.clone(),ctx.load_texture(&id,pixels,TextureOptions::LINEAR));
        app.online.songs.push(catalog::Song{id,name:titles[i].into(),artist:artists[i].into(),channel:String::new(),art:String::new()});
    }
    app.cache.items.insert(0,media::Art{
        #[cfg(windows)] shell:None,
        texture:app.online.pics.get("00000000000").cloned(),
        palette,clip:None,
        words:media::lyrics("[00:00]Prueba de lectura\n[00:07]Tamaño adaptable\n[00:13]Desplazamiento vertical\n[00:18]Texto sincronizado\n[00:24]Línea activa\n[00:30]Selecciona una línea para saltar\n[00:34]Ajuste automático del ancho\n[00:41]Siguiente línea\n[00:46]Fin de la prueba"),
    });
    app.now.id=Some(0);
    app.now.pos=26.;
    app.now.duration=183.;
    app.db.mode=gallery::Mode::Normal;
    let mut renderer=raster::Raster::default();
    for (name,w,h) in [("compacta",850,545),("inicio",1280,800),("letras",1280,720),("mini",420,64)]{
        let mut buffer=vec![0u32;w*h];
        for _ in 0..3 {
            let out=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w as f32,h as f32))),..Default::default()},|c|{
                match name{
                    "letras"=>app.player(c),
                    "mini"=>app.miniature(c),
                    _=>app.window(c)
                }
            });
            if name=="letras" {assert!(app.gallery.video.badge(&ctx).is_none());}
            assert!(out.shapes.len()<600);
            renderer.paint(&mut buffer,w,&ctx,out);
        }
        assert!(buffer.iter().any(|p|*p>0xe0e0e0));
        if std::env::var_os("NEXTBOX_PREVIEWS").is_some(){
            let rgb=buffer.iter().flat_map(|p|[(p>>16) as u8,(p>>8) as u8,*p as u8]).collect::<Vec<_>>();
            image::save_buffer(format!("onda-{name}.png"),&rgb,w as u32,h as u32,image::ColorType::Rgb8).unwrap();
        }
    }
    app.db.write(&dir.0.join("onda.json")).unwrap();
    assert!(Library::read(&dir.0.join("onda.json")).unwrap().onda);
}

#[test]
fn offline_artist_uses_only_known_matches() {
    let dir=Temp::new();
    let ctx=Context::default();
    let mut app=sample(&ctx,&dir,0);
    app.online.started=true;
    app.online.failed=true;
    app.online.feed=catalog::Feed::Artist(String::new(),"Azul".into());
    app.page=Page::Online;
    for (i,artist) in ["Otro","Azul"].into_iter().enumerate() {
        app.db.register(&catalog::Song{id:format!("{i:011}"),name:"Norte".into(),artist:artist.into(),channel:String::new(),art:String::new()});
    }
    let _=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(850.,545.))),..Default::default()},|c|app.window(c));
    assert_eq!(app.online.songs.len(),1);
    assert_eq!(app.online.songs[0].artist,"Azul");
    assert_eq!(app.online.profile.as_ref().unwrap().name,"Azul");
}

#[test]
fn onda_heart_and_collapse_use_the_existing_player(){
    let dir=Temp::new();
    let ctx=Context::default();
    let mut app=sample(&ctx,&dir,1);
    app.db.onda=true;
    app.now.id=Some(0);
    app.queue=vec![0];
    app.db.mode=gallery::Mode::Normal;
    app.gallery.open=true;
    let mut tap=|point:Pos2,mini:bool|{
        for button in [None,None,Some(true),Some(false)] {
            let mut events=vec![Event::PointerMoved(point)];
            if let Some(pressed)=button {
                events.push(Event::PointerButton{pos:point,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE});
            }
            let size=if mini{vec2(420.,64.)}else{vec2(1280.,720.)};
            let _=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,size)),events,..Default::default()},|c|if mini{app.miniature(c)}else{app.player(c)});
        }
    };
    tap(pos2(45.,43.),false);
    tap(pos2(179.,29.),true);
    assert!(!app.gallery.open);
    assert!(app.db.likes.contains(&0));
    assert_eq!(app.queue,[0]);
    assert_eq!(app.now.id,Some(0));
}
