use crate::files::temporary;
use rodio::{Decoder, Source, source::UniformSourceIterator};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use waverust_audio::{Mix, Result, output::BLOCK};
use waverust_core::{Audio, MAX_FRAMES, SAMPLE_RATE};

pub const EXTENSIONS: &[&str] = &["wav", "mp3", "flac", "ogg", "m4a", "mp4"];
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

pub fn export(path: &Path, mix: &Mix) -> Result<()> {
    let mut file = temporary(path)?;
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
