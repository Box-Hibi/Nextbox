use super::*;
use crate::catalog::Song;
use std::collections::HashSet;

#[derive(Default)]
pub struct Continuation {
    work: Option<(Id, usize, Receiver<Vec<Song>>)>,
    retry: Option<Instant>,
}
fn candidates(db: &Library, queue: &[Id], seed: Id, mut rows: Vec<Song>) -> Vec<Song> {
    let mut seen: HashSet<_> = queue
        .iter()
        .chain(db.history.iter().take(50))
        .filter_map(|i| db.remote.get(i).map(|s| s.id.clone()))
        .collect();
    let artist = &db.tracks[seed].artist;
    if db.affinity != 2 {
        let end = if db.affinity == 1 {
            rows.len()
        } else {
            rows.len().min(5)
        };
        rows[..end].sort_by_key(|s| !s.artist.eq_ignore_ascii_case(artist));
    }
    rows.into_iter()
        .filter(|s| catalog::valid_id(&s.id) && seen.insert(s.id.clone()))
        .take(20)
        .collect()
}
impl App {
    pub fn continue_music(&mut self, ctx: &Context) {
        let Some(id) = self.now.id else { return };
        if !self.db.infinite
            || self.repeat != Repeat::Off
            || self.now.live.is_some()
            || !self.now.playing
            || self.queue.get(self.now.index) != Some(&id)
            || self.queue.len() > self.now.index + 6
        {
            self.more.work = None;
            return;
        }
        let Some(song) = self.db.remote.get(&id) else {
            return;
        };
        if let Some((seed, style, rx)) = &self.more.work {
            if *seed != id || *style != self.db.affinity {
                self.more.work = None;
                return;
            }
            let rows = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Disconnected) => vec![],
                _ => return,
            };
            self.more.work = None;
            let rows = candidates(&self.db, &self.queue, id, rows);
            if rows.is_empty() {
                self.more.retry = Some(Instant::now() + Duration::from_secs(24));
                return;
            }
            let ids: Vec<_> = rows.iter().map(|s| self.db.register(s)).collect();
            if let Some(orig) = &mut self.connect.ordered {
                orig.extend_from_slice(&ids)
            }
            self.queue.extend(ids);
            self.sync_queue(id);
            return;
        }
        if self.more.retry.is_some_and(|t| t > Instant::now()) {
            return;
        }
        let seed = song.id.clone();
        let wake = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.more.work = Some((id, self.db.affinity, rx));
        thread::spawn(move || {
            let _ = tx.send(catalog::related(seed));
            wake.request_repaint();
        });
    }
}
#[test]
fn continuation_filters_history_and_queue() {
    let mut db = Library::default();
    let make = |i: usize| Song {
        id: format!("{i:011}"),
        name: i.to_string(),
        artist: if i % 2 == 0 { "Sol" } else { "Luna" }.into(),
        art: String::new(),
        channel: String::new(),
    };
    let seed = db.register(&make(0));
    let prev = db.register(&make(2));
    db.history.push(prev);
    db.affinity = 1;
    let batch = candidates(&db, &[seed], seed, (0..45).map(make).collect());
    assert_eq!(batch.len(), 20);
    assert_eq!(batch[0].name, "4");
    assert!(batch.iter().all(|x| x.artist == "Sol"));
}
