use super::*;
type R<T> = Result<T, &'static str>;
fn string(v: &Value, max: usize) -> R<&str> {
    v.as_str()
        .filter(|s| s.len() <= max && !s.chars().any(char::is_control))
        .ok_or("BAD_REQUEST")
}
fn index(v: &Value) -> R<usize> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("BAD_REQUEST")
}
fn page(p: &Value) -> R<(usize, usize)> {
    let start = if p.get("offset").is_some() {
        index(&p["offset"])?
    } else {
        0
    };
    let limit = if p.get("limit").is_some() {
        index(&p["limit"])?
    } else {
        100
    };
    if !(1..=100).contains(&limit) {
        return Err("BAD_REQUEST");
    }
    Ok((start, limit))
}
enum Row {
    Existing(Id),
    New(catalog::Song, u64),
}
impl App {
    fn describe(&self, i: Id) -> Value {
        let Some(t) = self.db.tracks.get(i) else {
            return Value::Null;
        };
        let s = self.db.remote.get(&i);
        let cover = s.map(|s| catalog::connected_art(&s.id,&s.art));
        json!({"source":if s.is_some(){"youtube"}else{"local"},"trackId":s.map_or_else(||i.to_string(),|s|s.id.clone()),
            "title":t.title.chars().take(180).collect::<String>(),"artist":t.artist.chars().take(140).collect::<String>(),"cover":cover,"durationMs":t.seconds.saturating_mul(1000)})
    }
    pub(super) fn state_v2(&self) -> Value {
        let n = &self.now;
        let mut track = n.id.map(|i| self.describe(i)).unwrap_or(Value::Null);
        #[cfg(windows)]
        if let Some(cover)=n.id.filter(|i|!self.db.remote.contains_key(i))
            .and_then(|i|self.cache.items.get(&i)).and_then(|a|a.shell.as_ref())
            .filter(|c|c.jpeg.len()<=256*1024){
            track["cover"]=json!(format!("data:image/jpeg;base64,{}",base64::engine::general_purpose::STANDARD.encode(&cover.jpeg)));
        }
        if let Some(name) = &n.live {
            track = json!({"source":"radio","title":name})
        }
        let duration = if n.duration > 0. {
            (n.duration * 1000.) as u64
        } else {
            track["durationMs"].as_u64().unwrap_or(0)
        };
        // Keep the playing song in the snapshot even after a long playlist advances.
        let start=n.id.map_or(0, |_|if n.index>=100 {n.index} else {0});
        #[cfg(windows)]
        let mut budget=96*1024usize;
        let q: Vec<_> = self
            .queue
            .iter()
            .skip(start)
            .take(100)
            .map(|&i| {
                let mut row=self.describe(i);
                #[cfg(windows)]
                if !self.db.remote.contains_key(&i) {
                    if let Some(pic)=self.thumbnails.items.get(&i).and_then(|a|a.shell.as_ref()).filter(|c|c.jpeg.len()<=budget.min(8192)){
                        budget-=pic.jpeg.len();
                        row["cover"]=json!(format!("data:image/jpeg;base64,{}",base64::engine::general_purpose::STANDARD.encode(&pic.jpeg)));
                    }
                }
                row
            })
            .collect();
        json!({"track":track,"playing":n.playing,"loading":n.loading,"positionMs":(n.pos*1000.) as u64,"durationMs":duration,
            "volume":if self.muted{0}else{(self.db.volume()*100.).round() as u32},"shuffle":self.connect.ordered.is_some(),"repeat":match self.repeat{Repeat::Off=>"off",Repeat::One=>"one",Repeat::All=>"all"},
            "queue":q,"queueCount":self.queue.len(),"queueOffset":start,"index":n.id.map(|_|n.index-start),"playbackError":n.error.is_some()})
    }
    fn parse_row(&self, v: &Value) -> R<Row> {
        let id = string(&v["trackId"], 32)?;
        if v["source"] == "local" {
            let i = id.parse::<usize>().map_err(|_| "BAD_REQUEST")?;
            if i >= self.db.tracks.len() || self.db.remote.contains_key(&i) {
                return Err("NOT_FOUND");
            }
            return Ok(Row::Existing(i));
        }
        if v["source"] != "youtube" || !catalog::valid_id(id) {
            return Err("UNSUPPORTED_TRACK");
        }
        let title = v
            .get("title")
            .map(|v| string(v, 720))
            .transpose()?
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        let artist = v
            .get("artist")
            .map(|v| string(v, 560))
            .transpose()?
            .unwrap_or("");
        let ms = v.get("durationMs").map(index).transpose()?.unwrap_or(0);
        if ms > 86400000 {
            return Err("BAD_REQUEST");
        }
        Ok(Row::New(
            catalog::Song {
                id: id.into(),
                name: title.into(),
                artist: artist.into(),
                channel: String::new(),
                art: catalog::connected_art(id,v["cover"].as_str().unwrap_or("")),
            },
            (ms as u64 + 500) / 1000,
        ))
    }
    fn rows(&mut self, p: &Value) -> R<Vec<Id>> {
        let rows = match p.get("tracks") {
            Some(t) => t
                .as_array()
                .filter(|a| (1..=1000).contains(&a.len()))
                .ok_or("LIMIT")?
                .as_slice(),
            None => std::slice::from_ref(p),
        };
        let valid = rows
            .iter()
            .map(|v| self.parse_row(v))
            .collect::<R<Vec<_>>>()?;
        let mut known: HashMap<_, _> = self
            .db
            .remote
            .iter()
            .map(|(&i, s)| (s.id.clone(), i))
            .collect();
        Ok(valid
            .into_iter()
            .map(|r| match r {
                Row::Existing(i) => i,
                Row::New(s, d) => {
                    let i = *known
                        .entry(s.id.clone())
                        .or_insert_with(|| self.db.register(&s));
                    if self.db.tracks[i].seconds == 0 {
                        self.db.tracks[i].seconds = d
                    }
                    i
                }
            })
            .collect())
    }
    pub(super) fn command_v2(&mut self, req: &Request) -> R<Value> {
        let action = req.msg["action"].as_str().ok_or("BAD_REQUEST")?;
        let p = &req.msg["payload"];
        match action {
            "getPlaybackState" => return Ok(self.state_v2()),
            "getPlaylists" => {
                let (offset, limit) = page(p)?;
                let lists=self.db.lists.iter().enumerate().skip(offset).take(limit).map(|(i,l)|json!({"playlistId":i,"name":l.name.chars().take(100).collect::<String>(),"count":l.ids.len()})).collect::<Vec<_>>();
                return Ok(json!({"playlists":lists,"total":self.db.lists.len(),"offset":offset}));
            }
            "getPlaylist" | "getQueue" | "getLibrary" => {
                let (offset, limit) = page(p)?;
                let list = if action == "getPlaylist" {
                    Some(
                        self.db
                            .lists
                            .get(index(&p["playlistId"])?)
                            .ok_or("NOT_FOUND")?,
                    )
                } else {
                    None
                };
                let ids = list.map_or(self.queue.as_slice(), |l| l.ids.as_slice());
                let lib = action == "getLibrary";
                let total = if lib { self.db.tracks.len() } else { ids.len() };
                let tracks = (offset..total)
                    .take(limit)
                    .map(|i| self.describe(if lib { i } else { ids[i] }))
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"tracks":tracks,"offset":offset,"total":total,"name":list.map(|l|&l.name)}),
                );
            }
            "_local" => {
                let Row::Existing(i) = self.parse_row(p)? else {
                    return Err("UNSUPPORTED_TRACK");
                };
                return Ok(json!({"path":self.db.tracks[i].path.to_str()}));
            }
            "search" => {
                let q = string(&p["query"], 200)?.to_lowercase();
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
                    .take(40)
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>();
                for s in req.catalog.iter().flatten().take(40) {
                    if ids.len() >= 40 {
                        break;
                    }
                    let i = self.db.register(s);
                    if !ids.contains(&i) {
                        ids.push(i)
                    }
                }
                return Ok(
                    json!({"tracks":ids.into_iter().map(|i|self.describe(i)).collect::<Vec<_>>()}),
                );
            }
            "play" | "pause" | "resume" | "next" | "previous" | "seek" | "setVolume"
                if action != "play" || p.get("trackId").is_none() =>
            {
                let ty = match action {
                    "resume" => "play",
                    "setVolume" => "volume",
                    a => a,
                };
                let mut msg =
                    json!({"type":ty,"id":1,"value":p["volume"],"positionMs":p["positionMs"]});
                if ty == "play" && self.now.id.is_none() && self.queue.is_empty() {
                    return Err("EMPTY_QUEUE");
                }
                if ty == "volume" && p["volume"].is_null() {
                    msg["value"] = p["value"].clone()
                }
                self.execute(&Request {
                    msg,
                    session: req.session,
                    expires: req.expires,
                    catalog: None,
                    reply: req.reply.clone(),
                })
                .ok_or("BAD_REQUEST")?;
            }
            "setShuffle" => {
                let enabled = p["enabled"].as_bool().ok_or("BAD_REQUEST")?;
                if self.connect.ordered.is_some() != enabled {
                    self.set_shuffle(enabled)
                }
            }
            "setRepeat" => {
                self.repeat = match p["mode"].as_str() {
                    Some("one") => Repeat::One,
                    Some("all") => Repeat::All,
                    Some("off") => Repeat::Off,
                    _ => return Err("BAD_REQUEST"),
                };
                self.engine.send(Command::Repeat(self.repeat))
            }
            "clearQueue" => {
                self.queue.clear();
                self.connect.ordered = None;
                self.more = Default::default();
                self.engine.send(Command::Clear);
            }
            "removeFromQueue" => {
                let i = index(&p["index"])?;
                if i >= self.queue.len() {
                    return Err("NOT_FOUND");
                }
                let current = self.now.id.is_some() && self.now.index == i;
                self.queue.remove(i);
                self.connect.ordered = None;
                if self.queue.is_empty() {
                    self.more = Default::default();
                    self.engine.send(Command::Clear)
                } else if current {
                    self.start_queue(i.min(self.queue.len() - 1))
                } else if let Some(id) = self.now.id {
                    self.sync_queue(id)
                }
            }
            "play" | "transferPlayback" | "playPlaylist" | "addToQueue" | "savePlaylist" => {
                let start = p.get("index").map(index).transpose()?.unwrap_or(0);
                let ms = p.get("positionMs").map(index).transpose()?.unwrap_or(0);
                if start >= p["tracks"].as_array().map_or(1, Vec::len) || ms > 86400000 {
                    return Err("BAD_REQUEST");
                }
                let name = p
                    .get("name")
                    .map(|v| string(v, 400))
                    .transpose()?
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or("Android");
                if action == "addToQueue"
                    && self.queue.len() + p["tracks"].as_array().map_or(1, Vec::len) > 10000
                {
                    return Err("LIMIT");
                }
                let ids = self.rows(p)?;
                let count = ids.len();
                match action {
                    "savePlaylist" => {
                        if !cfg!(test) && self.path.is_none() {
                            return Err("STORAGE");
                        }
                        let i = self
                            .db
                            .add_list(name)
                            .or_else(|| {
                                (2..=self.db.lists.len() + 2)
                                    .find_map(|n| self.db.add_list(&format!("{name} ({n})")))
                            })
                            .ok_or("STORAGE")?;
                        self.db.lists[i].ids = ids;
                        self.changed();
                        self.save_db();
                        if self.dirty.is_some() {
                            self.db.lists.pop();
                            self.db.list_order.remove(0);
                            return Err("STORAGE");
                        }
                        self.note("Playlist guardada desde Android");
                        return Ok(
                            json!({"playlistId":i,"count":count,"name":self.db.lists[i].name}),
                        );
                    }
                    "addToQueue" => {
                        if let Some(o) = &mut self.connect.ordered {
                            o.extend_from_slice(&ids)
                        }
                        self.queue.extend(ids);
                        if let Some(i) = self.now.id {
                            self.sync_queue(i)
                        }
                    }
                    _ => {
                        self.queue = ids;
                        if action == "transferPlayback" && ms > 0 {
                            self.more = Default::default();
                            self.connect.ordered = None;
                            self.engine.send(Command::Transfer(
                                self.queue.iter().map(|&i| (i, self.db.input(i))).collect(),
                                start,
                                ms as f32 / 1000.,
                            ));
                        } else {
                            self.start_queue(start)
                        }
                    }
                }
                self.changed();
                return Ok(json!({"count":count}));
            }
            _ => return Err("UNKNOWN_ACTION"),
        }
        Ok(json!({}))
    }
}
