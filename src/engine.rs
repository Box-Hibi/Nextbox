// Playback and end-of-track transitions live outside the window event loop.
use crate::library::Id;
use egui::Context;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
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
    Start(Vec<(Id, Input)>, usize),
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
    pub id: Option<Id>,
    pub playing: bool,
    pub loading: bool,
    pub pos: f32,
    pub duration: f32,
    pub error: Option<String>,
    pub generation: u64,
}
pub struct Engine {
    tx: Sender<Command>,
    state: Arc<Mutex<Status>>,
}
impl Engine {
    pub fn new(ctx: Context, volume: f32) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(Status::default()));
        let output = state.clone();
        thread::spawn(move || {
            Player {
                volume,
                ..Default::default()
            }
            .run(rx, output, ctx)
        });
        Self { tx, state }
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
    sleep: Option<std::time::Instant>,
    sink: Option<Sink>,
    pending: Option<crate::stream::Pending>,
    warm: Option<crate::stream::Warm>,
    warmed: Option<Id>,
    resume: Option<f32>,
    retried: bool,
    failed: Option<Arc<std::sync::atomic::AtomicBool>>,

    stream: Option<OutputStream>,
    queue: Vec<(Id, Input)>,
    index: usize,
    repeat: Repeat,
    volume: f32,
    status: Status,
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
impl Player {
    fn play(&mut self, audio: impl Source + Send + 'static) -> Result<(), String> {
        if self.stream.is_none() {
            self.stream = Some(
                OutputStreamBuilder::open_default_stream()
                    .map_err(|_| "No hay una salida de audio disponible.")?,
            );
        }
        let sink = Sink::connect_new(self.stream.as_ref().unwrap().mixer());
        sink.set_volume(self.volume);
        self.status.duration = audio.total_duration().unwrap_or_default().as_secs_f32();
        sink.append(audio);
        self.sink = Some(sink);
        self.status.playing = true;
        Ok(())
    }
    fn start(&mut self, index: usize) {
        let Some(&(id, _)) = self.queue.get(index) else {
            return;
        };
        self.pending.take();
        self.failed.take();
        self.sink.take();
        self.index = index;
        self.warmed = None;
        self.resume = None;
        self.retried = false;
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
                self.status.loading = true;
                self.pending = Some(crate::stream::Pending::start(
                    id.clone(),
                    *eco,
                    self.warm.take(),
                ));
            }
        }
    }
    fn poll_stream(&mut self) -> bool {
        let Some(result) = self.pending.as_ref().and_then(|s| s.poll()) else {
            return false;
        };
        self.pending.take();
        self.status.loading = false;
        let outcome = result.map_err(str::to_owned).and_then(|audio| {
            self.failed = Some(audio.failed.clone());
            self.play(audio)?;
            if let Some(pos) = self.resume.take() {
                self.command(Command::Seek(pos));
            }
            Ok(())
        });
        if let Err(msg) = outcome {
            self.status.error = Some(msg);
            self.stream.take();
        }
        true
    }
    fn preflight(&mut self) {
        if self.status.pos < 3. || self.warmed.is_some() || !self.status.playing {
            return;
        }
        if let Some((id, Input::Online(key, eco))) =
            advance(self.index, self.queue.len(), self.repeat, true).and_then(|n| self.queue.get(n))
        {
            self.warmed = Some(*id);
            self.warm = Some(crate::stream::Warm::new(key.clone(), *eco));
        }
    }
    fn reconnect(&mut self) -> bool {
        if self.retried || self.status.pos < 0.2 {
            return false;
        }
        let pos = self.status.pos;
        self.start(self.index);
        self.retried = true;
        self.resume = Some(pos);
        true
    }
    fn step(&mut self, auto: bool) {
        if let Some(i) = advance(self.index, self.queue.len(), self.repeat, auto) {
            self.start(i)
        } else {
            self.sink.take();
            self.stream.take();
            self.status.playing = false;
            self.status.pos = 0.;
        }
    }
    fn command(&mut self, c: Command) {
        use Command::*;
        match c {
            Start(q, i) => {
                self.queue = q;
                self.start(i);
            }
            Jump(i) => self.start(i),
            Reorder(id, q) => {
                if self.status.id == Some(id) {
                    if let Some(index) = q.iter().position(|x| x.0 == id) {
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
                    self.status.error =
                        Some("Carga cancelada. Pulsa reproducir para volver a intentar.".into());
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
                if let Some(s) = &self.sink {
                    s.set_volume(v);
                }
            }
            Repeat(r) => self.repeat = r,
        }
    }
    fn run(mut self, rx: Receiver<Command>, out: Arc<Mutex<Status>>, ctx: Context) {
        loop {
            let mut changed = true;
            if self.status.playing || self.pending.is_some() {
                match rx.recv_timeout(Duration::from_millis(40)) {
                    Ok(c) => self.command(c),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {
                        if self.pending.is_some() {
                            changed = self.poll_stream();
                        } else if self.sink.as_ref().is_some_and(Sink::empty) {
                            if self
                                .failed
                                .as_ref()
                                .is_some_and(|f| f.load(std::sync::atomic::Ordering::Relaxed))
                            {
                                if !self.reconnect() {
                                    self.status.error = Some(
                                    "Se interrumpió el audio. Pulsa reproducir para reintentar."
                                        .into(),
                                );
                                    self.status.playing = false;
                                    self.sink.take();
                                    self.stream.take();
                                }
                            } else {
                                self.step(true)
                            }
                        } else {
                            self.preflight();
                            changed = false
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
                self.sleep = None;
                self.pending.take();
                self.status.loading = false;
                if let Some(sink) = &self.sink {
                    sink.pause();
                }
                self.status.playing = false;
                changed = true;
            }
            if let Some(s) = &self.sink {
                self.status.pos = s.get_pos().as_secs_f32();
            }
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
