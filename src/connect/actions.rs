use super::*;
use crate::catalog::Song;
use std::hash::{Hash, Hasher};
fn bounded(v: &Value, n: usize) -> Option<&str> {
    v.as_str()
        .filter(|s| s.chars().count() <= n && !s.chars().any(char::is_control))
}
fn track(v: &Value) -> Option<(Song, u64)> {
    if v["kind"] != "song" {
        return None;
    }
    let raw = bounded(&v["id"], 1500)?;
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.domain()?;
    let member = |s: &str| host == s || host.ends_with(&format!(".{s}"));
    let id = if member("youtube.com") && url.path() == "/watch" && v["source"] == "YouTube" {
        url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned()
    } else if member("youtu.be") && v["source"] == "YouTube" {
        url.path().strip_prefix('/')?.to_owned()
    } else if (member("soundcloud.com") && v["source"] == "SoundCloud"
        || member("bandcamp.com") && v["source"] == "Bandcamp")
        && url.path().split('/').filter(|s| !s.is_empty()).count() >= 2
    {
        String::new()
    } else {
        return None;
    };
    if !id.is_empty() && !catalog::valid_id(&id) || id.is_empty() && v["source"] == "YouTube" {
        return None;
    }
    let name = bounded(&v["title"], 180)?.trim().to_string();
    let artist = bounded(&v["artist"], 140)?.to_string();
    let secs = v["duration"].as_f64()?;
    if name.is_empty() || !(0. ..=86400.).contains(&secs) {
        return None;
    }
    Some((
        Song {
            art: catalog::connected_art(&id,v["cover"].as_str().unwrap_or("")),
            id,
            name,
            artist,
            channel: String::new(),
        },
        secs.round() as u64,
    ))
}
pub(crate) fn playlist(d: &Value) -> Option<(String, Vec<(Song, u64)>)> {
    let list = d["tracks"].as_array()?;
    if d["format"] != "nyx-playlist-1"
        || !(1..=1000).contains(&list.len())
        || d.to_string().len() > 500000
    {
        return None;
    }
    let name = bounded(&d["name"], 100)?.trim();
    Some((
        if name.is_empty() { "Android" } else { name }.into(),
        list.iter().map(track).collect::<Option<_>>()?,
    ))
}
fn cut(s: &str) -> String {
    s.chars().take(115).filter(|c| !c.is_control()).collect()
}
impl App {
    fn snapshot(&self) -> String {
        let now = &self.now;
        let t = now.id.and_then(|i| self.db.tracks.get(i));
        let cover = now
            .id
            .and_then(|i| self.db.remote.get(&i))
            .filter(|s| catalog::valid_id(&s.id))
            .map(|s| catalog::connected_art(&s.id,&s.art));
        let queue: Vec<_> = self
            .queue
            .iter()
            .skip(if now.id.is_some() { now.index + 1 } else { 0 })
            .take(100)
            .filter_map(|&i| self.db.tracks.get(i).map(|t|(i,t)))
            .map(|(i,t)| json!({"title":cut(&t.title),"artist":cut(&t.artist),
                "trackId":self.db.remote.get(&i).map(|s|&s.id)}))
            .collect();
        json!({"type":"state","title":now.live.as_deref().or(t.map(|t|t.title.as_str())).map(cut).unwrap_or_default(),"artist":t.map(|t|cut(&t.artist)).unwrap_or_default(),"cover":cover.unwrap_or_default(),"playing":now.playing,"positionMs":(now.pos*1000.)as u64,"durationMs":(now.duration*1000.)as u64,"volume":if self.muted{0}else{(self.db.volume()*100.).round()as u32},"shuffle":self.connect.ordered.is_some(),"repeat":self.repeat!=Repeat::Off,"queue":queue}).to_string()
    }
    pub(super) fn execute(&mut self, req: &Request) -> Option<Value> {
        let m = &req.msg;
        let id = m["id"].as_u64()?;
        let ty = m["type"].as_str()?;
        match ty {
            "play" if !self.now.playing && !self.now.loading => {
                if self.now.id.is_none() && !self.queue.is_empty() {
                    self.start_queue(0)
                } else {
                    self.toggle()
                }
            }
            "pause" if self.now.playing || self.now.loading => self.toggle(),
            "play" | "pause" => {}
            "next" | "previous" => {
                if self.queue.is_empty() {
                    return None;
                }
                self.engine.send(if ty == "next" {
                    Command::Next
                } else {
                    Command::Prev
                })
            }
            "seek" => {
                let pos = m["positionMs"].as_u64()? as f32 / 1000.;
                if self.now.duration <= 0. || pos > self.now.duration + 0.1 {
                    return None;
                }
                self.engine.send(Command::Seek(pos.min(self.now.duration)))
            }
            "volume" => {
                let v = m["value"].as_u64().filter(|&v| v <= 100)?;
                self.muted = false;
                self.db.volumes[0] = v as f32 / 100.;
                self.adjust()
            }
            "repeat" => {
                self.repeat = if m["enabled"].as_bool()? {
                    Repeat::All
                } else {
                    Repeat::Off
                };
                self.engine.send(Command::Repeat(self.repeat))
            }
            "shuffle" => {
                let enabled = m["enabled"].as_bool()?;
                if enabled != self.connect.ordered.is_some() {
                    self.set_shuffle(enabled)
                }
            }
            "search" => {
                let q = bounded(&m["query"], 150)?.trim().to_lowercase();
                if q.is_empty() {
                    return None;
                }
                let mut ids = self
                    .db
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        format!("{} {}", t.title, t.artist)
                            .to_lowercase()
                            .contains(&q)
                    })
                    .map(|(i, _)| i)
                    .take(40)
                    .collect::<Vec<_>>();
                for song in self
                    .online
                    .songs
                    .iter()
                    .filter(|s| {
                        format!("{} {}", s.name, s.artist)
                            .to_lowercase()
                            .contains(&q)
                    })
                    .take(40)
                {
                    let i = self.db.register(song);
                    if !ids.contains(&i) && ids.len() < 40 {
                        ids.push(i)
                    }
                }
                if ids.is_empty() && req.catalog.is_none() {
                    return Some(Value::Null);
                }
                if let Some(songs) = &req.catalog {
                    for song in songs {
                        if ids.len() < 40 {
                            let i = self.db.register(song);
                            if !ids.contains(&i) {
                                ids.push(i)
                            }
                        }
                    }
                }
                let mut items = vec![];
                let mut hits = vec![];
                for i in ids {
                    let t = self.db.tracks.get(i)?;
                    let key = secret();
                    items.push(json!({"key":key,"title":cut(&t.title),"artist":cut(&t.artist)}));
                    hits.push((key, i))
                }
                self.connect.results.insert(req.session, hits);
                return Some(json!({"type":"results","id":id,"items":items}));
            }
            "playResult" => {
                let key = m["key"].as_str()?;
                let i = self
                    .connect
                    .results
                    .get(&req.session)?
                    .iter()
                    .find(|(k, _)| k == key)?
                    .1;
                self.queue = vec![i];
                self.start_queue(0)
            }
            "playList" | "enqueue" | "saveList" => {
                let (name, rows) = playlist(&m["data"])?;
                if rows.iter().any(|(s, _)| !catalog::valid_id(&s.id)) {
                    return None;
                }
                let mut ids = Vec::with_capacity(rows.len());
                for (s, d) in rows {
                    let i = self.db.register(&s);
                    if self.db.tracks[i].seconds == 0 {
                        self.db.tracks[i].seconds = d;
                    }
                    ids.push(i)
                }
                match ty {
                    "playList" => {
                        self.queue = ids;
                        self.start_queue(0)
                    }
                    "enqueue" => {
                        if let Some(v) = &mut self.connect.ordered {
                            v.extend_from_slice(&ids)
                        }
                        self.queue.extend(ids);
                        if let Some(i) = self.now.id {
                            self.sync_queue(i)
                        }
                    }
                    _ => {
                        let i = self.db.add_list(&name).or_else(|| {
                            (2..=self.db.lists.len() + 2)
                                .find_map(|n| self.db.add_list(&format!("{name} ({n})")))
                        })?;
                        self.db.lists[i].ids = ids;
                        self.changed();
                        self.save_db();
                        if self.dirty.is_some() {
                            self.db.lists.pop();
                            self.db.list_order.remove(0);
                            return None;
                        }
                        self.note("Playlist guardada desde Android")
                    }
                }
                self.changed();
            }
            _ => return None,
        }
        Some(json!({"type":"ack","id":id}))
    }
    pub(crate) fn set_shuffle(&mut self, on: bool) {
        if on {
            self.connect.ordered = Some(self.queue.clone());
            let start = self
                .now
                .id
                .map_or(0, |_| self.now.index + 1)
                .min(self.queue.len());
            fastrand::shuffle(&mut self.queue[start..]);
        } else if let Some(order) = self.connect.ordered.take() {
            self.queue = order
        }
        if let Some(i) = self.now.id {
            self.sync_queue(i)
        }
    }
    pub(crate) fn remote_poll(&mut self, ctx: &Context) {
        self.connect.network_tick(ctx);
        let Some(l) = &self.connect.link else { return };
        let hub = l.hub.clone();
        {
            let h = hub.lock().unwrap();
            self.connect.online = !h.active.is_empty();
            self.connect.results.retain(|k, _| h.valid(*k));
        }
        if self.loading.is_none() {
            let path = hub.lock().unwrap().files.take();
            if let Some(path) = path {
                self.import(ctx, vec![path]);
            }
        }
        if !self.connect.online {
            self.connect.last = None;
        }
        self.connect
            .done
            .get_or_insert_with(|| mpsc::sync_channel(8));

        for _ in 0..12 {
            let Ok(req) = self
                .connect
                .done
                .as_ref()
                .unwrap()
                .1
                .try_recv()
                .or_else(|_| self.connect.link.as_ref().unwrap().rx.try_recv())
            else {
                break;
            };
            if req.expires < Instant::now() || !hub.lock().unwrap().valid(req.session) {
                continue;
            }
            if req.msg["version"] == 2 && req.msg["type"] == "command" {
                let result = match self.command_v2(&req) {
                    Ok(payload) => json!({"ok":true,"payload":payload}),
                    Err(code) => json!({"ok":false,"error":{"code":code}}),
                };
                let _ = req.reply.try_send(result);
                self.connect.last = None;
                continue;
            }
            if matches!(
                req.msg["type"].as_str(),
                Some("enqueue" | "saveList" | "playList")
            ) && req.catalog.is_none()
            {
                if let Some((_, mut rows)) = playlist(&req.msg["data"]) {
                    if rows.iter().any(|v| v.0.id.is_empty()) {
                        let tx = self.connect.done.as_ref().unwrap().0.clone();
                        let ctx = ctx.clone();
                        thread::spawn(move || {
                            let mut req = req;
                            let mut version = String::new();
                            let Ok(a) = catalog::agent() else { return };
                            for (i, (s, _)) in rows.iter_mut().enumerate() {
                                if req.expires < Instant::now() {
                                    return;
                                }
                                if s.id.is_empty() {
                                    let Some(found) =
                                        catalog::match_title(&a, &mut version, &s.name, &s.artist)
                                    else {
                                        return;
                                    };
                                    let t = &mut req.msg["data"]["tracks"][i];
                                    t["source"] = json!("YouTube");
                                    t["id"] = json!(format!(
                                        "https://www.youtube.com/watch?v={}",
                                        found.id
                                    ));
                                }
                            }
                            req.catalog = Some(vec![]);
                            let _ = tx.try_send(req);
                            ctx.request_repaint();
                        });
                        continue;
                    }
                }
            }
            let result = self
                .execute(&req)
                .unwrap_or_else(|| error(req.msg["id"].as_u64().unwrap_or_default()));
            if result.is_null() {
                let tx = self.connect.done.as_ref().unwrap().0.clone();
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let mut req = req;
                    req.catalog = Some(catalog::remote_search(
                        req.msg["query"].as_str().unwrap_or_default(),
                    ));
                    let _ = tx.try_send(req);
                    ctx.request_repaint();
                });
            } else {
                let _ = req.reply.try_send(result);
                self.connect.last = None;
            }
        }
        if !self.connect.online {
            return;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (
            self.now.generation,
            self.now.playing,
            self.now.index,
            self.db.volume().to_bits(),
            self.muted,
            self.repeat as u8,
            self.connect.ordered.is_some(),
            self.queue.len(),
            self.now.duration.to_bits(),
            if !self.now.playing {
                self.now.pos.to_bits()
            } else {
                0
            },
        )
            .hash(&mut hash);
        self.now.loading.hash(&mut hash);
        self.now.error.is_some().hash(&mut hash);
        self.queue.iter().take(100).for_each(|id|id.hash(&mut hash));
        self.queue
            .iter()
            .skip(self.now.index)
            .take(101)
            .for_each(|i| i.hash(&mut hash));
        let stamp = hash.finish();
        if self.connect.stamp != stamp
            || self
                .connect
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(985))
        {
            self.connect.stamp = stamp;
            self.connect.last = Some(Instant::now());
            let state = self.snapshot();
            let event=json!({"version":2,"type":"event","event":"playbackState","payload":self.state_v2()}).to_string();
            let mut h = hub.lock().unwrap();
            h.state = state;
            h.event = event;
        }
        if self.now.playing {
            ctx.request_repaint_after(Duration::from_millis(1000))
        }
    }
}
