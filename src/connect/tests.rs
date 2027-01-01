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
        event: String::new(),
        window: None,
        files: Default::default(),
        diagnostic: String::new(),
        offers: Default::default(),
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

#[test]
fn two_way_playlists_large_atomic_and_private() {
    let ctx = Context::default();
    let dir = std::env::temp_dir().join(format!("nb2-{}", secret()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.json");
    let mut a = App::new(&ctx, Some(path.clone()), vec![]);
    let call = |action: &str, p: Value| {
        req(
            5,
            json!({"version":2,"type":"command","id":"req-001","action":action,"payload":p}),
        )
    };
    let mut p = json!({"name":"Móvil","tracks":(0..780).map(|i|json!({"source":"youtube","trackId":format!("{i:011}"),"title":format!("Fila {i}"),"artist":"Ejemplo","durationMs":5000})).collect::<Vec<_>>()});
    p["tracks"][0]["cover"]=json!("https://lh3.googleusercontent.com/picture");
    let mut bad = p.clone();
    bad["tracks"][779]["trackId"] = json!("../bad");
    assert!(a.command_v2(&call("savePlaylist", bad)).is_err());
    assert_eq!(a.db.tracks.len(), 0);
    assert_eq!(
        a.command_v2(&call("savePlaylist", p.clone())).unwrap()["count"],
        780
    );
    let fresh = Library::read(&path).unwrap();
    assert_eq!(fresh.lists[0].ids.len(), 780);
    let last = a
        .command_v2(&call("getPlaylist", json!({"playlistId":0,"offset":700})))
        .unwrap();
    assert_eq!(last["tracks"][79]["title"], "Fila 779");
    a.command_v2(&call("addToQueue", p.clone())).unwrap();
    assert_eq!(a.state_v2()["queueCount"], 780);
    assert_eq!(a.state_v2()["queue"][0]["cover"],"https://lh3.googleusercontent.com/picture");
    assert_eq!(a.state_v2()["queue"].as_array().unwrap().len(), 100);
    a.command_v2(&call("removeFromQueue", json!({"index":5})))
        .unwrap();
    assert_eq!(a.queue[5], 6);
    p["tracks"][0]["source"] = json!("local");
    assert!(a.command_v2(&call("addToQueue", p)).is_err());
    a.command_v2(&call("clearQueue", json!({}))).unwrap();
    assert!(a.queue.is_empty());
    drop(a);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pinned_wss_pair_resume_and_revoke() {
    use ring::hmac;
    use spake2::{Ed25519Group, Identity, Password, Spake2};
    use std::io::{Read, Write};
    use tungstenite::Message;
    let dir = std::env::temp_dir().join(format!("nb2-{}", secret()));
    let ctx = Context::default();
    let ip = Ipv4Addr::LOCALHOST;
    let link = Link::start(
        ip,
        Ipv4Addr::new(255, 0, 0, 0),
        Config::default(),
        dir.join("connect.dat"),
        ctx.clone(),
    )
    .unwrap();
    let hub = link.hub.clone();
    let w = pairing::Window::new();
    let (client, a) = Spake2::<Ed25519Group>::start_a(
        &Password::new(w.code.as_bytes()),
        &Identity::new(b"Nextbox Android v2"),
        &Identity::new(b"Nextbox Windows v2"),
    );
    let cert = {
        let mut h = hub.lock().unwrap();
        h.window = Some(w);
        h.config.cert.clone()
    };
    let a = B64.encode(a);
    let tcp = || {
        let s = TcpStream::connect((ip, PORT)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
        s
    };
    let mut p = tcp();
    writeln!(
        p,
        "NB2 {}",
        json!({"type":"pake","version":2,"deviceName":"Android","A":a})
    )
    .unwrap();
    let mut raw = String::new();
    p.read_to_string(&mut raw).unwrap();
    let v: Value = serde_json::from_str(&raw).unwrap();
    let b = v["B"].as_str().unwrap();
    let k = client.finish(&B64.decode(b).unwrap()).unwrap();
    let key = hmac::Key::new(hmac::HMAC_SHA256, &k);
    let tr = format!(
        "NB2|{}|{}|{}|{}|{a}|{b}",
        v["deviceId"].as_str().unwrap(),
        v["sha256"].as_str().unwrap(),
        v["ticket"].as_str().unwrap(),
        B64.encode(b"Android")
    );
    hmac::verify(
        &key,
        format!("server|{tr}").as_bytes(),
        &B64.decode(v["proof"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(hash(&cert), v["sha256"]);
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.into()).unwrap();
    let cfg = Arc::new(
        rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth(),
    );
    let open = || {
        let con = rustls::ClientConnection::new(
            cfg.clone(),
            rustls::pki_types::ServerName::IpAddress(ip.into()),
        )
        .unwrap();
        let stream = rustls::StreamOwned::new(con, tcp());
        tungstenite::client("wss://127.0.0.1:9473/nextbox/v2", stream)
            .map_err(|e| format!("client handshake: {e}"))
            .unwrap()
            .0
    };
    let mut ws = open();
    let ch: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    let proof = B64.encode(
        hmac::sign(
            &key,
            format!("client|{tr}|{}", ch["challenge"].as_str().unwrap()).as_bytes(),
        )
        .as_ref(),
    );
    let msg = |v: Value| Message::Text(v.to_string().into());
    ws.send(msg(
        json!({"version":2,"type":"pair","ticket":v["ticket"],"proof":proof}),
    ))
    .unwrap();
    let start = Instant::now();
    loop {
        if let Some(p) = &hub.lock().unwrap().pending {
            assert_eq!(p.name, "Android");
            p.accept.send(true).unwrap();
            break;
        }
        assert!(start.elapsed().as_secs() < 5);
        thread::sleep(Duration::from_millis(20))
    }
    let ready: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(ready["type"], "ready");
    // The control path must reach the app thread, and retransmitting the same
    // request must not enqueue another copy. No remote stream is played.
    let request=json!({"version":2,"id":"r1","type":"command","action":"addToQueue","payload":{"source":"youtube","trackId":"abcdefghijk","title":"Prueba","artist":"PC"}});
    ws.send(msg(request.clone())).unwrap();
    let req=link.rx.recv_timeout(Duration::from_secs(4)).unwrap();
    let mut app=App::new(&ctx,None,vec![]);
    let payload=app.command_v2(&req).unwrap();
    req.reply.send(json!({"ok":true,"payload":payload})).unwrap();
    let response=ws.read().unwrap();
    assert!(response.to_text().unwrap().contains("\"count\":1"));
    ws.send(msg(request)).unwrap();
    assert_eq!(ws.read().unwrap(),response);
    assert!(link.rx.try_recv().is_err());
    hub.lock().unwrap().event=json!({"version":2,"type":"event","event":"playbackState","payload":app.state_v2()}).to_string();
    let ev:Value=serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(ev["payload"]["queue"][0]["title"],"Prueba");
    hub.lock().unwrap().event.clear();

    let resume = json!({"version":2,"type":"resume","token":ready["token"]});
    let mut alt = open();
    alt.read().unwrap();
    alt.send(msg(resume.clone())).unwrap();
    assert!(alt.read().unwrap().to_text().unwrap().contains("ready"));
    alt.send(msg(
        json!({"version":2,"type":"command","id":"u","action":"unlink","payload":{}}),
    ))
    .unwrap();
    assert!(alt
        .read()
        .unwrap()
        .to_text()
        .unwrap()
        .contains("\"ok\":true"));
    let mut bad = open();
    bad.read().unwrap();
    bad.send(msg(resume)).unwrap();
    assert!(bad
        .read()
        .unwrap()
        .to_text()
        .unwrap()
        .contains("AUTH_FAILED"));
    // Same listener, a distinct v1 credential and original message shape.
    drop(alt);
    drop(ws);
    drop(bad);
    let legacy=secret();
    hub.lock().unwrap().config.peers.push(hash(legacy.as_bytes()));
    let con=rustls::ClientConnection::new(cfg.clone(),rustls::pki_types::ServerName::IpAddress(ip.into())).unwrap();
    let mut v1=tungstenite::client("wss://127.0.0.1:9473/nextbox/v1",rustls::StreamOwned::new(con,tcp())).map_err(|e|format!("{e}")).unwrap().0;
    v1.send(msg(json!({"type":"resume","token":legacy}))).unwrap();
    assert!(v1.read().unwrap().to_text().unwrap().contains("ready"));
    v1.send(msg(json!({"type":"unlink"}))).unwrap();
    let start=Instant::now();
    while !hub.lock().unwrap().config.peers.is_empty(){assert!(start.elapsed().as_secs()<4);thread::sleep(Duration::from_millis(30));}
    drop(link);
    let _ = std::fs::remove_dir_all(dir);
}
