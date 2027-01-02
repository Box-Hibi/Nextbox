use super::*;
use rodio::Source;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed},
    Arc,
};
pub const HZ: [f32; 9] = [32., 64., 125., 250., 500., 1000., 2000., 4000., 8000.];
#[derive(Default, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Settings {
    pub normalize: bool,
    pub on: bool,
    pub bands: [i32; 9],
    pub fade: u32,
}
#[derive(Default)]
pub struct Controls {
    gains: [AtomicI32; 9],
    levels: [AtomicU32; 9],
    normalize: AtomicBool,
    pub meters: AtomicBool,
    pub fade: AtomicU32,
}
impl Controls {
    pub fn set(&self, c: &Settings) {
        for (b, g) in self.gains.iter().zip(c.bands) {
            b.store(if c.on { g.clamp(-12, 12) } else { 0 }, Relaxed);
        }
        self.normalize.store(c.normalize,Relaxed);
        self.fade.store(c.fade.min(10), Relaxed);
    }
    pub fn level(&self, i: usize) -> f32 {
        f32::from_bits(self.levels[i].swap(0, Relaxed)).clamp(0., 1.)
    }
}
#[derive(Default, Clone, Copy)]
struct Filter {
    a: f32,
    b: f32,
    k: f32,
    mix: f32,
}
#[derive(Default, Clone, Copy)]
struct State {
    u: f32,
    v: f32,
}
impl Filter {
    fn new(hz: f32, db: i32, rate: u32) -> Self {
        if hz >= rate as f32 * 0.47 {
            return Self::default();
        }
        // State-variable filter with a peaking output. Tustin pre-warp, Q=1.4.
        let g = (std::f32::consts::PI * hz / rate as f32).tan();
        let gain = 10f32.powf(db as f32 / 40.);
        let k = 1. / (1.4 * gain);
        Self {
            a: 1. / (1. + g * (g + k)),
            b: g,
            k,
            mix: gain * gain - 1.,
        }
    }
    fn process(self, s: &mut State, x: f32) -> f32 {
        let v1 = (s.u + self.b * (x - s.v)) * self.a;
        let v2 = s.v + self.b * v1;
        s.u = 2. * v1 - s.u;
        s.v = 2. * v2 - s.v;
        self.k * v1
    }
}
pub struct Equalizer<T> {
    inner: T,
    ctrl: Arc<Controls>,
    filters: [Filter; 9],
    states: Vec<[State; 9]>,
    gains: [i32; 9],
    rate: u32,
    channel: usize,
    frames: u32,
    peaks: [f32; 9],
    gain: f32,
    level:f32,
    power:f32,
    normalize:bool,
    monitor: bool,
    bypass: bool,
}
impl<T: Source> Equalizer<T> {
    pub fn new(inner: T, ctrl: Arc<Controls>) -> Self {
        let channels = inner.channels();
        Self {
            inner,
            ctrl,
            filters: Default::default(),
            states: vec![[State::default(); 9]; channels as usize],
            gains: [0; 9],
            rate: 0,
            channel: 0,
            frames: 0,
            peaks: [0.; 9],
            gain: 1.,
            level:1.,power:0.,normalize:false,
            monitor: false,
            bypass: true,
        }
    }
    fn sync(&mut self) {
        self.normalize=self.ctrl.normalize.load(Relaxed);
        self.monitor = self.ctrl.meters.load(Relaxed);
        let rate = self.inner.sample_rate();
        let gains = std::array::from_fn(|i| self.ctrl.gains[i].load(Relaxed));
        if self.rate != rate || gains != self.gains {
            self.rate = rate;
            self.gains = gains;
            self.filters = std::array::from_fn(|i| Filter::new(HZ[i], gains[i], rate));
            self.gain = 10f32.powf(-(*gains.iter().max().unwrap()).max(0) as f32 / 20.);
        }
        let bypass = !self.monitor && gains == [0; 9];
        if self.bypass != bypass {
            self.states.fill(Default::default());
        }
        self.bypass = bypass;
        for (peak, value) in self.peaks.iter_mut().zip(&self.ctrl.levels) {
            if self.monitor {
                value.fetch_max(peak.to_bits(), Relaxed);
            }
            *peak = 0.;
        }
    }
}
impl<T: Source> Iterator for Equalizer<T> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let mut sample = self.inner.next()?;
        if self.channel == 0 && self.frames % 512 == 0 {
            self.sync();
        }
        let channel = self.channel;
        self.channel += 1;
        if self.channel >= self.states.len() {
            self.channel = 0;
            self.frames = self.frames.wrapping_add(1);
        }
        // Slow linked gain control. Leave silence alone and cap the boost at 3 dB.
        if self.normalize {
            let hz=self.rate.max(1) as f32*self.states.len() as f32;
            self.power+=(sample*sample-self.power)*(3./hz).min(1.);
            let target=if self.power<0.0001 {1.}else{(0.155/self.power.sqrt()).clamp(0.25,1.41)};
            self.level+=(target-self.level)*(if target<self.level{12.}else{0.6}/hz).min(1.);
            sample=(sample*self.level).clamp(-1.,1.);
        } else {self.level=1.;self.power=0.;}
        if self.bypass {
            return Some(sample);
        }
        for (i, (f, s)) in self
            .filters
            .iter()
            .zip(&mut self.states[channel])
            .enumerate()
        {
            let band = f.process(s, sample);
            if self.monitor {
                self.peaks[i] = self.peaks[i].max(band.abs());
            }
            sample += band * f.mix;
        }
        Some((sample * self.gain).clamp(-1., 1.))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
impl<T: Source> Source for Equalizer<T> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, t: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(t)?;
        self.states.fill(Default::default());
        self.frames = 0;
        self.channel = 0;
        Ok(())
    }
}
#[test]
fn filters_act_on_pcm_and_report_energy() {
    let ctrl = Arc::new(Controls::default());
    let signal: Vec<_> = (0..4800)
        .map(|i| 0.5 * (i as f32 * std::f32::consts::TAU / 48.).sin())
        .collect();
    let run = || {
        Equalizer::new(
            rodio::buffer::SamplesBuffer::new(1, 48000, signal.clone()),
            ctrl.clone(),
        )
        .collect::<Vec<_>>()
    };
    assert_eq!(run(), signal);
    ctrl.meters.store(true, Relaxed);
    ctrl.gains[5].store(-12, Relaxed);
    let filtered = run();
    assert!(filtered[2400..].iter().all(|v| v.abs() < 0.15));
    assert!(ctrl.level(5) > ctrl.level(0));
}

#[test]
fn normalization_is_optional_and_attenuates_loud_input(){
    let ctrl=Arc::new(Controls::default());
    ctrl.set(&Settings{normalize:true,..Default::default()});
    let src=rodio::buffer::SamplesBuffer::new(2,48000,vec![0.8f32;96000]);
    let mut eq=Equalizer::new(src,ctrl);
    let sample=eq.nth(95000).unwrap();
    assert!(sample>0.18 && sample<0.25);
}
