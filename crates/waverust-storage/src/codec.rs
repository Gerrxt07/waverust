use crate::files::temporary;
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use symphonia::core::{
    audio::SampleBuffer,
    errors::Error,
    formats::FormatOptions,
    io::MediaSourceStream,
    meta::{Metadata, StandardTagKey},
    probe::Hint,
};
use waverust_audio::{Mix, Result, output::BLOCK};
use waverust_core::{Audio, Frame, MAX_FRAMES, SAMPLE_RATE};

pub const EXTENSIONS: &[&str] = &["wav", "mp3", "flac", "ogg", "m4a", "mp4"];
pub const MAX_PROJECT_AUDIO: usize = MAX_FRAMES * 4;

#[derive(Clone, Copy, Default)]
pub enum ResamplingQuality {
    Fast,
    #[default]
    High,
}

#[derive(Default)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub source_rate: u32,
    pub source_channels: u8,
}

impl AudioMetadata {
    fn read_tags(&mut self, metadata: Metadata<'_>) {
        if let Some(revision) = metadata.current() {
            for tag in revision.tags() {
                match tag.std_key {
                    Some(StandardTagKey::TrackTitle) => self.title = Some(tag.value.to_string()),
                    Some(StandardTagKey::Artist) => self.artist = Some(tag.value.to_string()),
                    _ => {}
                }
            }
        }
    }
}

pub fn decode(path: &Path, remaining: usize) -> Result<Audio> {
    decode_with_metadata(path, remaining, ResamplingQuality::High).map(|(audio, _)| audio)
}

/// Decode to the project rate and return the original stream properties and common tags.
pub fn decode_with_metadata(
    path: &Path,
    remaining: usize,
    quality: ResamplingQuality,
) -> Result<(Audio, AudioMetadata)> {
    decode_controlled(path, remaining, quality, |_, _| Ok(()))
}

pub fn decode_controlled(
    path: &Path,
    remaining: usize,
    quality: ResamplingQuality,
    mut checkpoint: impl FnMut(u64, Option<u64>) -> Result<()>,
) -> Result<(Audio, AudioMetadata)> {
    if !path.metadata()?.is_file() {
        return Err("Audio must be a regular file".into());
    }
    let stream = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(ext);
    }
    let mut probed = symphonia::default::get_probe().format(
        &hint,
        stream,
        &FormatOptions {
            enable_gapless: true,
            ..Default::default()
        },
        &Default::default(),
    )?;
    let mut metadata = AudioMetadata::default();
    if let Some(tags) = probed.metadata.get() {
        metadata.read_tags(tags);
    }
    let mut format = probed.format;
    let codecs = symphonia::default::get_codecs();
    let supported = |track: &&symphonia::core::formats::Track| {
        codecs.get_codec(track.codec_params.codec).is_some()
    };
    let track = format
        .default_track()
        .filter(supported)
        .or_else(|| format.tracks().iter().find(supported))
        .ok_or("File contains no supported audio track")?;
    let track_id = track.id;
    let source_length = track.codec_params.n_frames.filter(|frames| *frames != 0);
    let mut decoder = codecs.make(&track.codec_params, &Default::default())?;
    let limit = MAX_FRAMES.min(remaining);
    let limit_error = if limit == MAX_FRAMES {
        format!(
            "Audio exceeds {} minutes",
            waverust_core::model::MAX_MINUTES
        )
    } else {
        format!(
            "Project audio exceeds {} minutes",
            waverust_core::model::MAX_MINUTES * 4
        )
    };
    let mut frames = Vec::new();
    let mut sink = DecodedAudio::new()?;
    let mut rate = None;
    let mut input_count = 0_u64;
    let mut converter = None;
    let mut samples: Option<SampleBuffer<f32>> = None;
    loop {
        checkpoint(input_count, source_length)?;
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(err) => return Err(err.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = decoder.decode(&packet)?;
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if !(1..=2).contains(&channels) {
            return Err("Only mono and stereo audio are supported".into());
        }
        if !(8_000..=384_000).contains(&spec.rate) {
            return Err("Unsupported audio sample rate".into());
        }
        if let Some(rate) = rate {
            if rate != spec.rate {
                return Err("Audio sample rate changes within the file".into());
            }
        } else {
            metadata.source_channels = channels as u8;
            metadata.source_rate = spec.rate;
            rate = Some(spec.rate);
            if spec.rate != SAMPLE_RATE {
                converter = Some(Converter::new(spec.rate, SAMPLE_RATE, quality)?);
            }
        }
        input_count += decoded.frames() as u64;
        if input_count * u64::from(SAMPLE_RATE) / u64::from(spec.rate) > limit as u64 {
            return Err(limit_error.as_str().into());
        }
        if samples
            .as_ref()
            .is_none_or(|buffer| buffer.capacity() < decoded.capacity() * channels)
        {
            samples = Some(SampleBuffer::new(decoded.capacity() as u64, spec));
        }
        let buffer = samples.as_mut().ok_or("Missing decode buffer")?;
        buffer.copy_interleaved_ref(decoded);
        for sample in buffer.samples().chunks_exact(channels) {
            let frame = [sample[0], sample[channels - 1]].map(clean_sample);
            if let Some(converter) = &mut converter {
                converter.push(frame, &mut frames)?;
            } else {
                sink.push(frame)?;
            }
        }
        if converter.is_some() {
            let target = (input_count * u64::from(SAMPLE_RATE) / u64::from(spec.rate)) as usize;
            let emitted = sink.extend(&frames, target)?;
            frames.drain(..emitted);
        }
    }
    if let (Some(rate), Some(mut converter)) = (rate, converter) {
        let length = (input_count * u64::from(SAMPLE_RATE) / u64::from(rate)) as usize;
        sink.extend(&frames, length)?;
        frames.clear();
        while sink.count < length {
            converter.flush(&mut frames)?;
            sink.extend(&frames, length)?;
            frames.clear();
        }
    }
    checkpoint(input_count, source_length)?;
    if sink.count == 0 {
        return Err("File contains no decodable audio".into());
    }
    metadata.read_tags(format.metadata());
    Ok((sink.finish()?, metadata))
}

