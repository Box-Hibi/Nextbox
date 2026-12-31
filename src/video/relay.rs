// Media Foundation needs a seekable URL but does not inherit the request
// headers of the selected representation. Serve that one resource only.
use super::*;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
pub(super) struct Relay {
    pub url: String,
    closed: Stop,
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
    }
}
impl Relay {
    pub fn start(link: stream::MediaLink, stop: Stop) -> io::Result<Self> {
        #[cfg(not(test))]
        if !stream::permitted(&link.url) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let server = TcpListener::bind(("127.0.0.1", 0))?;
        let mut random = [0u8; 24];
        use ring::rand::SecureRandom;
        ring::rand::SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| io::Error::other("random"))?;
        let path = format!(
            "/{}.mp4",
            random
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let url = format!("http://{}{path}", server.local_addr()?);
        server.set_nonblocking(true)?;
        let agent = ureq::AgentBuilder::new()
            .tls_connector(Arc::new(
                native_tls::TlsConnector::new().map_err(|_| io::Error::other("tls"))?,
            ))
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(6))
            .try_proxy_from_env(!cfg!(test))
            .redirects(0)
            .build();
        let closed = Arc::new(AtomicBool::new(false));
        let end = closed.clone();
        thread::spawn(move || {
            let slots = Arc::new(());
            while !stop.load(Ordering::Acquire) && !end.load(Ordering::Acquire) {
                match server.accept() {
                    Ok((mut socket, _)) => {
                        if Arc::strong_count(&slots) > 4 {
                            continue;
                        }
                        let guard = slots.clone();
                        let (agent, link, path, stop, end) = (
                            agent.clone(),
                            link.clone(),
                            path.clone(),
                            stop.clone(),
                            end.clone(),
                        );
                        thread::spawn(move || {
                            let _guard = guard;
                            let _ = socket.set_read_timeout(Some(Duration::from_secs(3)));
                            let _ = socket.set_write_timeout(Some(Duration::from_secs(4)));
                            let _ = serve(&mut socket, &path, &link, &agent, || {
                                stop.load(Ordering::Acquire) || end.load(Ordering::Acquire)
                            });
                        });
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(24))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self { url, closed })
    }
}
fn serve(
    socket: &mut TcpStream,
    path: &str,
    link: &stream::MediaLink,
    agent: &ureq::Agent,
    cancel: impl Fn() -> bool,
) -> io::Result<()> {
    let mut input = BufReader::new((&*socket).take(16384));
    let mut first = String::new();
    input.read_line(&mut first)?;
    let mut words = first.split_whitespace();
    let method = words.next().unwrap_or_default();
    if !matches!(method, "HEAD" | "GET") || words.next() != Some(path) {
        return socket.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    let mut range = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("range") {
                let Some((start, finish)) = v
                    .trim()
                    .strip_prefix("bytes=")
                    .and_then(|v| v.split_once('-'))
                else {
                    return Ok(());
                };
                let Ok(lo) = start.parse::<u64>() else {
                    return Ok(());
                };
                if !finish.is_empty() && finish.parse::<u64>().ok().is_none_or(|hi| hi < lo) {
                    return Ok(());
                }
                range = Some(v.trim().to_owned());
            }
        }
    }
    if cancel() {
        return Ok(());
    }
    let mut req = link.get(agent);
    if method == "HEAD" {
        req = req.set("Range", "bytes=0-0")
    } else if let Some(bytes) = range {
        req = req.set("Range", &bytes);
    }
    let t = Instant::now();
    let resp = match req.call() {
        Ok(r)
            if matches!(r.status(), 200 | 206)
                && (stream::permitted(r.get_url()) || cfg!(test) && r.get_url() == link.url) =>
        {
            r
        }
        other => {
            let detail = match other {
                Err(ureq::Error::Status(403, _)) => "403",
                Err(ureq::Error::Status(429, _)) => "429",
                _ => "http",
            };
            audio_cache::log("video_http", t, detail);
            return socket.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    };
    let invalid = || io::Error::other("invalid video range");
    let length = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .ok_or_else(invalid)?;
    let (lo, hi, total) = if resp.status() == 206 {
        let (lo, hi, total) = resp
            .header("Content-Range")
            .and_then(stream::range)
            .ok_or_else(invalid)?;
        if hi - lo + 1 != length {
            return Err(invalid());
        }
        (lo, hi, total)
    } else {
        (0, length - 1, length)
    };
    if method == "HEAD" || resp.status() == 200 {
        write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n")?;
    } else {
        write!(socket,"HTTP/1.1 206 Partial Content\r\nContent-Length: {length}\r\nContent-Range: bytes {lo}-{hi}/{total}\r\n")?;
    }
    socket.write_all(b"Content-Type: video/mp4\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?;
    if method == "HEAD" {
        return Ok(());
    }
    let mut input = resp.into_reader().take(length);
    let mut buf = [0u8; 32768];
    while !cancel() {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        socket.write_all(&buf[..n])?;
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn relay_ranges_are_scoped() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let link = stream::MediaLink::new(
        format!("http://{}/test", listener.local_addr().unwrap()),
        &serde_json::json!({"user-agent":"test-video"}),
    );
    let worker = thread::spawn(move || {
        for (lo, hi) in [(0, 0), (2, 5)] {
            let (mut client, _) = listener.accept().unwrap();
            let headers = BufReader::new(&client)
                .lines()
                .map_while(Result::ok)
                .take_while(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .to_ascii_lowercase();
            assert!(headers.contains(&format!("range: bytes={lo}-{hi}")));
            assert!(headers.contains("user-agent: test-video"));
            write!(client,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {lo}-{hi}/7\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",hi-lo+1,&"abcdefg"[lo..=hi]).unwrap();
        }
    });
    let relay = Relay::start(link, Stop::default()).unwrap();
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .timeout(Duration::from_secs(5))
        .build();
    assert!(matches!(
        agent.get(&(relay.url.clone() + "x")).call(),
        Err(ureq::Error::Status(404, _))
    ));
    assert_eq!(
        agent
            .head(&relay.url)
            .call()
            .unwrap()
            .header("Content-Length"),
        Some("7")
    );
    assert_eq!(
        agent
            .get(&relay.url)
            .set("Range", "bytes=2-5")
            .call()
            .unwrap()
            .into_string()
            .unwrap(),
        "cdef"
    );
    worker.join().unwrap();
}

#[cfg(all(test, windows))]
#[test]
fn decode_http_mp4() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let link = stream::MediaLink::new(
        format!("http://{}/test", listener.local_addr().unwrap()),
        &serde_json::Value::Null,
    );
    let stop = Stop::default();
    let done = stop.clone();
    thread::spawn(move || {
        let data = include_bytes!("../../fixtures/silence.mp4");
        let size = data.len();
        let t = Instant::now();
        while !done.load(Ordering::Acquire) && t.elapsed() < Duration::from_secs(30) {
            let Ok((mut client, _)) = listener.accept() else {
                thread::sleep(Duration::from_millis(10));
                continue;
            };
            client
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let bounds = BufReader::new(&client)
                .lines()
                .map_while(Result::ok)
                .take_while(|x| !x.is_empty())
                .find_map(|line| {
                    let line = line.to_ascii_lowercase();
                    let (lo, hi) = line.strip_prefix("range: bytes=")?.split_once('-')?;
                    Some((
                        lo.parse::<usize>().ok()?,
                        hi.parse::<usize>().unwrap_or(size - 1).min(size - 1),
                    ))
                });
            let (lo, hi) = bounds.unwrap_or((0, size - 1));
            if lo > hi {
                let _=write!(client,"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            let status = if bounds.is_some() {
                format!("206 Partial Content\r\nContent-Range: bytes {lo}-{hi}/{size}")
            } else {
                "200 OK".into()
            };
            let _=write!(client,"HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: video/mp4\r\nConnection: close\r\n\r\n",hi-lo+1);
            let _ = client.write_all(&data[lo..=hi]);
        }
    });
    let relay = Relay::start(link, stop.clone()).unwrap();
    let (mut reader, pic) = open_at(std::path::Path::new(&relay.url), 0.).unwrap();
    assert_eq!(pic.size, [96, 64]);
    assert!(reader.frame(0.6).unwrap().is_some());
    drop(reader);
    stop.store(true, Ordering::Release);
}
