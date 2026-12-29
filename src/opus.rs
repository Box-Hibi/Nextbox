use rodio::Source;
use ruopus::OpusDecoder;
use std::time::Duration;
use symphonia::core::{
    codecs::CODEC_TYPE_OPUS,
    formats::{FormatReader, SeekMode, SeekTo},
    io::{MediaSource, MediaSourceStream},
    probe::Hint,
};
pub struct Webm {
    reader: Box<dyn FormatReader>,
    decoder: OpusDecoder,
    id: u32,
    channels: usize,
    duration: Option<Duration>,
    pcm: std::vec::IntoIter<f32>,
    skip: usize,
}
impl Webm {
    pub fn open(input: impl MediaSource + 'static) -> Option<Self> {
        let stream = MediaSourceStream::new(Box::new(input), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("webm");
        let reader = symphonia::default::get_probe()
            .format(&hint, stream, &Default::default(), &Default::default())
            .ok()?
            .format;
        let track = reader
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec == CODEC_TYPE_OPUS)?;
        let p = &track.codec_params;
        let channels = usize::from(*p.extra_data.as_ref()?.get(9)?);
        let decoder = OpusDecoder::try_with_rate(48000, channels).ok()?;
        let duration = p
            .time_base
            .zip(p.n_frames)
            .map(|(b, n)| b.calc_time(n).into());
        let skip = p
            .extra_data
            .as_deref()
            .filter(|s| s.starts_with(b"OpusHead") && s.len() >= 12)
            .map_or(0, |s| u16::from_le_bytes([s[10], s[11]]) as usize);
        Some(Self {
            id: track.id,
            reader,
            decoder,
            channels,
            duration,
            pcm: vec![].into_iter(),
            skip: skip * channels,
        })
    }
}
impl Iterator for Webm {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        loop {
            if let Some(x) = self.pcm.next() {
                return Some(x);
            }
            let packet = self.reader.next_packet().ok()?;
            if packet.track_id() != self.id {
                continue;
            }
            self.pcm = self.decoder.decode_packet(packet.buf()).ok()?.into_iter();
            let n = self.skip.min(self.pcm.len());
            self.skip -= n;
            if n > 0 {
                self.pcm.nth(n - 1);
            }
        }
    }
}
impl Source for Webm {
    fn sample_rate(&self) -> u32 {
        48000
    }
    fn channels(&self) -> u16 {
        self.channels as u16
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let error = || rodio::source::SeekError::NotSupported {
            underlying_source: "WebM",
        };
        let s = self
            .reader
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: pos.into(),
                    track_id: Some(self.id),
                },
            )
            .map_err(|_| error())?;
        self.decoder = OpusDecoder::try_with_rate(48000, self.channels).map_err(|_| error())?;
        self.pcm = vec![].into_iter();
        self.skip = self
            .reader
            .tracks()
            .iter()
            .find(|t| t.id == self.id)
            .and_then(|t| t.codec_params.time_base)
            .map_or(0, |b| {
                let d: Duration = b
                    .calc_time(s.required_ts.saturating_sub(s.actual_ts))
                    .into();
                (d.as_secs_f64() * 48000.) as usize * self.channels
            });
        Ok(())
    }
}
#[test]
fn webm_opus_stereo() {
    let mut w = Webm::open(std::io::Cursor::new(
        include_bytes!("../fixtures/silence.webm").to_vec(),
    ))
    .unwrap();
    assert_eq!(w.channels(), 2);
    assert!(w.total_duration().unwrap().as_secs_f32() > 0.9);
    assert!(w.by_ref().take(10000).count() == 10000);
    w.try_seek(Duration::from_millis(500)).unwrap();
    assert!(w.count() > 30000);
}
