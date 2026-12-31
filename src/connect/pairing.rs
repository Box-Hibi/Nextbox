// Only PAKE messages are exchanged before TLS. Never trust DNS-SD as an identity.
use super::*;
use ring::hmac;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::{
    io::{Read, Write},
    time::SystemTime,
};

pub(super) fn identity(c: &Config) -> Option<String> {
    let key = rcgen::KeyPair::try_from(c.key.as_slice()).ok()?;
    Some(hash(&key.public_key_der()))
}

pub(super) struct Window {
    pub code: String,
    pub until: Instant,
    wall: SystemTime,
    attempts: u8,
    tickets: HashMap<String, Ticket>,
}
struct Ticket {
    name: String,
    key: hmac::Key,
    transcript: String,
}
impl Window {
    pub fn new() -> Self {
        let rng = SystemRandom::new();
        let n = loop {
            let mut bytes = [0; 4];
            rng.fill(&mut bytes).expect("system RNG");
            let n = u32::from_be_bytes(bytes);
            if n < 4_294_000_000 {
                break n % 1_000_000;
            }
        };
        Self {
            code: format!("{n:06}"),
            until: Instant::now() + Duration::from_secs(60),
            wall: SystemTime::now(),
            attempts: 0,
            tickets: HashMap::new(),
        }
    }
    pub fn live(&self) -> bool {
        Instant::now() < self.until
            && self
                .wall
                .elapsed()
                .is_ok_and(|d| d < Duration::from_secs(60))
    }
    fn exchange(&mut self, m: &Value, id: &str, pin: &str) -> Result<Value, &'static str> {
        if !self.live() {
            return Err("CODE_EXPIRED");
        }
        if self.attempts >= 5 {
            return Err("RATE_LIMIT");
        }
        let name = m["deviceName"]
            .as_str()
            .filter(|s| {
                !s.trim().is_empty()
                    && s.len() <= 96
                    && !s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            })
            .ok_or("BAD_REQUEST")?;
        let a = m["A"].as_str().ok_or("BAD_REQUEST")?;
        let raw = B64.decode(a).map_err(|_| "BAD_REQUEST")?;
        if raw.len() != 33 || raw[0] != b'A' {
            return Err("BAD_REQUEST");
        }
        self.attempts += 1;
        let (server, b) = Spake2::<Ed25519Group>::start_b(
            &Password::new(self.code.as_bytes()),
            &Identity::new(b"Nextbox Android v2"),
            &Identity::new(b"Nextbox Windows v2"),
        );
        let key = server.finish(&raw).map_err(|_| "AUTH_FAILED")?;
        let b = B64.encode(b);
        let ticket = secret();
        let transcript = format!(
            "NB2|{id}|{pin}|{ticket}|{}|{a}|{b}",
            B64.encode(name.as_bytes())
        );
        let key = hmac::Key::new(hmac::HMAC_SHA256, &key);
        let mac = B64.encode(hmac::sign(&key, format!("server|{transcript}").as_bytes()).as_ref());
        self.tickets.insert(
            ticket.clone(),
            Ticket {
                name: name.into(),
                key,
                transcript,
            },
        );
        Ok(
            json!({"version":2,"type":"pake","deviceId":id,"sha256":pin,"ticket":ticket,"B":b,"proof":mac}),
        )
    }
    pub fn consume(&mut self, m: &Value, challenge: &str) -> Option<String> {
        if !self.live() {
            return None;
        }
        let t = self.tickets.remove(m["ticket"].as_str()?)?;
        let proof = B64.decode(m["proof"].as_str()?).ok()?;
        hmac::verify(
            &t.key,
            format!("client|{}|{challenge}", t.transcript).as_bytes(),
            &proof,
        )
        .ok()?;
        Some(t.name)
    }
}
pub(super) fn bootstrap(mut sock: TcpStream, hub: &Hub) -> std::io::Result<()> {
    let begin = Instant::now();
    let mut line = Vec::new();
    for _ in 0..1024 {
        let mut b = [0];
        sock.read_exact(&mut b)?;
        if b[0] == b'\n' {
            break;
        }
        if begin.elapsed() > Duration::from_secs(4) {
            return Ok(());
        }
        line.push(b[0]);
    }
    let response = (|| {
        if line.len() >= 1024 {
            return Err("BAD_REQUEST");
        }
        let m: Value = serde_json::from_slice(line.strip_prefix(b"NB2 ").ok_or("BAD_REQUEST")?)
            .map_err(|_| "BAD_REQUEST")?;
        if m["version"] != 2 || m["type"] != "pake" {
            return Err("BAD_REQUEST");
        }
        let mut h = hub.lock().unwrap();
        let pin = hash(&h.config.cert);
        let id = identity(&h.config).ok_or("IDENTITY")?;
        h.window
            .as_mut()
            .ok_or("CODE_EXPIRED")?
            .exchange(&m, &id, &pin)
    })()
    .unwrap_or_else(|code| json!({"version":2,"type":"error","code":code}));
    writeln!(sock, "{response}")
}

#[test]
fn mutual_confirmation_replay_and_timeout() {
    let mut w = Window::new();
    assert_eq!(w.code.len(), 6);
    let (party, a) = Spake2::<Ed25519Group>::start_a(
        &Password::new(w.code.as_bytes()),
        &Identity::new(b"Nextbox Android v2"),
        &Identity::new(b"Nextbox Windows v2"),
    );
    let a = B64.encode(a);
    let req = json!({"deviceName":"Móvil","A":a});
    let out = w.exchange(&req, "pc", "cert").unwrap();
    let b = out["B"].as_str().unwrap();
    let k = party.finish(&B64.decode(b).unwrap()).unwrap();
    let key = hmac::Key::new(hmac::HMAC_SHA256, &k);
    let tr = format!(
        "NB2|pc|cert|{}|{}|{a}|{b}",
        out["ticket"].as_str().unwrap(),
        B64.encode("Móvil".as_bytes())
    );
    hmac::verify(
        &key,
        format!("server|{tr}").as_bytes(),
        &B64.decode(out["proof"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let proof = B64.encode(hmac::sign(&key, format!("client|{tr}|challenge").as_bytes()).as_ref());
    let pair = json!({"proof":proof,"ticket":out["ticket"]});
    assert_eq!(w.consume(&pair, "challenge").as_deref(), Some("Móvil"));
    assert!(w.consume(&pair, "challenge").is_none());
    w.attempts = 5;
    assert_eq!(w.exchange(&req, "pc", "cert").unwrap_err(), "RATE_LIMIT");
    w.until = Instant::now();
    assert_eq!(w.exchange(&req, "pc", "cert").unwrap_err(), "CODE_EXPIRED");
}
