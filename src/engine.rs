// Playback and end-of-track transitions live outside the window event loop.
use crate::{
    equalizer::{Controls, Equalizer},
    library::Id,
};
use egui::Context;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use std::sync::atomic::Ordering::Relaxed;
use std::{
    fs::File,
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}
impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}
pub enum Input {
    Local(PathBuf),
    Online(String, bool),
}
pub enum Command {
    Prime,
    FastPlayback(bool),
    Tune(String, String),
    Start(Vec<(Id, Input)>, usize),
    Clear,
    Transfer(Vec<(Id, Input)>, usize, f32),
    Jump(usize),
    Reorder(Id, Vec<(Id, Input)>),
    Toggle,
    Sleep(Option<std::time::Instant>),
    Next,
    Prev,
    Seek(f32),
    Volume(f32),
    Repeat(Repeat),
}
#[derive(Clone, Default)]
pub struct Status {
    pub index: usize,
    pub live: Option<String>,
    pub id: Option<Id>,
    pub playing: bool,
    pub loading: bool,
    pub pos: f32,
    pub duration: f32,
    pub error: Option<String>,
    pub generation: u64,
}
pub struct Engine {
    pub eq: Arc<Controls>,
    tx: Sender<Command>,
    state: Arc<Mutex<Status>>,
}
impl Engine {
    pub fn new(ctx: Context, volume: f32, fast_playback: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(Status::default()));
        let output = state.clone();
        let eq = Arc::<Controls>::default();
        let controls = eq.clone();
        thread::spawn(move || {
            Player {
                eq: controls,
                fast_playback,
                volume,
                ..Default::default()
            }
            .run(rx, output, ctx)
        });
        Self { tx, state, eq }
    }
    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    pub fn status(&self) -> Status {
        self.state.lock().unwrap().clone()
    }
}
#[derive(Default)]
struct Player {
    eq: Arc<Controls>,
    fading: Option<(Sink, f32)>,
    preparing: Option<(usize, crate::stream::Pending)>,
    sleep: Option<std::time::Instant>,
    sink: Option<Sink>,
    pending: Option<crate::stream::Pending>,
    warm: Option<crate::stream::Warm>,
    warmed: Option<Id>,
    fast_playback: bool,
    resume: Option<f32>,
    recovery: Recovery,
    clock: Option<crate::stream::Clock>,
    requested: Option<std::time::Instant>,
    skip_overlap: bool,
    failed: Option<Arc<std::sync::atomic::AtomicBool>>,

