use super::*;
use server::{Result as Net, Session, Socket};
use std::io::ErrorKind;
use tungstenite::Message;

fn send(ws: &mut Socket, v: &Value) -> Net<()> {
    let text = v.to_string();
    if text.len() > 2_097_152 {
        return Err("response".into());
    }
    ws.send(Message::Text(text.into()))?;
    Ok(())
}
fn denied(ws: &mut Socket, code: &str) -> Net<()> {
    let _ = send(ws, &json!({"version":2,"type":"error","code":code}));
    server::deny(ws)
}
fn authenticate(
    m: &Value,
    s: &Session,
    peer: Ipv4Addr,
    challenge: &str,
) -> Result<(String, Value), &'static str> {
    if m["version"] != 2 {
        return Err("VERSION");
    }
    let mut ready = json!({"version":2,"type":"ready","name":machine()});
    let mut h = s.hub.lock().unwrap();
    let key = match m["type"].as_str() {
        Some("pair") => {
            if h.pending.is_some() || h.config.peers.len() >= 12 {
                return Err("BUSY");
            }
            let name = h
                .window
                .as_mut()
                .ok_or("CODE_EXPIRED")?
                .consume(m, challenge)
                .ok_or("AUTH_FAILED")?;
            h.window = None;
            h.qr = None;
            let (tx, rx) = mpsc::channel();
            let until = Instant::now() + Duration::from_secs(35);
            let start = std::time::SystemTime::now();
            h.pending = Some(Pending {
                name: name.clone(),
                serial: s.serial,
                from: peer,
                until,
                accept: tx,
            });
            drop(h);
            s.ctx.request_repaint();
            let allow = rx.recv_timeout(Duration::from_secs(35)) == Ok(true);
            h = s.hub.lock().unwrap();
            if h.pending.as_ref().map(|p| p.serial) != Some(s.serial) {
                return Err("DENIED");
            }
            h.pending = None;
            if !allow
                || s.stop.load(Relaxed)
                || Instant::now() >= until
                || !start.elapsed().is_ok_and(|d| d.as_secs() < 35)
            {
                return Err("DENIED");
            }
            let token = secret();
            let k = hash(token.as_bytes());
            h.config.names.insert(k.clone(), name);
            h.config.peers.push(k.clone());
            if !h.config.save(&h.path) {
                h.config.peers.pop();
                h.config.names.remove(&k);
                return Err("STORAGE");
            }
            ready["token"] = token.into();
            k
        }
        Some("resume") => {
            let token = m["token"]
                .as_str()
                .filter(|t| t.len() == 43)
                .ok_or("AUTH_FAILED")?;
            let k = hash(token.as_bytes());
            if !h.config.names.contains_key(&k) || !h.config.peers.contains(&k) {
                return Err("AUTH_FAILED");
            }
            k
        }
        _ => return Err("AUTH_FAILED"),
    };
    if s.stop.load(Relaxed) {
        return Err("DENIED");
    }
    h.active.insert(key.clone(), s.serial);
    Ok((key, ready))
}
pub(super) fn dispatch(s: &Session, m: &Value) -> Result<Value, &'static str> {
    let catalog = if m["action"] == "search" {
        let q = m["payload"]["query"]
            .as_str()
            .filter(|q| !q.trim().is_empty() && q.len() <= 200 && !q.chars().any(char::is_control))
            .ok_or("BAD_REQUEST")?;
        Some(catalog::remote_search(q))
    } else {
        None
    };
    let (tx, rx) = mpsc::sync_channel(1);
    s.tx.try_send(Request {
        session: s.serial,
        msg: m.clone(),
        catalog,
        reply: tx,
        expires: Instant::now() + Duration::from_secs(12),
    })
    .map_err(|_| "BUSY")?;
    s.ctx.request_repaint();
    rx.recv_timeout(Duration::from_secs(13))
        .map_err(|_| "TIMEOUT")
}
pub(super) fn serve(ws: &mut Socket, peer: Ipv4Addr, s: &Session) -> Net<()> {
    let id = pairing::identity(&s.hub.lock().unwrap().config).ok_or("identity")?;
    let challenge = secret();
    send(
        ws,
        &json!({"version":2,"type":"challenge","challenge":challenge,"deviceId":id}),
    )?;
    let Message::Text(raw) = ws.read()? else {
        return denied(ws, "BAD_REQUEST");
    };
    if raw.len() > 2048 {
        return denied(ws, "BAD_REQUEST");
    }
    let m: Value = serde_json::from_str(&raw)?;
    let (key, ready) = match authenticate(&m, s, peer, &challenge) {
        Ok(v) => v,
        Err(code) => return denied(ws, code),
    };
    send(ws, &ready)?;
    s.ctx.request_repaint();
    ws.set_config(|cfg| {
        cfg.max_frame_size = Some(2_097_152);
        cfg.max_message_size = Some(2_097_152);
    });
    ws.get_mut()
        .sock
        .set_read_timeout(Some(Duration::from_millis(135)))?;
    let mut last = String::new();
    let mut replies = std::collections::VecDeque::<(String, Value)>::new();
    let mut files = files::Transfer::default();
    let mut seen = Instant::now();
    let mut ping = seen;
    let mut burst = (seen, 0);
    loop {
        let (event, offer) = {
            let mut h = s.hub.lock().unwrap();
            if s.stop.load(Relaxed) || !h.valid(s.serial) || seen.elapsed().as_secs() > 65 {
                drop(h);
                return denied(ws, "DISCONNECTED");
            }
            (
                (!h.event.is_empty() && last != h.event).then(|| h.event.clone()),
                h.offers.remove(&s.serial),
            )
        };
        if let Some(v) = offer {
            send(ws, &v)?;
        }
        if let Some(text) = event {
            ws.send(Message::Text(text.clone().into()))?;
            last = text;
        }
        if ping.elapsed().as_secs() >= 20 {
            ws.send(Message::Ping(Vec::new().into()))?;
            ping = Instant::now()
        }
        files.tick(s);
        let raw = match ws.read() {
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue
            }
            Ok(Message::Text(t)) => t,
            Ok(Message::Ping(_) | Message::Pong(_)) => {
                seen = Instant::now();
                ws.flush()?;
                continue;
            }
            Ok(Message::Close(_)) => {
                let _ = ws.flush();
                return Ok(());
            }
            Err(e) => return Err(e.into()),
            _ => return denied(ws, "BAD_REQUEST"),
        };
        seen = Instant::now();
        if burst.0.elapsed().as_secs() >= 1 {
            burst = (seen, 0)
        }
        burst.1 += 1;
        if burst.1 > 180 {
            return denied(ws, "RATE_LIMIT");
        }
        let Ok(m) = serde_json::from_str::<Value>(&raw) else {
            return denied(ws, "BAD_REQUEST");
        };
        let Some(id) = m["id"].as_str().filter(|i| !i.is_empty() && i.len() <= 64) else {
            return denied(ws, "BAD_REQUEST");
        };
        if let Some((_, r)) = replies.iter().find(|(k, _)| k == id) {
            send(ws, r)?;
            continue;
        }
        let action = m["action"].as_str().unwrap_or_default();
        if !s.hub.lock().unwrap().valid(s.serial) {
            return denied(ws, "DISCONNECTED");
        }
        let valid = m["version"] == 2 && m["type"] == "command" && m["payload"].is_object();
        let answer = if !valid {
            Err("BAD_REQUEST")
        } else {
            match action {
                "disconnect" => Ok(json!({})),
                "unlink" => {
                    if s.hub.lock().unwrap().revoke(&key) {
                        Ok(json!({}))
                    } else {
                        Err("STORAGE")
                    }
                }
                a if a.starts_with("file") => files.run(s, &key, a, &m["payload"]),
                a if a.starts_with('_') => Err("UNKNOWN_ACTION"),
                _ => dispatch(s, &m),
            }
        };
        if action != "unlink" && !s.hub.lock().unwrap().valid(s.serial) {
            return denied(ws, "DISCONNECTED");
        }
        let mut r = match answer {
            Err(code) => json!({"ok":false,"error":{"code":code}}),
            Ok(v) if v.get("ok").is_some() => v,
            Ok(v) => json!({"ok":true,"payload":v}),
        };
        r["version"] = json!(2);
        r["type"] = json!("response");
        r["id"] = json!(id);
        send(ws, &r)?;
        if valid && matches!(action, "disconnect" | "unlink") && r["ok"] == true {
            ws.close(None)?;
            return Ok(());
        }
        replies.push_back((id.to_owned(), r));
        if replies.len() > 16 {
            replies.pop_front();
        }
    }
}
