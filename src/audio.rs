use crate::session::{Audio, MAX_FRAMES, Mix};
use crate::tempo::{Frame, SAMPLE_RATE};
use rodio::{
    Decoder, OutputStream, OutputStreamBuilder, Sink, Source, source::UniformSourceIterator,
};
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::mpsc;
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
    loop_updates: Option<mpsc::Sender<Mix>>,
}

impl Output {
    pub fn open() -> Result<Self> {
        Ok(Self {
            stream: OutputStreamBuilder::open_default_stream()?,
            transport: None,
            preview: None,
            loop_updates: None,
        })
    }

    pub fn play(&mut self, mix: Mix, start: usize, looped: bool) {
        self.preview = None;
        let updates = if looped {
            let (send, receive) = mpsc::channel();
            self.loop_updates = Some(send);
            Some(receive)
        } else {
            self.loop_updates = None;
            None
        };
        let sink = Sink::connect_new(self.stream.mixer());
        sink.append(RenderSource {
            mix,
            start,
            frame: start,
            updates,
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
            updates: None,
            channel: 0,
            block: [[0.0; 2]; BLOCK],
        });
        self.preview = Some(sink);
    }

    pub fn update_loop(&self, mix: Mix) {
        if let Some(send) = &self.loop_updates {
            let _ = send.send(mix);
        }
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
        self.loop_updates = None;
    }
}

struct RenderSource {
    mix: Mix,
    start: usize,
    frame: usize,
    channel: usize,
    updates: Option<mpsc::Receiver<Mix>>,
    block: [Frame; BLOCK],
}

impl Iterator for RenderSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.frame >= self.mix.end {
            if self.updates.is_none() || self.mix.end == 0 {
                return None;
            }
            self.frame = 0;
            self.start = 0;
        }
        let mut index = (self.frame - self.start) % BLOCK;
        if index == 0 && self.channel == 0 {
            if let Some(mix) = self
                .updates
                .as_ref()
                .and_then(|updates| updates.try_iter().last())
            {
                self.mix = mix;
                self.frame %= self.mix.end;
                self.start = self.frame;
                index = 0;
            }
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
        self.updates.is_none().then(|| {
            Duration::from_secs_f64((self.mix.end - self.start) as f64 / f64::from(SAMPLE_RATE))
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beat::Pattern, session::Library};
    use std::sync::Arc;

    #[test]
    fn sequencer_loop_matches_its_first_block_after_wrapping() {
        let lane = Pattern::kit().remove(0);
        let audio = Library::from([(
            lane.sample.clone(),
            Arc::new(crate::beat::built_in(&lane.sample).unwrap()),
        )]);
        let pattern = Pattern {
            bars: 1,
            lanes: vec![lane],
        };
        let mix = pattern.audition(&audio, 120.0);
        let len = mix.end * 2;
        let (_send, receive) = mpsc::channel();
        let mut source = RenderSource {
            mix,
            start: 0,
            frame: 0,
            updates: Some(receive),
            channel: 0,
            block: [[0.0; 2]; BLOCK],
        };
        let first = source.by_ref().take(32).collect::<Vec<_>>();
        let second = source.skip(len - 32).take(32).collect::<Vec<_>>();
        assert_eq!(first, second);
    }
}