    stream: Option<OutputStream>,
    queue: Vec<(Id, Input)>,
    index: usize,
    repeat: Repeat,
    volume: f32,
    status: Status,
}
fn fade_gains(time: f32, length: f32) -> (f32, f32) {
    let u = (time / length.max(0.001)).clamp(0., 1.);
    (u.sqrt(), (1. - u).sqrt())
}
#[test]
fn equal_power_fade() {
    assert_eq!(fade_gains(0., 4.), (0., 1.));
    assert_eq!(fade_gains(5., 4.), (1., 0.));
    let (a, b) = fade_gains(1., 4.);
    assert!((a * a + b * b - 1.).abs() < 0.001);
}
fn advance(at: usize, len: usize, repeat: Repeat, automatic: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if automatic && repeat == Repeat::One {
        Some(at)
    } else if at + 1 < len {
        Some(at + 1)
    } else if repeat == Repeat::All || !automatic {
        Some(0)
    } else {
        None
    }
}
// Retries share one time budget. A successful run of 30 seconds resets it.
#[derive(Default)]
struct Recovery {
    attempts: usize,
    deadline: Option<std::time::Instant>,
    stable_since: Option<std::time::Instant>,
}
impl Recovery {
    fn next(&mut self, now: std::time::Instant) -> Option<(Duration, std::time::Instant)> {
        if self.stable_since.take().is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_secs(30)) {
            *self = Self::default();
        }
        let deadline = *self.deadline.get_or_insert(now + Duration::from_secs(28));
        let wait = [0, 350, 1200].get(self.attempts).copied().map(Duration::from_millis)?;
        if now + wait >= deadline { return None; }
        self.attempts += 1;
        Some((wait, deadline))
    }
}
impl Player {
    fn play(&mut self, audio: impl Source + Send + 'static) -> Result<(), String> {
        #[cfg(test)]
        if std::env::var_os("NEXTBOX_TEST_DIR").is_some() {
            let (mixer, mut output) = rodio::mixer::mixer(1, 8000);
            let sink = Sink::connect_new(&mixer);
            sink.set_volume(self.volume);
            self.status.duration = audio.total_duration().unwrap_or_default().as_secs_f32();
            sink.append(Equalizer::new(audio, self.eq.clone()));
            thread::spawn(move || loop {
                for _ in 0..80 {
                    if output.next().is_none() {
                        return;
                    }
                }
                thread::sleep(Duration::from_millis(10));
            });
            self.sink = Some(sink);
            self.status.playing = true;
            return Ok(());
        }
        if self.stream.is_none() {
            self.stream = Some(
                OutputStreamBuilder::open_default_stream()
                    .map_err(|_| "No hay una salida de audio disponible.")?,
            );
        }
        let sink = Sink::connect_new(self.stream.as_ref().unwrap().mixer());
        sink.set_volume(if self.sink.is_none() && self.status.playing {
            0.
        } else {
            self.volume
        });
        self.status.duration = audio.total_duration().unwrap_or_default().as_secs_f32();
        sink.append(Equalizer::new(audio, self.eq.clone()));
        self.sink = Some(sink);
        self.status.playing = true;
        Ok(())
    }
    fn start(&mut self, index: usize) {
        let Some(&(id, _)) = self.queue.get(index) else {
            return;
        };
        self.cancel_fade();
        self.pending.take();
        self.failed.take();
        self.sink.take();
        self.index = index;
        self.warmed = None;
        self.resume = None;
        self.recovery = Recovery::default();
        self.clock = None;
        self.requested = None;
        self.skip_overlap = false;
        self.status = Status {
            id: Some(id),
            generation: self.status.generation + 1,
            ..Default::default()
        };
        match &self.queue[index].1 {
            Input::Local(path) => {
                self.warm.take();
                let result = File::open(path)
                    .map_err(|_| "Archivo inaccesible. Comprueba su ubicación.".to_string())
                    .and_then(|file| {
                        Decoder::try_from(file)
                            .map_err(|_| "No se pudo decodificar esta pista.".to_string())
                    })
                    .and_then(|audio| self.play(audio));
                if let Err(msg) = result {
                    self.status.error = Some(msg);
                    self.stream.take();
                }
            }
            Input::Online(id, eco) => {
                let (id, eco) = (id.clone(), *eco);
                if let Some(dec) = crate::downloads::existing(&id)
                    .and_then(|p| File::open(p).ok())
                    .and_then(|f| Decoder::try_from(f).ok())
                {
                    if self.play(dec).is_ok() {
                        self.warm = None;
                        return;
                    }
                }
                self.requested = Some(std::time::Instant::now());
                self.status.loading = true;
                self.pending = Some(crate::stream::Pending::start(id, eco, self.warm.take()));
            }
        }
    }
    fn poll_stream(&mut self) -> bool {
        let Some(result) = self.pending.as_ref().and_then(|s| s.poll()) else {
            return false;
        };
        self.pending.take();
        self.status.loading = false;
        let transient = matches!(&result, Err(e) if *e == crate::stream::OFFLINE || *e == crate::stream::UNAVAILABLE);
        if transient && self.recovery.attempts != 0 && self.reconnect() {
            return true;
        }
        let outcome = result.map_err(str::to_owned).and_then(|audio| {
            self.clock = Some(audio.clock.clone());
            self.failed = Some(audio.failed.clone());
            let start = std::time::Instant::now();
            self.play(audio)?;
            crate::audio_cache::log("salida", start, "ok");
            if let Some(at) = self.requested.take() { crate::motor::started(at); }
            if self.recovery.attempts > 0 {
                self.recovery.stable_since = Some(std::time::Instant::now());
            }
            if let Some(pos) = self.resume.take() {
                self.command(Command::Seek(pos));
            }
            Ok(())
        });
        if let Err(msg) = outcome {
            crate::motor::failure();
            self.requested = None;
            self.status.live = None;
            self.status.playing = false;
            self.status.error = Some(msg);
            self.stream.take();
        }
        true
    }
    fn cancel_fade(&mut self) {
        self.preparing = None;
        if self.fading.take().is_some() {
            if let Some(s) = &self.sink {
                s.set_volume(self.volume);
            }
        }
    }
    fn overlap(&mut self) -> bool {
        if let Some((tail, seconds)) = &self.fading {
            if let Some(s) = &self.sink {
                let (a, b) = fade_gains(s.get_pos().as_secs_f32(), *seconds);
                tail.set_volume(self.volume * b);
                s.set_volume(self.volume * a);
                if tail.empty() || b <= 0. {
                    self.cancel_fade();
                }
            }
            return false;
        }
        let span = (self.eq.fade.load(Relaxed) as f32).min(self.status.duration * 0.4);
        let left = self.status.duration - self.status.pos;
        if self.skip_overlap
            || span <= 0.
            || left > span
            || left < 0.12
            || !self.status.playing
            || self.repeat == Repeat::One
        {
            return false;
        }
        let Some(i) = advance(self.index, self.queue.len(), self.repeat, true) else {
            return false;
        };
        if i == self.index {
            return false;
        }
        let (id, input) = &self.queue[i];
        let id = *id;
        let path = match input {
            Input::Local(p) => Some(p.clone()),
            Input::Online(key, _) => crate::downloads::existing(key),
        };
        let Some(tail) = self.sink.take() else {
            return false;
        };
        let previous = self.status.clone();
        let local = path.is_some();
        let ok = if let Some(p) = path {
            File::open(p)
                .ok()
                .and_then(|f| Decoder::try_from(f).ok())
                .is_some_and(|dec| self.play(dec).is_ok())
        } else if let Input::Online(key, eco) = input {
            if self.preparing.is_none() {
                self.preparing = Some((
                    i,
                    crate::stream::Pending::start(key.clone(), *eco, self.warm.take()),
                ));
            }
            let prepared = self.preparing.as_ref().and_then(|(_, p)| p.poll());
            if matches!(prepared, Some(Err(_))) {
                self.preparing = None;
                self.skip_overlap = true;
            }
            if let Some(Ok(source)) = prepared {
                let clock = source.clock.clone();
                let failed = source.failed.clone();
                if self.play(source).is_ok() {
                    self.clock = Some(clock);
                    self.failed = Some(failed);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if !ok {
            self.sink = Some(tail);
            self.status = previous;
            return false;
        }
        self.sink.as_ref().unwrap().set_volume(0.);
        if local {
            self.clock = None;
            self.failed = None;
        }
        self.preparing = None;
        self.warmed = None;
        self.warm = None;
        self.index = i;
        self.recovery = Recovery::default();
        self.skip_overlap = false;
        self.fading = Some((tail, left));
        self.status.id = Some(id);
        self.status.generation += 1;
        self.status.pos = 0.;
        self.status.error = None;
        true
    }
    fn preflight(&mut self) {
        if self.status.live.is_some()
            || self.status.pos < 0.22
            || self.warmed.is_some()
            || !self.status.playing
        {
            return;
        }
        let Some(next) = advance(self.index, self.queue.len(), self.repeat, true) else { return };
        if next == self.index || self.preparing.is_some() { return; }
        if let Some((id, Input::Online(key, eco))) = self.queue.get(next)
        {
            self.warmed = Some(*id);
            if crate::audio_cache::existing(key).is_some()
                || crate::downloads::existing(key).is_some()
                || (!self.fast_playback && crate::stream::recent(key))
            {
                return;
            }
            self.warm = Some(crate::stream::Warm::new(key.clone(), *eco, self.fast_playback && !*eco));
        }
    }
    fn reconnect(&mut self) -> bool {
        let Some((_, Input::Online(key, eco))) = self.queue.get(self.index) else {
            return false;
        };
        let Some((delay, deadline)) = self.recovery.next(std::time::Instant::now()) else {
            return false;
        };
        let (key, eco) = (key.clone(), *eco);
        crate::stream::invalidate(&key);
        crate::motor::reconnect();
        self.cancel_fade();
        self.warm = None;
        self.warmed = None;
        self.skip_overlap = false;
        self.failed = None;
        self.sink = None;
        self.clock = None;
        self.requested = None;
        // Keep the generation, duration and index. No duplicate visit or artwork transition.
        if self.resume.is_none() && self.status.pos >= 0.2 {
            self.resume = Some(self.status.pos);
        }
        self.status.playing = false;
        self.status.loading = true;
        self.status.error = None;
        self.pending = Some(crate::stream::Pending::scheduled(key, eco, None, delay, Some(deadline)));
        true
    }
    fn step(&mut self, auto: bool) {
        if let Some(i) = advance(self.index, self.queue.len(), self.repeat, auto) {
            let prepared = self.preparing.take().filter(|(index, _)| *index == i);
            if let Some((_, p)) = prepared {
                self.sink.take();
                self.failed = None;
                self.index = i;
                self.pending = Some(p);
                self.warmed = None;
                self.recovery = Recovery::default();
                self.clock = None;
                self.resume = None;
                self.requested = None;
                self.skip_overlap = false;
                self.status = Status {
                    id: Some(self.queue[i].0),
                    generation: self.status.generation + 1,
                    loading: true,
                    ..Default::default()
                };
            } else {
                self.start(i)
            }
        } else {
            self.sink.take();
            self.stream.take();
            self.status.playing = false;
            self.status.pos = 0.;
        }
    }
    fn stop_station(&mut self) {
        self.pending = None;
        self.requested = None;
        self.clock = None;
        self.recovery = Recovery::default();
        self.sink = None;
        self.failed = None;
        self.stream = None;
        self.status = Status {
            generation: self.status.generation + 1,
            ..Default::default()
        };
    }
    fn command(&mut self, c: Command) {
        use Command::*;
        if matches!(c, Toggle | Seek(_) | Repeat(_) | Reorder(..)) {
            self.cancel_fade();
        }
        match c {
            FastPlayback(on) => {
                if self.fast_playback != on {
                    if on { crate::extractor_service::prime(); }
                    self.fast_playback = on;
                    self.warm = None;
                    self.warmed = None;
                }
            }
            Prime => crate::extractor_service::prime(),
            Tune(name, url) => {
                self.cancel_fade();
                self.stop_station();
                self.warm = None;
                self.resume = None;
                self.status.live = Some(name);
                self.status.loading = true;
                self.pending = Some(crate::stream::Pending::tune(url));
            }
            Toggle if self.status.live.is_some() => self.stop_station(),
            Clear => {
                self.cancel_fade();
                self.stop_station();
                self.queue.clear();
                self.index = 0;
                self.warm = None;
                self.warmed = None;
                self.resume = None;
            }
            Transfer(q, i, pos) => {
                self.queue = q;
                self.start(i);
                if self.pending.is_some() {
                    self.resume = Some(pos)
                } else {
                    self.command(Seek(pos))
                }
            }
            Start(q, i) => {
                self.queue = q;
                self.start(i);
            }
            Jump(i) => self.start(i),
            Reorder(id, q) => {
                if self.status.id == Some(id) {
                    if let Some(index) = (q.get(self.index).is_some_and(|x| x.0 == id))
                        .then_some(self.index)
                        .or_else(|| q.iter().position(|x| x.0 == id))
                    {
                        self.queue = q;
                        self.index = index;
                        self.warmed = None;
                        self.warm.take();
                    }
                }
            }
            Sleep(until) => self.sleep = until,
            Toggle => {
                if self.pending.take().is_some() {
                    self.status.loading = false;
                    self.requested = None;
                    self.resume = None;
                    self.status.error = Some("Carga cancelada.".into());
                } else if let Some(s) = &self.sink {
                    if s.is_paused() {
                        s.play()
                    } else {
                        s.pause()
                    }
                    self.status.playing = !s.is_paused();
                } else {
                    self.start(self.index)
                }
            }
            Next => self.step(false),
            Prev => {
                if !self.queue.is_empty() {
                    self.start(self.index.checked_sub(1).unwrap_or(self.queue.len() - 1))
                }
            }
            Seek(pos) => {
                if let Some(s) = &self.sink {
                    self.status.error = s
                        .try_seek(Duration::from_secs_f32(pos.max(0.)))
                        .err()
                        .map(|_| "Esta pista no permite cambiar la posición.".into());
                }
            }
            Volume(v) => {
                self.volume = v;
                if self.fading.is_some() {
                    self.overlap();
                    return;
                }
                if let Some(s) = &self.sink {
                    s.set_volume(v);
                }
            }
            Repeat(r) => {
                self.repeat = r;
                self.warm = None;
                self.warmed = None;
            },
        }
    }
    fn run(mut self, rx: Receiver<Command>, out: Arc<Mutex<Status>>, ctx: Context) {
        loop {
            let mut changed = true;
            if self.status.playing || self.pending.is_some() {
                match rx.recv_timeout(Duration::from_millis(if self.pending.is_some() {
                    15
                } else {
                    if self.fading.is_some() || self.preparing.is_some() { 24 } else { 50 }
                })) {
                    Ok(c) => self.command(c),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {
                        if self.pending.is_some() {
                            changed = self.poll_stream();
                        } else if self.sink.as_ref().is_some_and(Sink::empty) {
                            if self.status.live.is_some() {
                                self.stop_station();
                                self.status.error = Some("La emisora dejó de transmitir.".into());
                            } else if self
                                .failed
                                .as_ref()
                                .is_some_and(|f| f.load(std::sync::atomic::Ordering::Relaxed))
                            {
                                if !self.reconnect() {
                                    crate::motor::failure();
                                    self.status.error =
                                        Some("Se interrumpió la reproducción.".into());
                                    self.status.playing = false;
                                    self.sink.take();
                                    self.stream.take();
                                }
                            } else {
                                self.step(true)
                            }
                        } else {
                            self.preflight();
                            changed = self.status.live.is_none() && self.overlap()
                        }
                    }
                }
            } else if let Some(until) = self.sleep {
                match rx.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
                    Ok(c) => self.command(c),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            } else if let Ok(c) = rx.recv() {
                self.command(c)
            } else {
                break;
            }
            if self
                .sleep
                .is_some_and(|until| std::time::Instant::now() >= until)
            {
                self.cancel_fade();
                self.sleep = None;
                self.warm = None;
                self.warmed = None;
                if self.status.live.is_some() {
                    self.stop_station();
                }
                self.pending.take();
                self.status.loading = false;
                if let Some(sink) = &self.sink {
                    sink.pause();
                }
                self.status.playing = false;
                changed = true;
            }
            if let Some(s) = &self.sink {
                let raw = s.get_pos().as_secs_f32();
                self.status.pos = self.clock.as_ref().map_or(raw, |c| c.elapsed(raw));
            }
            self.status.index = self.index;
            *out.lock().unwrap() = self.status.clone();
            if changed {
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_and_repeat() {
        assert_eq!(advance(0, 2, Repeat::Off, true), Some(1));
        assert_eq!(advance(1, 2, Repeat::Off, true), None);
        assert_eq!(advance(1, 2, Repeat::All, true), Some(0));
        assert_eq!(advance(0, 2, Repeat::One, true), Some(0));
        assert_eq!(advance(0, 2, Repeat::One, false), Some(1));
        assert_eq!(advance(0, 0, Repeat::All, false), None);
    }
    #[test]
    fn missing_file_is_recoverable() {
        let mut p = Player::default();
        p.command(Command::Start(
            vec![(0, Input::Local(PathBuf::from("missing-file-for-test.wav")))],
            0,
        ));
        assert!(p.status.error.is_some() && !p.status.playing);
    }
}
#[test]
fn stop_radio_preserves_the_music_queue() {
    let mut player = Player::default();
    player.queue.push((4, Input::Local("demo.wav".into())));
    player.status.live = Some("Emisora".to_string());
    player.status.loading = true;
    player.command(Command::Toggle);
    assert!(player.status.live.is_none() && !player.status.loading);
    assert_eq!(player.queue[0].0, 4);
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use std::time::Instant;
    #[test]
    fn bounded_retry_and_reset() {
        let t = Instant::now();
        let mut plan = Recovery::default();
        for delay in [0,350,1200] {
            let (wait,deadline) = plan.next(t).unwrap();
            assert_eq!(wait, Duration::from_millis(delay));
            assert_eq!(deadline,t+Duration::from_secs(28));
        }
        assert!(plan.next(t).is_none());
        plan.stable_since = Some(t);
        assert_eq!(plan.next(t+Duration::from_secs(31)).unwrap().0,Duration::ZERO);
        assert!(plan.next(t+Duration::from_secs(70)).is_none());
    }
    #[test]
    fn reconnect_keeps_queue_and_clock_and_can_be_cancelled() {
        let mut player = Player::default();
        player.queue.push((4,Input::Online(String::new(),false)));
        player.status = Status { id:Some(4), pos:26.75, generation:7, playing:true, ..Default::default() };
        player.recovery.attempts = 1;
        assert!(player.reconnect());
        assert_eq!(player.status.generation,7);
        assert_eq!(player.status.id,Some(4));
        assert_eq!(player.resume,Some(26.75));
        assert!(player.status.loading && !player.status.playing);
        player.command(Command::Toggle);
        assert!(player.pending.is_none() && !player.status.loading && player.resume.is_none());
        assert_eq!(player.queue.len(),1);
    }
}
