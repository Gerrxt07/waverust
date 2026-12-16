use crate::session::{Audio, MAX_FRAMES, Mix};
use crate::tempo::{Frame, SAMPLE_RATE};
use rodio::{
    Decoder, OutputStream, OutputStreamBuilder, Sink, Source, source::UniformSourceIterator,
};
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub const EXTENSIONS: &[&str] = &["wav", "mp3", "flac", "ogg", "m4a", "mp4"];
const BLOCK: usize = 512;

pub const MAX_PROJECT_AUDIO: usize = MAX_FRAMES * 2;

pub fn decode(path: &Path, remaining: usize) -> Result<Audio> {
    if !path.metadata()?.is_file() {
        return Err("Audio must be a regular file".into());
    }
    let decoder = Decoder::try_from(File::open(path)?)?;
    if decoder.channels() > 2 {
        return Err("Only mono and stereo audio are supported".into());
    }
    let mut samples = UniformSourceIterator::new(decoder, 2, SAMPLE_RATE);
    let limit = MAX_FRAMES.min(remaining);
    let mut frames = Vec::new();
    while let (Some(left), Some(right)) = (samples.next(), samples.next()) {
        if frames.len() == limit {
            return Err(if limit == MAX_FRAMES {
                "Audio exceeds 30 minutes"
            } else {
                "Project audio exceeds 60 minutes in memory"
            }
            .into());
        }
        frames.push([left, right].map(|s| {
            if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }));
    }
    if frames.is_empty() {
        return Err("File contains no decodable audio".into());
    }
    Ok(Audio::new(frames))
}

pub struct Output {
    stream: OutputStream,
    transport: Option<Sink>,
    preview: Option<Sink>,
}

impl Output {
    pub fn open() -> Result<Self> {
        Ok(Self {
            stream: OutputStreamBuilder::open_default_stream()?,
            transport: None,
            preview: None,
        })
    }

    pub fn play(&mut self, mix: Mix, start: usize) {
        self.preview = None;
        let sink = Sink::connect_new(self.stream.mixer());
        sink.append(RenderSource {
            mix,
            start,
            frame: start,
            channel: 0,
            block: [[0.0; 2]; BLOCK],
        });
        self.transport = Some(sink);
    }

    pub fn preview(&mut self, mix: Mix) {
        let sink = Sink::connect_new(self.stream.mixer());
        sink.append(RenderSource {
            mix,
            start: 0,
            frame: 0,
            channel: 0,
            block: [[0.0; 2]; BLOCK],
        });
        self.preview = Some(sink);
    }

    pub fn position(&self) -> Option<usize> {
        self.transport.as_ref().and_then(|sink| {
            (!sink.empty())
                .then(|| (sink.get_pos().as_secs_f64() * f64::from(SAMPLE_RATE)) as usize)
        })
    }

    pub fn stop(&mut self) {
        self.transport = None;
        self.preview = None;
    }
}

struct RenderSource {
    mix: Mix,
    start: usize,
    frame: usize,
    channel: usize,
    block: [Frame; BLOCK],
}

impl Iterator for RenderSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.frame >= self.mix.end {
            return None;
        }
        let index = (self.frame - self.start) % BLOCK;
        if index == 0 && self.channel == 0 {
            self.mix.render(self.frame, &mut self.block);
        }
        let sample = self.block[index][self.channel];
        self.channel ^= 1;
        if self.channel == 0 {
            self.frame += 1;
        }
        Some(sample)
    }
}

impl Source for RenderSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            (self.mix.end - self.start) as f64 / f64::from(SAMPLE_RATE),
        ))
    }
}

pub fn export(path: &Path, mix: &Mix) -> Result<()> {
    let mut file = crate::storage::temporary(path)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        let bytes = (mix.end * 4) as u32;
        writer.write_all(b"RIFF")?;
        writer.write_all(&(36 + bytes).to_le_bytes())?;
        writer.write_all(b"WAVEfmt ")?;
        writer.write_all(&16_u32.to_le_bytes())?;
        writer.write_all(&1_u16.to_le_bytes())?;
        writer.write_all(&2_u16.to_le_bytes())?;
        writer.write_all(&SAMPLE_RATE.to_le_bytes())?;
        writer.write_all(&(SAMPLE_RATE * 4).to_le_bytes())?;
        writer.write_all(&4_u16.to_le_bytes())?;
        writer.write_all(&16_u16.to_le_bytes())?;
        writer.write_all(b"data")?;
        writer.write_all(&bytes.to_le_bytes())?;
        let mut block = [[0.0; 2]; BLOCK];
        for start in (0..mix.end).step_by(BLOCK) {
            let count = (mix.end - start).min(BLOCK);
            mix.render(start, &mut block[..count]);
            for &sample in block[..count].iter().flatten() {
                writer.write_all(&((sample * f32::from(i16::MAX)).round() as i16).to_le_bytes())?;
            }
        }
        writer.flush()?;
    }
    file.persist(path)?;
    Ok(())
}
