use super::*;
fn list(n: usize) -> Value {
    json!({"format":"nyx-playlist-1","name":"Eco","tracks":(0..n).map(|i|json!({"id":format!("https://www.youtube.com/watch?v={:011}",i%3),"title":format!("Canción {}",i%3),"artist":"Prueba","duration":180.5,"source":"YouTube","kind":"song"})).collect::<Vec<_>>()})
}
fn req(session: u64, msg: Value) -> Request {
    Request {
        catalog: None,
        session,
        msg,
        expires: Instant::now() + Duration::from_secs(13),
        reply: mpsc::sync_channel(1).0,
    }
}
#[test]
fn lists_and_keys() {
    let ctx = Context::default();
    let mut a = App::new(&ctx, None, vec![]);
    for ty in ["saveList", "saveList", "enqueue"] {
        assert!(a
            .execute(&req(1, json!({"type":ty,"id":1,"data":list(99)})))
            .is_some())
    }
    assert_eq!(a.db.lists.len(), 2);
    assert_eq!(a.queue, (0..99).map(|n| n % 3).collect::<Vec<_>>());
    assert_eq!(a.db.lists[0].ids, a.queue);
    let result = a
        .execute(&req(1, json!({"type":"search","id":4,"query":"prueba"})))
        .unwrap();
    assert_eq!(result["items"].as_array().unwrap().len(), 3);
    assert!(a
        .execute(&req(
            2,
            json!({"type":"playResult","id":5,"key":result["items"][0]["key"]})
        ))
        .is_none());
    for bad in [
        "file:///C:/a.mp3",
        "http://localhost/a",
        "https://youtube.com.evil.net/watch?v=00000000001",
        "https://www.youtube.com@10.0.0.1/watch?v=00000000001",
    ] {
        let mut d = list(3);
        d["tracks"][2]["id"] = bad.into();
        assert!(a
            .execute(&req(1, json!({"type":"enqueue","id":6,"data":d})))
            .is_none());
    }
    assert_eq!(a.queue.len(), 99);
    assert!(actions::playlist(&list(1001)).is_none());
}
#[test]
fn lan_and_expiry() {
    let ip = Ipv4Addr::new(192, 168, 1, 1);
    let m = Ipv4Addr::new(255, 255, 255, 0);
    assert!(server::local(ip, Ipv4Addr::new(192, 168, 1, 34), m));
    assert!(!server::local(ip, Ipv4Addr::new(192, 168, 2, 34), m));
    let mut h = Shared {
        config: Config {
            ip: Some(ip),
            ..Default::default()
        },
        active: Default::default(),
        pending: None,
        qr: None,
        state: String::new(),
        path: PathBuf::new(),
    };
    let old: Value = serde_json::from_str(&make_qr(&mut h)).unwrap();
    let v: Value = serde_json::from_str(&make_qr(&mut h)).unwrap();
    assert!(!h.claim(&hash(old["token"].as_str().unwrap().as_bytes())));
    assert_eq!(old["sha256"], v["sha256"]);
    assert_eq!(v["sha256"], hash(&h.config.cert));
    let token = v["token"].as_str().unwrap();
    assert_eq!(B64.decode(token).unwrap().len(), 32);
    let key = hash(token.as_bytes());
    assert!(!h.claim("invalid"));
    assert!(h.claim(&key));
    assert!(!h.claim(&key));
    h.qr = Some((key.clone(), Instant::now()));
    assert!(!h.claim(&key));
}
#[test]
#[ignore = "Requires the JVM peer and an isolated audio output"]
fn android_peer() {
    let dir = PathBuf::from(std::env::var_os("NEXTBOX_TEST_DIR").unwrap());
    let ctx = Context::default();
    let mut a = App::new(&ctx, None, vec![]);
    let mut wav = b"RIFF".to_vec();
    let len = 16000u32 * 60;
    wav.extend((len + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(8000u32.to_le_bytes());
    wav.extend(16000u32.to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(len.to_le_bytes());
    wav.resize(len as usize + 44, 0);
    let file = dir.join("silencio.wav");
    std::fs::write(&file, wav).unwrap();
    a.db.tracks.push(Track {
        path: file,
        title: "Prueba local".into(),
        artist: "Nextbox".into(),
        album: "".into(),
        seconds: 60,
    });
    let ip = std::env::var("TEST_LAN")
        .unwrap_or("127.0.0.1".into())
        .parse()
        .unwrap();
    let l = Link::start(
        ip,
        Ipv4Addr::new(255, 255, 255, 0),
        Config::default(),
        dir.join("vault"),
        ctx.clone(),
    )
    .unwrap();
    let hub = l.hub.clone();
    let qr = make_qr(&mut hub.lock().unwrap());
    let code = qrcode::QrCode::new(qr.as_bytes()).unwrap();
    let w = code.width() as u32;
    let img = image::GrayImage::from_fn((w + 8) * 5, (w + 8) * 5, |x, y| {
        image::Luma([
            if (20..(w + 4) * 5).contains(&x)
                && (20..(w + 4) * 5).contains(&y)
                && code[((x / 5 - 4) as usize, (y / 5 - 4) as usize)] == qrcode::Color::Dark
            {
                0
            } else {
                255
            },
        ])
    });
    img.save(dir.join("qr.png")).unwrap();
    a.connect.link = Some(l);
    let start = Instant::now();
    let mut offline = false;
    let mut played = false;
    while start.elapsed().as_secs() < 55 {
        if let Some(p) = &hub.lock().unwrap().pending {
            let _ = p.accept.send(true);
        }
        a.now = a.engine.status();
        a.remote_poll(&ctx);
        played |= a.now.playing;
        if played && a.now.playing && !a.connect.online {
            offline = true;
        }
        if a.db.volume() == 0.37 && a.now.playing && a.db.lists.len() == 1 {
            a.db.volumes[0] = 0.48;
            a.adjust();
        }
        if dir.join("done").exists() {
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }
    assert!(dir.join("done").exists());
    assert!(offline);
    assert!(a.now.playing);
    assert_eq!(a.queue.len(), 100);
    assert_eq!(a.db.lists.len(), 1);
    assert!(hub.lock().unwrap().config.peers.is_empty());
}

#[test]
fn identity_survives_network_changes_and_restart() {
    let a = Ipv4Addr::new(192, 168, 1, 22);
    let b = Ipv4Addr::new(192, 168, 1, 35);
    let mut c = Config::default();
    c.select_ip(a).unwrap();
    c.peers.push("paired".into());
    let key = c.key.clone();
    let cert = c.cert.clone();
    c.select_ip(b).unwrap();
    assert_ne!(cert, c.cert);
    let mut c: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    c.select_ip(a).unwrap();
    assert_eq!(cert, c.cert);
    assert_eq!(key, c.key);
    assert_eq!(c.peers, ["paired"]);
}