struct DecodedAudio {
    writer: BufWriter<File>,
    count: usize,
    block: Vec<Frame>,
    peaks: Vec<waverust_core::model::Peaks>,
}

impl DecodedAudio {
    fn new() -> Result<Self> {
        Ok(Self {
            writer: BufWriter::with_capacity(64 * 1024, tempfile::tempfile()?),
            count: 0,
            block: Vec::with_capacity(waverust_core::PEAK_BLOCK),
            peaks: Vec::new(),
        })
    }

    fn extend(&mut self, frames: &[Frame], limit: usize) -> Result<usize> {
        let count = frames.len().min(limit.saturating_sub(self.count));
        for &frame in &frames[..count] {
            self.push(frame.map(clean_sample))?;
        }
        Ok(count)
    }

    fn push(&mut self, frame: Frame) -> Result<()> {
        for sample in frame {
            self.writer.write_all(&sample.to_le_bytes())?;
        }
        self.count += 1;
        self.block.push(frame);
        if self.block.len() == waverust_core::PEAK_BLOCK {
            self.peaks
                .push(waverust_core::model::Peaks::scan(&self.block));
            self.block.clear();
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Audio> {
        if !self.block.is_empty() {
            self.peaks
                .push(waverust_core::model::Peaks::scan(&self.block));
        }
        let file = self
            .writer
            .into_inner()
            .map_err(|error| error.into_error())?;
        Ok(Audio::from_disk(file, self.count, self.peaks)?)
    }
}

fn clean_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

struct Converter {
    resampler: SincFixedIn<f32>,
    input: Vec<Vec<f32>>,
    output: Vec<Vec<f32>>,
}

impl Converter {
    fn new(rate: u32, output_rate: u32, quality: ResamplingQuality) -> Result<Self> {
        let sinc_len = match quality {
            ResamplingQuality::Fast => 64,
            ResamplingQuality::High => 256,
        };
        let resampler = SincFixedIn::new(
            f64::from(output_rate) / f64::from(rate),
            1.0,
            SincInterpolationParameters {
                sinc_len,
                f_cutoff: 0.95,
                oversampling_factor: 128,
                interpolation: SincInterpolationType::Linear,
                window: WindowFunction::BlackmanHarris2,
            },
            1024,
            2,
        )?;
        Ok(Self {
            input: resampler.input_buffer_allocate(false),
            output: resampler.output_buffer_allocate(true),
            resampler,
        })
    }

    fn push(&mut self, frame: Frame, frames: &mut Vec<Frame>) -> Result<()> {
        self.input[0].push(frame[0]);
        self.input[1].push(frame[1]);
        if self.input[0].len() == self.resampler.input_frames_next() {
            self.flush(frames)?;
        }
        Ok(())
    }

    fn flush(&mut self, frames: &mut Vec<Frame>) -> Result<()> {
        let count = self.resampler.input_frames_next();
        for channel in &mut self.input {
            channel.resize(count, 0.0);
        }
        let (_, written) =
            self.resampler
                .process_into_buffer(&self.input, &mut self.output, None)?;
        // SincFixedIn centers its first interpolated output at the start of the input.
        frames.extend((0..written).map(|i| [self.output[0][i], self.output[1][i]]));
        for channel in &mut self.input {
            channel.clear();
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum WavEncoding {
    #[default]
    Pcm16,
    Pcm24,
    Float32,
}

#[derive(Clone, Copy)]
pub struct WavOptions {
    pub sample_rate: u32,
    pub mono: bool,
    pub encoding: WavEncoding,
    pub dither: bool,
}

impl Default for WavOptions {
    fn default() -> Self {
        Self {
            sample_rate: SAMPLE_RATE,
            mono: false,
            encoding: WavEncoding::Pcm16,
            dither: false,
        }
    }
}

pub fn export(path: &Path, mix: &Mix) -> Result<()> {
    export_wav(path, mix, 0..mix.end, WavOptions::default(), |_, _| Ok(())).map(|_| ())
}

pub struct PreparedAudio {
    pub(crate) file: tempfile::NamedTempFile,
    pub peak: f32,
}

impl PreparedAudio {
    pub fn persist_new(self, path: &Path) -> Result<()> {
        self.file.persist_noclobber(path)?;
        Ok(())
    }

    pub fn persist(self, path: &Path) -> Result<()> {
        self.file.persist(path)?;
        Ok(())
    }
}

/// Prepare a new editable source and its disk-backed waveform in the same pass.
pub fn prepare_source(
    path: &Path,
    length: usize,
    render: impl FnOnce(&mut dyn FnMut(&[Frame]) -> Result<()>) -> Result<()>,
) -> Result<(PreparedAudio, Audio)> {
    if length == 0 || length > MAX_FRAMES {
        return Err("Invalid rendered source length".into());
    }
    let mut wav = temporary(path)?;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut sink = DecodedAudio::new()?;
    {
        let mut writer = hound::WavWriter::new(BufWriter::new(wav.as_file_mut()), spec)?;
        render(&mut |frames| {
            if frames.len() > length - sink.count {
                return Err("Rendered source exceeds its requested length".into());
            }
            for frame in frames {
                let frame = frame.map(clean_sample);
                sink.push(frame)?;
                for sample in frame {
                    writer.write_sample(sample)?;
                }
            }
            Ok(())
        })?;
        writer.finalize()?;
    }
    if sink.count != length {
        return Err("Rendered source is incomplete".into());
    }
    Ok((
        PreparedAudio {
            file: wav,
            peak: 0.0,
        },
        sink.finish()?,
    ))
}

/// A generated audio source that is removed if the edit is cancelled before commit.
pub struct ManagedSource {
    directory: tempfile::TempDir,
    path: std::path::PathBuf,
    wav: PreparedAudio,
}

impl ManagedSource {
    pub fn persist(self) -> Result<std::path::PathBuf> {
        self.wav.persist_new(&self.path)?;
        let _ = self.directory.keep();
        Ok(self.path)
    }
}

/// Keep an internally rendered source as project media without using the export dialog.
pub fn prepare_managed_source(
    directory: &Path,
    length: usize,
    render: impl FnOnce(&mut dyn FnMut(&[Frame]) -> Result<()>) -> Result<()>,
) -> Result<(ManagedSource, Audio)> {
    std::fs::create_dir_all(directory)?;
    let directory = tempfile::Builder::new()
        .prefix("Merged-")
        .tempdir_in(directory.canonicalize()?)?;
    let name = directory
        .path()
        .file_name()
        .ok_or("Could not name merged audio")?;
    let path = directory.path().join(name).with_extension("wav");
    let (wav, audio) = prepare_source(&path, length, render)?;
    Ok((
        ManagedSource {
            directory,
            path,
            wav,
        },
        audio,
    ))
}

pub fn export_wav(
    path: &Path,
    mix: &Mix,
    range: std::ops::Range<usize>,
    options: WavOptions,
    progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<f32> {
    let prepared = prepare_wav(path, mix, range, options, progress)?;
    let peak = prepared.peak;
    prepared.persist(path)?;
    Ok(peak)
}

/// Render into a temporary file in the destination directory, without replacing the destination.
pub fn prepare_wav(
    path: &Path,
    mix: &Mix,
    range: std::ops::Range<usize>,
    options: WavOptions,
    progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<PreparedAudio> {
    prepare_wav_with_level(path, mix, range, options, false, progress)
}

pub(crate) fn prepare_wav_with_level(
    path: &Path,
    mix: &Mix,
    range: std::ops::Range<usize>,
    options: WavOptions,
    auto_level: bool,
    mut progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<PreparedAudio> {
    if range.is_empty()
        || range.end > MAX_FRAMES
        || ![44_100, 48_000, 88_200, 96_000].contains(&options.sample_rate)
    {
        return Err("Invalid WAV export range or sample rate".into());
    }
    let frames = range.len();
    let target =
        ((frames as u64 * u64::from(options.sample_rate)) / u64::from(SAMPLE_RATE)).max(1) as usize;
    let (bits, format) = match options.encoding {
        WavEncoding::Pcm16 => (16, hound::SampleFormat::Int),
        WavEncoding::Pcm24 => (24, hound::SampleFormat::Int),
        WavEncoding::Float32 => (32, hound::SampleFormat::Float),
    };
    let channels = if options.mono { 1 } else { 2 };
    // Standard RIFF WAV uses 32-bit chunk lengths. Leave room for the header.
    let bytes = target as u64 * u64::from(channels) * u64::from(bits / 8);
    if bytes > u64::from(u32::MAX) - 128 {
        return Err("WAV exceeds the 4 GiB format limit. Choose a lower sample rate or bit depth, or export in parts.".into());
    }
    let spec = hound::WavSpec {
        channels,
        sample_rate: options.sample_rate,
        bits_per_sample: bits,
        sample_format: format,
    };
    let total = if auto_level { frames * 2 } else { frames };
    let gain = if auto_level {
        let mut peak = 0.0_f32;
        let mut energy = 0.0_f64;
        let mut active_frames = 0;
        render_export(
            mix,
            range.clone(),
            options,
            target,
            &mut progress_for(&mut progress, 0, total),
            |samples| {
                let frame_peak = samples
                    .iter()
                    .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
                peak = peak.max(frame_peak);
                if frame_peak > 0.001 {
                    energy += samples
                        .iter()
                        .map(|&sample| f64::from(sample).powi(2))
                        .sum::<f64>()
                        / samples.len() as f64;
                    active_frames += 1;
                }
                Ok(())
            },
        )?;
        // Aim for -18 dBFS RMS on active audio. Use a single gain for the
        // whole file, preserving transients and leaving 2 dB of peak headroom.
        let rms = (energy / f64::from(active_frames.max(1))).sqrt() as f32;
        let peak_ceiling = if mix.dynamics.limiter {
            mix.dynamics.ceiling_db.min(-2.0)
        } else {
            -2.0
        };
        if rms > 0.0 {
            (10.0_f32.powf(-18.0 / 20.0) / rms)
                .min(10.0_f32.powf(6.0 / 20.0))
                .min(10.0_f32.powf(peak_ceiling / 20.0) / peak)
        } else {
            1.0
        }
    } else {
        1.0
    };

    let mut peak = 0.0_f32;
    let mut file = temporary(path)?;
    {
        let mut writer = hound::WavWriter::new(BufWriter::new(file.as_file_mut()), spec)?;
        let mut random = 0x94d049bb_u32;
        let mut unit = || {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 8) as f32 / 16_777_216.0
        };
        let offset = if auto_level { frames } else { 0 };
        render_export(
            mix,
            range,
            options,
            target,
            &mut progress_for(&mut progress, offset, total),
            |samples| {
                for &sample in samples {
                    let sample = sample * gain;
                    peak = peak.max(sample.abs());
                    match options.encoding {
                        WavEncoding::Float32 => writer.write_sample(sample.clamp(-1.0, 1.0))?,
                        _ => {
                            let max = if bits == 16 { 32_767.0 } else { 8_388_607.0 };
                            let dither = if options.dither { unit() - unit() } else { 0.0 };
                            let pcm = (sample.clamp(-1.0, 1.0) * max + dither)
                                .round()
                                .clamp(-max, max) as i32;
                            if bits == 16 {
                                writer.write_sample(pcm as i16)?;
                            } else {
                                writer.write_sample(pcm)?;
                            }
                        }
                    }
                }
                Ok(())
            },
        )?;
        writer.finalize()?;
    }
    progress(total, total)?;
    Ok(PreparedAudio { file, peak })
}

fn progress_for(
    progress: &mut impl FnMut(usize, usize) -> Result<()>,
    offset: usize,
    total: usize,
) -> impl FnMut(usize) -> Result<()> + '_ {
    move |done| progress(offset + done, total)
}

fn render_export(
    mix: &Mix,
    range: std::ops::Range<usize>,
    options: WavOptions,
    target: usize,
    mut progress: impl FnMut(usize) -> Result<()>,
    mut write: impl FnMut(&[f32]) -> Result<()>,
) -> Result<()> {
    let mut block = [[0.0; 2]; BLOCK];
    let mut converted = Vec::new();
    let mut converter = (options.sample_rate != SAMPLE_RATE)
        .then(|| Converter::new(SAMPLE_RATE, options.sample_rate, ResamplingQuality::High))
        .transpose()?;
    let mut dynamics = waverust_audio::dynamics::DynamicsProcessor::new(mix.dynamics);
    let mut tracks = waverust_audio::mix::TrackMixState::default();
    let mut written = 0;
    let mut write_frames =
        |data: &[Frame], dynamics: &waverust_audio::dynamics::DynamicsProcessor| -> Result<()> {
            for &frame in data.iter().take(target - written) {
                let frame = dynamics.protect_resampled_frame(frame);
                if options.mono {
                    write(&[(frame[0] + frame[1]) * 0.5])?;
                } else {
                    write(&frame)?;
                }
                written += 1;
            }
            Ok(())
        };
    for start in range.clone().step_by(BLOCK) {
        progress(start - range.start)?;
        let count = (range.end - start).min(BLOCK);
        mix.render_with_state(start, &mut block[..count], &mut tracks)?;
        dynamics.process(&mut block[..count]);
        if let Some(converter) = &mut converter {
            for &frame in &block[..count] {
                converter.push(frame, &mut converted)?;
            }
            write_frames(&converted, &dynamics)?;
            converted.clear();
        } else {
            write_frames(&block[..count], &dynamics)?;
        }
    }
    if let Some(converter) = &mut converter {
        // Padded blocks emit the tail delayed by the interpolation window.
        for _ in 0..2 {
            converter.flush(&mut converted)?;
            write_frames(&converted, &dynamics)?;
            converted.clear();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_export_level_cuts_loud_audio_and_limits_boost() -> Result<()> {
        use std::{path::PathBuf, sync::Arc};
        use waverust_core::{Clip, Library, Session, Track};
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("Level.wav");
        let source = PathBuf::from("synthetic.wav");
        let mut track = Track::new("Track".into(), 0);
        track.clips.push(Clip::new(source.clone(), 0, 0, 4096));
        let session = Session::with_tracks(vec![track.clone(), track]);
        let options = WavOptions {
            encoding: WavEncoding::Float32,
            ..WavOptions::default()
        };
        let ceiling = 10.0_f32.powf(-2.0 / 20.0);
        for (input, expected) in [
            (0.8, ceiling),
            (0.01, 0.02 * 10.0_f32.powf(6.0 / 20.0)),
            (0.0, 0.0),
        ] {
            let mut frames = vec![[input * 0.01, 0.0]; 4096];
            frames[2048] = [input, -input * 0.5];
            let audio = Library::from([(source.clone(), Arc::new(Audio::new(frames)))]);
            let mix = Mix::new(&session, &audio);
            let output =
                prepare_wav_with_level(&path, &mix, 0..mix.end, options, true, |_, _| Ok(()))?;
            assert!((output.peak - expected).abs() < 0.0001, "{}", output.peak);
            output.persist(&path)?;
            let decoded = decode(&path, MAX_FRAMES)?;
            let frame = decoded.read_range(2048..2049)?[0];
            assert!((frame[0] - expected).abs() < 0.0001);
            assert!((frame[1] + expected * 0.5).abs() < 0.0001);
        }
        Ok(())
    }

    #[test]
    fn master_limiter_protects_overlapping_clips_in_resampled_export() -> Result<()> {
        use std::{path::PathBuf, sync::Arc};
        use waverust_core::{Clip, Library, Session, Track};
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("Limited.wav");
        let source = PathBuf::from("stereo.wav");
        let audio = Library::from([(
            source.clone(),
            Arc::new(Audio::new(vec![[0.8, -0.4]; 4096])),
        )]);
        let mut track = Track::new("Track".into(), 0);
        track.clips.push(Clip::new(source, 0, 0, 4096));
        let mut session = Session::with_tracks(vec![track.clone(), track]);
        let opts = WavOptions {
            sample_rate: 96_000,
            encoding: WavEncoding::Float32,
            ..WavOptions::default()
        };
        let raw = Mix::new(&session, &audio);
        let peak = prepare_wav(&path, &raw, 0..raw.end, opts, |_, _| Ok(()))?.peak;
        assert!(peak > 1.0);

        session.dynamics.limiter = true;
        let mix = Mix::new(&session, &audio);
        let peak = export_wav(&path, &mix, 0..mix.end, opts, |_, _| Ok(()))?;
        let ceiling = 10.0_f32.powf(-1.0 / 20.0);
        assert!((peak - ceiling).abs() < 0.0001);
        let output = decode(&path, MAX_FRAMES)?;
        let frame = output.read_range(512..513)?[0];
        assert!((frame[0] - ceiling).abs() < 0.002);
        assert!((frame[1] / frame[0] + 0.5).abs() < 0.0001);
        Ok(())
    }

    #[test]
    fn rejects_oversized_riff_before_starting_export() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("Too large.wav");
        let mix = Mix::new(&waverust_core::Session::default(), &Default::default());
        let result = prepare_wav(
            &path,
            &mix,
            0..MAX_FRAMES,
            WavOptions {
                sample_rate: 96_000,
                encoding: WavEncoding::Float32,
                ..WavOptions::default()
            },
            |_, _| panic!("oversized export must not start"),
        );
        assert!(
            result
                .err()
                .is_some_and(|err| err.to_string().contains("4 GiB"))
        );
        assert_eq!(folder.path().read_dir()?.count(), 0);
        Ok(())
    }

    #[test]
    fn disk_source_reads_across_blocks_and_survives_original_file_removal() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("stereo.wav");
        let length = 9_013;
        let pcm = |index: usize| (index as i16 % 1351) - 675;
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: SAMPLE_RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for index in 0..length {
            writer.write_sample(pcm(index))?;
            writer.write_sample(-pcm(index))?;
        }
        writer.finalize()?;
        let source = decode(&path, length)?;
        std::fs::remove_file(path)?;
        assert_eq!(source.len(), length);
        for span in [4088..4121, 8190..8200, 9000..9013, 0..4] {
            let actual = source.read_range(span.clone())?;
            let expected: Vec<_> = span
                .map(|index| {
                    let left = f32::from(pcm(index)) / 32768.0;
                    [left, -left]
                })
                .collect();
            assert_eq!(actual, expected);
        }
        assert!(source.read_range(length..length + 1).is_err());
        Ok(())
    }

    #[test]
    fn wav_options_confirm_clipping_and_preserve_destination_on_cancel() -> Result<()> {
        use std::{path::PathBuf, sync::Arc};
        use waverust_core::{Clip, Library, Session, Track};
        let source = PathBuf::from("stereo.wav");
        let library = Library::from([(
            source.clone(),
            Arc::new(Audio::new(vec![[0.8, 0.6]; 4_800])),
        )]);
        let mut track = Track::new("Track".into(), 0);
        track.gain = 2.0;
        track.clips.push(Clip::new(source, 0, 0, 4_800));
        let mix = Mix::new(&Session::with_tracks(vec![track]), &library);
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("export.wav");
        std::fs::write(&path, "original")?;
        let range = 1_200..3_600;
        let mut options = WavOptions {
            sample_rate: 44_100,
            mono: true,
            encoding: WavEncoding::Pcm24,
            dither: true,
        };
        let cancelled = prepare_wav(&path, &mix, range.clone(), options, |done, _| {
            if done >= BLOCK {
                Err("Cancelled".into())
            } else {
                Ok(())
            }
        });
        assert!(cancelled.is_err());
        assert_eq!(std::fs::read(&path)?, b"original");
        let prepared = prepare_wav(&path, &mix, range.clone(), options, |_, _| Ok(()))?;
        assert!(prepared.peak > 1.0);
        assert_eq!(std::fs::read(&path)?, b"original");
        prepared.persist(&path)?;
        let wav = hound::WavReader::open(&path)?;
        assert_eq!(wav.spec().channels, 1);
        assert_eq!(wav.spec().sample_rate, 44_100);
        assert_eq!(wav.spec().bits_per_sample, 24);
        assert_eq!(wav.duration(), 2205);
        drop(wav);
        options.encoding = WavEncoding::Float32;
        options.mono = false;
        export_wav(&path, &mix, range, options, |_, _| Ok(()))?;
        let wav = hound::WavReader::open(&path)?;
        assert_eq!(wav.spec().channels, 2);
        assert_eq!(wav.spec().sample_format, hound::SampleFormat::Float);
        assert_eq!(wav.duration(), 2205);
        Ok(())
    }

    #[test]
    fn resampling_keeps_impulses_aligned_across_input_blocks() -> Result<()> {
        let rate = 24_000;
        let mut converter = Converter::new(rate, SAMPLE_RATE, ResamplingQuality::High)?;
        let mut frames = Vec::new();
        for index in 0..2048 {
            converter.push([if index == 1024 { 1.0 } else { 0.0 }, 0.0], &mut frames)?;
        }
        converter.flush(&mut frames)?;
        let peak = frames
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a[0].abs().total_cmp(&b[0].abs()))
            .map(|(index, _)| index)
            .ok_or("No resampled frames")?;
        assert!(peak.abs_diff(2048) <= 1, "Peak at {peak}");
        assert!(frames.iter().all(|frame| frame[1] == 0.0));
        Ok(())
    }

    #[test]
    fn imports_mono_at_native_and_resampled_rates_with_bounded_length() -> Result<()> {
        let folder = tempfile::tempdir()?;
        for (rate, frames) in [
            (8_000, 13),
            (44_100, 4_410),
            (48_000, 4_800),
            (96_000, 9_600),
        ] {
            let path = folder.path().join(format!("{rate}.wav"));
            let mut wav = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: rate,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )?;
            for _ in 0..frames {
                wav.write_sample(8192_i16)?;
            }
            wav.finalize()?;

            let length = frames * SAMPLE_RATE as usize / rate as usize;
            for quality in [ResamplingQuality::Fast, ResamplingQuality::High] {
                let (audio, metadata) = decode_with_metadata(&path, length, quality)?;
                assert_eq!(audio.len(), length);
                assert_eq!(metadata.source_channels, 1);
                assert_eq!(metadata.source_rate, rate);
                let samples = audio.read_range(0..length)?;
                assert!(samples.iter().all(|frame| frame[0] == frame[1]));
                assert!(
                    (samples[length / 2][0] - 0.25).abs() < 0.02,
                    "{rate}: {:?}",
                    samples[length / 2]
                );
            }
            assert!(decode(&path, length - 1).is_err());
        }
        Ok(())
    }
}
