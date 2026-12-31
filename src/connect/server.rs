use super::*;
use std::{io::ErrorKind, sync::atomic::AtomicUsize};
use tungstenite::{
    handshake::server::{ErrorResponse, Request as Http, Response},
    protocol::{frame::coding::CloseCode, CloseFrame, WebSocketConfig},
    Message,
};
pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub(super) type Socket =
    tungstenite::WebSocket<rustls::StreamOwned<rustls::ServerConnection, TcpStream>>;
fn endpoint(req: &Http, res: Response) -> std::result::Result<Response, ErrorResponse> {
    if (req.uri() != "/nextbox/v1" && req.uri() != "/nextbox/v2")
        || req.headers().contains_key("origin")
    {
        return Err(tungstenite::http::Response::builder()
            .status(403)
            .body(None)
            .unwrap());
    }
    Ok(res)
}
pub(super) fn local(a: Ipv4Addr, b: Ipv4Addr, m: Ipv4Addr) -> bool {
    b.is_private() && (a.to_bits() & m.to_bits()) == (b.to_bits() & m.to_bits())
}
impl Link {
    pub(super) fn start(
        ip: Ipv4Addr,
        mask: Ipv4Addr,
        mut config: Config,
        path: PathBuf,
        ctx: Context,
    ) -> Result<Self> {
        let listener = TcpListener::bind((ip, PORT))?;
        listener.set_nonblocking(true)?;
        config.select_ip(ip)?;
        let tls = Arc::new(
            rustls::ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(
                vec![config.cert.clone().into()],
                rustls::pki_types::PrivatePkcs8KeyDer::from(config.key.clone()).into(),
            )?,
        );
        config.enabled = true;
        if !config.save(&path) {
            return Err("vault".into());
        }
        let advert = discovery::advertise(ip, &pairing::identity(&config).ok_or("identity")?);
        let hub = Arc::new(Mutex::new(Shared {
            config,
            path,
            active: HashMap::new(),
            pending: None,
            qr: None,
            state: String::new(),
            event: String::new(),
            window: None,
            files: Default::default(),
            diagnostic: String::new(),
            offers: Default::default(),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::sync_channel(16);
        let link = Self {
            hub: hub.clone(),
            stop: stop.clone(),
            rx,
            address: ip,
            advert,
            mask,
        };
        thread::spawn(move || {
            let count = Arc::new(AtomicUsize::new(0));
            let mut serial = fastrand::u64(1..u64::MAX / 2);
            while !stop.load(Relaxed) {
                if let Ok((socket, addr)) = listener.accept() {
                    let std::net::IpAddr::V4(peer) = addr.ip() else {
                        continue;
                    };
                    if !(local(ip, peer, mask)
                        || peer.is_private() && hub.lock().unwrap().config.routed
                        || cfg!(test) && peer.is_loopback())
                        || count.load(Relaxed) >= 6
                    {
                        hub.lock().unwrap().diagnostic =
                            "Solicitud fuera de subred o límite de sesiones.".into();
                        thread::sleep(Duration::from_millis(30));
                        continue;
                    }
                    serial += 1;
                    let (tls, ctx, tx, hub, count, stop) = (
                        tls.clone(),
                        ctx.clone(),
                        tx.clone(),
                        hub.clone(),
                        count.clone(),
                        stop.clone(),
                    );
                    count.fetch_add(1, Relaxed);
                    thread::spawn(move || {
                        let result = serve(
                            socket,
                            tls,
                            peer,
                            &Session {
                                hub: hub.clone(),
                                serial,
                                ctx: ctx.clone(),
                                tx,
                                stop,
                            },
                        );
                        {
                            let mut h = hub.lock().unwrap();
                            if result.is_err() && !h.valid(serial) {
                                h.diagnostic="No se completó la conexión. Comprueba la IP, huella TLS, PIN y versión.".into();
                            }
                            h.active.retain(|_, s| *s != serial);
                            h.files.clear(serial);
                            h.offers.remove(&serial);
                        }
                        count.fetch_sub(1, Relaxed);
                        ctx.request_repaint();
                    });
                } else {
                    thread::sleep(Duration::from_millis(120));
                }
            }
        });
        Ok(link)
    }
}
pub(super) struct Session {
    pub(super) hub: Hub,
    pub(super) serial: u64,
    pub(super) ctx: Context,
    pub(super) tx: mpsc::SyncSender<Request>,
    pub(super) stop: Arc<AtomicBool>,
}
pub(super) fn deny(ws: &mut Socket) -> Result<()> {
    let _ = ws.close(Some(CloseFrame {
        code: CloseCode::Policy,
        reason: "denied".into(),
    }));
    Err("denied".into())
}
fn send(ws: &mut Socket, data: String) -> Result<()> {
    if data.len() > 128000 {
        return Err("large".into());
    }
    ws.send(Message::Text(data.into()))?;
    Ok(())
}
fn serve(
    sock: TcpStream,
    tls: Arc<rustls::ServerConfig>,
    peer: Ipv4Addr,
    s: &Session,
) -> Result<()> {
    // Accepted Winsock sockets inherit the listener mode. Handshakes are blocking
    // with bounded deadlines, including the first peek and multi-record TLS reads.
    sock.set_nonblocking(false)?;
    sock.set_nodelay(true)?;
    sock.set_read_timeout(Some(Duration::from_secs(5)))?;
    sock.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut prefix = [0];
    if sock.peek(&mut prefix)? == 1 && prefix[0] == b'N' {
        pairing::bootstrap(sock, &s.hub)?;
        return Ok(());
    }
    let stream = rustls::StreamOwned::new(rustls::ServerConnection::new(tls)?, sock);
    let mut opt = WebSocketConfig::default();
    opt.max_frame_size = Some(520000);
    opt.max_message_size = Some(520000);
    opt.read_buffer_size = 8192;
    opt.write_buffer_size = 8192;
    let mut second = false;
    let mut ws = tungstenite::accept_hdr_with_config(
        stream,
        |req: &Http, res: Response| {
            second = req.uri() == "/nextbox/v2";
            endpoint(req, res)
        },
        Some(opt),
    )
    .map_err(|err| {
        #[cfg(test)]
        eprintln!("server upgrade: {err}");
        let _ = &err;
        "upgrade"
    })?;
    if second {
        return v2::serve(&mut ws, peer, s);
    }
    let Message::Text(raw) = ws.read()? else {
        return deny(&mut ws);
    };
    let Ok(msg) = serde_json::from_str::<Value>(&raw) else {
        return deny(&mut ws);
    };
    let Some(token) = msg["token"].as_str().filter(|t| t.len() == 43) else {
        return deny(&mut ws);
    };
    let mut key = hash(token.as_bytes());
    let mut ready = json!({"type":"ready","name":machine()});
    if msg["type"] == "pair" {
        let (tx, rx) = mpsc::channel();
        {
            let mut h = s.hub.lock().unwrap();
            if h.pending.is_some() || h.config.peers.len() >= 12 || !h.claim(&key) {
                drop(h);
                return deny(&mut ws);
            }
            h.pending = Some(Pending {
                from: peer,
                name: "Android v1".into(),
                serial: s.serial,
                until: Instant::now() + Duration::from_secs(35),
                accept: tx,
            });
        }
        s.ctx.request_repaint();
        let allow = rx.recv_timeout(Duration::from_secs(35)) == Ok(true);
        let mut h = s.hub.lock().unwrap();
        if h.pending.as_ref().map(|p| p.serial) != Some(s.serial) {
            drop(h);
            return deny(&mut ws);
        }
        h.pending = None;
        if !allow || s.stop.load(Relaxed) {
            drop(h);
            return deny(&mut ws);
        }
        let credential = secret();
        key = hash(credential.as_bytes());
        h.config.peers.push(key.clone());
        if !h.config.save(&h.path) {
            h.config.peers.pop();
            drop(h);
            return deny(&mut ws);
        }
        ready["token"] = credential.into();
    } else if msg["type"] != "resume" {
        return deny(&mut ws);
    }
    {
        let mut h = s.hub.lock().unwrap();
        if h.config.names.contains_key(&key)
            || !h.config.peers.contains(&key)
            || s.stop.load(Relaxed)
            || h.active.contains_key(&key)
        {
            drop(h);
            return deny(&mut ws);
        }
        h.active.insert(key.clone(), s.serial);
    }
    send(&mut ws, ready.to_string())?;
    s.ctx.request_repaint();
    ws.get_mut()
        .sock
        .set_read_timeout(Some(Duration::from_millis(125)))?;
    let (mut last, mut sequence, mut force, mut seen) = (String::new(), 0, true, Instant::now());
    let mut replies = std::collections::VecDeque::<(u64, String)>::new();
    let mut pulse = Instant::now();
    let mut burst = (Instant::now(), 0);
    loop {
        if pulse.elapsed() >= Duration::from_secs(1) {
            s.ctx.request_repaint();
            pulse = Instant::now();
        }
        let state = {
            let h = s.hub.lock().unwrap();
            if !h.valid(s.serial) || s.stop.load(Relaxed) || seen.elapsed().as_secs() > 65 {
                drop(h);
                return deny(&mut ws);
            }
            if !h.state.is_empty() && (force || last != h.state) {
                Some(h.state.clone())
            } else {
                None
            }
        };
        if let Some(state) = state {
            send(&mut ws, state.clone())?;
            last = state;
            force = false;
        }
        let frame = match ws.read() {
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue
            }
            other => other?,
        };
        seen = Instant::now();
        if burst.0.elapsed().as_secs() > 0 {
            burst = (seen, 0)
        }
        burst.1 += 1;
        if burst.1 > 60 {
            return deny(&mut ws);
        }
        let raw = match frame {
            Message::Text(t) => t,
            Message::Ping(_) | Message::Pong(_) => {
                ws.flush()?;
                continue;
            }
            Message::Close(_) => {
                let _ = ws.flush();
                return Ok(());
            }
            _ => return deny(&mut ws),
        };
        let msg: Value = serde_json::from_str(&raw)?;
        if msg["version"] == 2 || msg["type"] == "command" {
            return deny(&mut ws);
        }
        if msg["type"] == "unlink" {
            s.hub.lock().unwrap().revoke(&key);
            return Ok(());
        }
        if msg["type"] == "state" {
            force = true;
            continue;
        }
        let id = msg["id"].as_u64().ok_or("id")?;
        if id <= sequence {
            let old = replies
                .iter()
                .find(|r| r.0 == id)
                .map(|r| r.1.clone())
                .unwrap_or_else(|| error(id).to_string());
            send(&mut ws, old)?;
            continue;
        }
        sequence = id;
        let (tx, rx) = mpsc::sync_channel(1);
        let request = Request {
            catalog: None,
            session: s.serial,
            msg,
            reply: tx,
            expires: Instant::now() + Duration::from_secs(13),
        };
        let answer = if s.tx.try_send(request).is_ok() {
            s.ctx.request_repaint();
            rx.recv_timeout(Duration::from_secs(14))
                .unwrap_or_else(|_| error(id))
        } else {
            error(id)
        };
        if !s.hub.lock().unwrap().valid(s.serial) {
            return deny(&mut ws);
        }
        let text = answer.to_string();
        send(&mut ws, text.clone())?;
        replies.push_back((id, text));
        if replies.len() > 16 {
            replies.pop_front();
        }
    }
}
