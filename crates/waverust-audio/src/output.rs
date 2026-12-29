use crate::mix::Mix;
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::error::Error;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use waverust_core::{Frame, SAMPLE_RATE};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub const BLOCK: usize = 512;

pub trait AudioEngine {
    fn configure(&mut self, _device: Option<&str>, _buffer_frames: Option<u32>) {}
    fn play(&mut self, mix: Mix, start: usize, looped: bool);
    fn update_loop(&self, mix: Mix);
    fn replace_mix(&self, _mix: Mix) {}
    fn set_master_db(&mut self, _db: f32) {}
    fn position(&self) -> Option<usize>;
    /// Per-channel playback peaks since the last read, measured before clipping.
    fn take_playback_peaks(&self) -> Frame {
        [0.0; 2]
    }
    fn take_error(&mut self) -> Option<String> {
        None
    }
    fn stop(&mut self);
}

#[derive(Default)]
pub struct Output {
    device: Option<String>,
    buffer_frames: Option<u32>,
    transport: Option<Transport>,
    error: Option<String>,
    master_db: f32,
}

/// Observed device callback timing and starvation for the current transport.
pub struct OutputStats {
    pub underrun_callbacks: usize,
    pub max_device_lead: Duration,
}

impl Output {
    pub fn open() -> Result<Self> {
        Ok(Self::default())
    }

    pub fn stats(&self) -> Option<OutputStats> {
        let state = &self.transport.as_ref()?.state;
        Some(OutputStats {
            underrun_callbacks: state.underruns.load(Ordering::Relaxed),
            max_device_lead: Duration::from_micros(state.max_lead_us.load(Ordering::Relaxed) as u64),
        })
    }

    pub fn devices() -> Result<Vec<String>> {
        let mut names: Vec<_> = cpal::default_host()
            .output_devices()?
            .filter_map(|device| device.name().ok())
            .collect();
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }
}

impl AudioEngine for Output {
    fn configure(&mut self, device: Option<&str>, buffer_frames: Option<u32>) {
        if self.device.as_deref() != device {
            self.device = device.map(str::to_owned);
        }
        self.buffer_frames = buffer_frames;
    }

    fn play(&mut self, mix: Mix, start: usize, looped: bool) {
        self.stop();
        self.error = None;
        match Transport::open(
            self.device.as_deref(),
            self.buffer_frames,
            mix,
            start,
            looped,
        ) {
            Ok(transport) => {
                self.transport = Some(transport);
                self.set_master_db(self.master_db);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn update_loop(&self, mix: Mix) {
        if let Some(transport) = &self.transport
            && transport.looped
        {
            let _ = transport.updates.send(mix);
        }
    }

    fn replace_mix(&self, mix: Mix) {
        if let Some(transport) = &self.transport {
            let _ = transport.updates.send(mix);
        }
    }

    fn set_master_db(&mut self, db: f32) {
        self.master_db = if db.is_finite() {
            db.clamp(-60.0, 0.0)
        } else {
            0.0
        };
        if let Some(transport) = &self.transport {
            transport.state.master.store(
                10.0_f32.powf(self.master_db / 20.0).to_bits(),
                Ordering::Relaxed,
            );
        }
    }

    fn position(&self) -> Option<usize> {
        let transport = self.transport.as_ref()?;
        if transport.state.ended.load(Ordering::Acquire)
            || transport.state.failed.load(Ordering::Acquire)
        {
            return None;
        }
        let frames = transport.state.consumed.load(Ordering::Relaxed) as u64;
        Some((frames * u64::from(SAMPLE_RATE) / u64::from(transport.rate)) as usize)
    }

    fn take_playback_peaks(&self) -> Frame {
        self.transport
            .as_ref()
            .map_or([0.0; 2], |transport| transport.state.peaks.take())
    }

    fn take_error(&mut self) -> Option<String> {
        if self
            .transport
            .as_ref()
            .is_some_and(|transport| transport.state.failed.load(Ordering::Acquire))
        {
            let cache_failed = self
                .transport
                .as_ref()
                .is_some_and(|transport| transport.state.cache_failed.load(Ordering::Acquire));
            let detail = self.transport.as_ref().and_then(|transport| {
                transport
                    .state
                    .render_error
                    .lock()
                    .ok()
                    .and_then(|mut message| message.take())
            });
            self.stop();
            if let Some(detail) = detail {
                return Some(detail);
            }
            if cache_failed {
                return Some(
                    "Decoded audio cache could not be read. Reopen or reimport the audio.".into(),
                );
            }
            return Some("Audio device disconnected or its configuration changed. Start playback to reopen it.".into());
        }
        self.error.take()
    }

    fn stop(&mut self) {
        self.transport = None;
    }
}

#[derive(Default)]
struct PlaybackPeaks([AtomicU32; 2]);

impl PlaybackPeaks {
    fn record(&self, peaks: Frame) {
        for (stored, peak) in self.0.iter().zip(peaks) {
            // Nonnegative finite floats have the same ordering as their bit patterns.
            stored.fetch_max(peak.to_bits(), Ordering::Relaxed);
        }
    }

    fn take(&self) -> Frame {
        self.0
            .each_ref()
            .map(|peak| f32::from_bits(peak.swap(0, Ordering::Relaxed)))
    }
}

#[derive(Default)]
struct StreamState {
    stop: AtomicBool,
    failed: AtomicBool,
    cache_failed: AtomicBool,
    render_error: std::sync::Mutex<Option<String>>,
    done: AtomicBool,
    ended: AtomicBool,
    consumed: AtomicUsize,
    underruns: AtomicUsize,
    max_lead_us: AtomicUsize,
    master: AtomicU32,
    peaks: PlaybackPeaks,
}

struct Transport {
    stream: Option<Stream>,
    state: Arc<StreamState>,
    worker: Option<JoinHandle<()>>,
    updates: mpsc::Sender<Mix>,
    rate: u32,
    looped: bool,
}

impl Transport {
    fn open(
        name: Option<&str>,
        buffer: Option<u32>,
        mix: Mix,
        start: usize,
        looped: bool,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = if let Some(name) = name {
            host.output_devices()?
                .find(|device| device.name().as_deref().ok() == Some(name))
                .ok_or("Selected output device is unavailable")?
        } else {
            host.default_output_device()
                .ok_or("No default output device")?
        };
        let default = device.default_output_config()?;
        let supported = if default.sample_rate().0 == SAMPLE_RATE {
            default
        } else {
            device
                .supported_output_configs()
                .ok()
                .and_then(|configs| {
                    configs
                        .filter(|range| {
                            range.channels() == default.channels()
                                && range.sample_format() == default.sample_format()
                        })
                        .find_map(|range| range.try_with_sample_rate(cpal::SampleRate(SAMPLE_RATE)))
                })
                .unwrap_or(default)
        };
        let mut config = supported.config();
        if let Some(frames) = buffer {
            config.buffer_size = cpal::BufferSize::Fixed(frames.clamp(64, 4096));
        }
        let rate = config.sample_rate.0;
        if rate == 0 || config.channels == 0 {
            return Err("Invalid output stream configuration".into());
        }
        let capacity = match config.buffer_size {
            cpal::BufferSize::Fixed(frames) => (frames as usize * 2).max(BLOCK),
            cpal::BufferSize::Default => BLOCK * 4,
        };
        let (mut producer, consumer) = RingBuffer::new(capacity);
        let state = Arc::new(StreamState::default());
        let (updates, receiver) = mpsc::channel();
        let mut render = Render::new(mix, start, looped, receiver, rate);
        // The render worker also prepares plugin helpers; keep that work off the UI thread.
        let stream = output_stream(
            &device,
            &config,
            supported.sample_format(),
            consumer,
            &state,
        )?;
        let worker_state = Arc::clone(&state);
        let worker = thread::Builder::new()
            .name("waverust-render".into())
            .spawn(move || {
                while !worker_state.stop.load(Ordering::Acquire)
                    && !worker_state.failed.load(Ordering::Acquire)
                    && !worker_state.done.load(Ordering::Acquire)
                {
                    fill(&mut producer, &mut render, &worker_state);
                    thread::sleep(Duration::from_micros(500));
                }
            })?;
        let transport = Self {
            stream: Some(stream),
            state,
            worker: Some(worker),
            updates,
            rate,
            looped,
        };
        if let Some(stream) = &transport.stream {
            stream.play()?;
        }
        Ok(transport)
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        drop(self.stream.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn fill(producer: &mut Producer<Frame>, render: &mut Render, state: &StreamState) {
    for _ in 0..producer.slots() {
        let Some(frame) = render.next() else {
            if render.cache_error {
                if let Ok(mut message) = state.render_error.lock() {
                    *message = render.error.take();
                }
                state.cache_failed.store(true, Ordering::Release);
                state.failed.store(true, Ordering::Release);
            }
            state.done.store(true, Ordering::Release);
            break;
        };
        let _ = producer.push(frame);
    }
}

fn output_stream(
    device: &Device,
    config: &StreamConfig,
    format: SampleFormat,
    consumer: Consumer<Frame>,
    state: &Arc<StreamState>,
) -> Result<Stream> {
    macro_rules! stream {
        ($sample:ty) => {
            build_output::<$sample>(device, config, consumer, state)
        };
    }
    match format {
        SampleFormat::F32 => stream!(f32),
        SampleFormat::F64 => stream!(f64),
        SampleFormat::I8 => stream!(i8),
        SampleFormat::I16 => stream!(i16),
        SampleFormat::I24 => stream!(cpal::I24),
        SampleFormat::I32 => stream!(i32),
        SampleFormat::I64 => stream!(i64),
        SampleFormat::U8 => stream!(u8),
        SampleFormat::U16 => stream!(u16),
        SampleFormat::U32 => stream!(u32),
        SampleFormat::U64 => stream!(u64),
        _ => Err("Unsupported output sample format".into()),
    }
}

fn build_output<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    mut consumer: Consumer<Frame>,
    state: &Arc<StreamState>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let ramp = (config.sample_rate.0 as f32 * 0.005).max(1.0);
    let mut gain = 0.0_f32;
    let status = Arc::clone(state);
    let error = Arc::clone(state);
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], info| {
            let time = info.timestamp();
            if let Some(lead) = time.playback.duration_since(&time.callback) {
                status.max_lead_us.fetch_max(
                    lead.as_micros().min(usize::MAX as u128) as usize,
                    Ordering::Relaxed,
                );
            }
            let target = f32::from_bits(status.master.load(Ordering::Relaxed));
            let mut consumed = 0;
            let mut missed = false;
            let mut peaks = [0.0; 2];
            for out in data.chunks_mut(channels) {
                let frame = match consumer.pop() {
                    Ok(frame) => {
                        consumed += 1;
                        frame
                    }
                    Err(_) if status.done.load(Ordering::Acquire) => {
                        // The producer may have written its last frame after the first pop.
                        if let Ok(frame) = consumer.pop() {
                            consumed += 1;
                            frame
                        } else {
                            status.ended.store(true, Ordering::Release);
                            [0.0; 2]
                        }
                    }
                    Err(_) => {
                        missed = true;
                        [0.0; 2]
                    }
                };
                gain += (target - gain).clamp(-1.0 / ramp, 1.0 / ramp);
                let frame = apply_monitor_gain(frame, gain, &mut peaks);
                if let [mono] = out {
                    *mono = T::from_sample((frame[0] + frame[1]) * 0.5);
                } else {
                    for (sample, value) in out
                        .iter_mut()
                        .zip(frame.into_iter().chain(std::iter::repeat(0.0)))
                    {
                        *sample = T::from_sample(value);
                    }
                }
            }
            status.peaks.record(peaks);
            status.consumed.fetch_add(consumed, Ordering::Relaxed);
            if missed {
                status.underruns.fetch_add(1, Ordering::Relaxed);
            }
        },
        move |_| {
            error.failed.store(true, Ordering::Release);
        },
        None,
    )?)
}

fn apply_monitor_gain(mut frame: Frame, gain: f32, peaks: &mut Frame) -> Frame {
    for (sample, peak) in frame.iter_mut().zip(peaks) {
        let scaled = *sample * gain;
        *peak = peak.max(scaled.abs());
        *sample = scaled.clamp(-1.0, 1.0);
    }
    frame
}

// The producer owns the mix and all render state. Device callbacks only consume frames.
struct Render {
    mix: Mix,
    dynamics: crate::dynamics::DynamicsProcessor,
    tracks: crate::mix::TrackMixState,
    frame: usize,
    looped: bool,
    updates: mpsc::Receiver<Mix>,
    block: [Frame; BLOCK],
    offset: usize,
    valid: usize,
    rate: u32,
    phase: u64,
    left: Option<Frame>,
    right: Option<Frame>,
    cache_error: bool,
    error: Option<String>,
}

impl Render {
    fn new(mix: Mix, start: usize, looped: bool, updates: mpsc::Receiver<Mix>, rate: u32) -> Self {
        Self {
            dynamics: crate::dynamics::DynamicsProcessor::new(mix.dynamics),
            tracks: Default::default(),
            mix,
            frame: start,
            looped,
            updates,
            block: [[0.0; 2]; BLOCK],
            offset: 0,
            valid: 0,
            rate,
            phase: 0,
            left: None,
            right: None,
            cache_error: false,
            error: None,
        }
    }

    fn project_frame(&mut self) -> Option<Frame> {
        if self.offset == self.valid {
            let previous = self.updates.try_iter().last().map(|mix| {
                let previous = (
                    std::mem::replace(&mut self.mix, mix),
                    std::mem::take(&mut self.tracks),
                );
                self.tracks.update_mix(&self.mix);
                previous
            });
            let [loop_start, end] = if self.looped {
                self.mix.loop_range.unwrap_or([0, self.mix.end])
            } else {
                [0, self.mix.end]
            };
            if self.frame >= end || (self.looped && self.frame < loop_start) {
                if !self.looped || end <= loop_start {
                    return None;
                }
                self.frame =
                    loop_start + self.frame.saturating_sub(loop_start) % (end - loop_start);
                self.tracks.restart_loop();
                self.dynamics = crate::dynamics::DynamicsProcessor::new(self.mix.dynamics);
            }
            self.valid = BLOCK.min(end - self.frame);
            let output = &mut self.block[..self.valid];
            if let Err(error) = self
                .mix
                .render_with_state(self.frame, output, &mut self.tracks)
            {
                self.cache_error = true;
                self.error = Some(error.to_string().chars().take(1000).collect());
                return None;
            }
            if let Some((previous, mut tracks)) = previous {
                self.dynamics.set_settings(self.mix.dynamics);
                let ramp = self.valid.min(SAMPLE_RATE as usize / 200);
                let mut old = [[0.0; 2]; BLOCK];
                if previous
                    .render_with_state(self.frame, &mut old[..ramp], &mut tracks)
                    .is_err()
                {
                    self.cache_error = true;
                    return None;
                }
                for (i, (new, old)) in self.block.iter_mut().zip(old).take(ramp).enumerate() {
                    let weight = (i + 1) as f32 / ramp as f32;
                    *new = std::array::from_fn(|channel| {
                        old[channel] + (new[channel] - old[channel]) * weight
                    });
                }
            }
            self.dynamics.process(&mut self.block[..self.valid]);
            if let Some((bpm, anchor, db)) = self.mix.metronome {
                add_metronome(&mut self.block[..self.valid], self.frame, bpm, anchor, db);
            }
            self.frame += self.valid;
            self.offset = 0;
        }
        let frame = self.block[self.offset];
        self.offset += 1;
        Some(frame)
    }
}

impl Iterator for Render {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        if self.rate == SAMPLE_RATE {
            return self.project_frame();
        }
        if self.left.is_none() && self.phase == 0 {
            self.left = self.project_frame();
            self.right = self.project_frame();
        }
        let left = self.left?;
        let right = self.right.unwrap_or(left);
        let weight = self.phase as f32 / self.rate as f32;
        let frame = std::array::from_fn(|i| left[i] + (right[i] - left[i]) * weight);
        self.phase += u64::from(SAMPLE_RATE);
        while self.phase >= u64::from(self.rate) {
            self.phase -= u64::from(self.rate);
            self.left = self.right;
            self.right = self.project_frame();
        }
        Some(frame)
    }
}

// Use absolute project positions so seeks and loop boundaries retain beat phase.
fn add_metronome(output: &mut [Frame], start: usize, bpm: f64, anchor: usize, db: f32) {
    let beat_frames = f64::from(SAMPLE_RATE) * 60.0 / bpm;
    let length = f64::from(SAMPLE_RATE) * 0.012;
    let gain = 0.3 * 10.0_f32.powf(db / 20.0);
    for (index, frame) in output.iter_mut().enumerate() {
        let position = (start as f64 + index as f64 - anchor as f64) / beat_frames;
        let beat = position.floor();
        let age = (position - beat) * beat_frames;
        if age < length {
            let frequency = if (beat as i64).rem_euclid(4) == 0 {
                1800.0
            } else {
                1200.0
            };
            let click = (age * frequency * std::f64::consts::TAU / f64::from(SAMPLE_RATE)).sin()
                as f32
                * (1.0 - age / length) as f32
                * gain;
            frame[0] += click;
            frame[1] += click;
        }
    }
}

/// Deterministic headless audio backend for testing transport without hardware audio devices.
#[derive(Default)]
pub struct NullOutput {
    pub playing: bool,
    pub looped: bool,
    pub start: usize,
    pub cursor_offset: usize,
    pub end: usize,
    pub loop_update_count: std::sync::atomic::AtomicUsize,
}

impl NullOutput {
    pub fn advance(&mut self, frames: usize) {
        if !self.playing {
            return;
        }
        if self.looped && self.end > 0 {
            self.cursor_offset = self.cursor_offset.saturating_add(frames);
        } else if self.start + self.cursor_offset + frames >= self.end {
            self.playing = false;
            self.cursor_offset = 0;
        } else {
            self.cursor_offset += frames;
        }
    }
}

impl AudioEngine for NullOutput {
    fn play(&mut self, mix: Mix, start: usize, looped: bool) {
        self.playing = true;
        self.looped = looped;
        self.start = start;
        self.cursor_offset = 0;
        self.end = if looped {
            mix.loop_range.map_or(mix.end, |[_, to]| to.max(mix.end))
        } else {
            mix.end
        };
    }

    fn update_loop(&self, _mix: Mix) {
        self.loop_update_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn position(&self) -> Option<usize> {
        self.playing.then_some(self.cursor_offset)
    }

    fn stop(&mut self) {
        self.playing = false;
        self.cursor_offset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use waverust_core::{Library, Pattern, built_in};

    #[test]
    fn playback_meter_captures_monitor_gain_and_peaks_before_clamping() {
        let mut first = [0.0; 2];
        assert_eq!(
            apply_monitor_gain([2.5, -0.5], 0.5, &mut first),
            [1.0, -0.25]
        );
        let mut second = [0.0; 2];
        apply_monitor_gain([0.2, -0.8], 0.5, &mut second);
        let meter = PlaybackPeaks::default();
        meter.record(first);
        meter.record(second);
        assert_eq!(meter.take(), [1.25, 0.4]);
        assert_eq!(meter.take(), [0.0; 2]);
    }

    #[test]
    fn transport_starts_at_exact_sample_and_matches_offline_mix() {
        use waverust_core::{Audio, Clip, Session, Track};
        let path = "tone.wav".into();
        let data = (0..BLOCK + 23)
            .map(|index| [index as f32 / 1024.0, -0.5])
            .collect();
        let audio = Library::from([(path, Arc::new(Audio::new(data)))]);
        let mut track = Track::new("Tone".into(), 0);
        track
            .clips
            .push(Clip::new("tone.wav".into(), 4, 0, BLOCK + 23));
        let mix = Mix::new(&Session::with_tracks(vec![track]), &audio);
        let start = 7;
        let mut offline = vec![[0.0; 2]; mix.end - start];
        mix.render(start, &mut offline);
        let (_send, receive) = mpsc::channel();
        let playback: Vec<_> = Render::new(mix, start, false, receive, SAMPLE_RATE).collect();
        assert_eq!(playback, offline);
    }

    #[test]
    fn sequencer_loop_matches_its_first_block_after_wrapping() {
        let lane = Pattern::kit().remove(0);
        let audio = Library::from([(
            lane.sample.clone(),
            Arc::new(built_in(&lane.sample).unwrap()),
        )]);
        let pattern = Pattern {
            bars: 1,
            lanes: vec![lane],
        };
        let mix = Mix::audition(&pattern, &audio, 120.0);
        let len = mix.end;
        let (_send, receive) = mpsc::channel();
        let mut source = Render::new(mix, 0, true, receive, SAMPLE_RATE);
        let first = source.by_ref().take(32).collect::<Vec<_>>();
        let second = source.skip(len - 32).take(32).collect::<Vec<_>>();
        assert_eq!(first, second);
    }
}

#[cfg(test)]
mod metronome_tests {
    use super::*;

    #[test]
    fn click_phase_survives_seek_and_block_boundaries() {
        let mut whole = vec![[0.0; 2]; 3000];
        add_metronome(&mut whole, 1000, 120.0, 1024, -12.0);
        let mut split = vec![[0.0; 2]; 3000];
        add_metronome(&mut split[..400], 1000, 120.0, 1024, -12.0);
        add_metronome(&mut split[400..], 1400, 120.0, 1024, -12.0);
        assert_eq!(whole, split);
        assert!(whole[..24].iter().all(|frame| *frame == [0.0; 2]));
        assert!(whole[25..500].iter().any(|frame| frame[0].abs() > 0.001));
        assert!(whole[1000..].iter().all(|frame| *frame == [0.0; 2]));
    }

    #[test]
    fn click_is_excluded_from_offline_render() {
        let session = waverust_core::Session::default();
        let audio = Default::default();
        let mix = Mix::new(&session, &audio).with_metronome(120.0, 0, Some(0.0));
        let mut output = [[0.0; 2]; BLOCK];
        mix.render_with_state(0, &mut output, &mut Default::default())
            .unwrap();
        assert_eq!(output, [[0.0; 2]; BLOCK]);
    }
}

#[cfg(test)]
mod loop_region_tests {
    use super::*;
    use std::{path::PathBuf, sync::Arc};
    use waverust_core::{Audio, Clip, Library, Session, Track};
    #[test]
    fn loop_can_include_silence_after_the_last_clip() {
        let path = PathBuf::from("short.wav");
        let library = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.2; 2]; 4])))]);
        let mut track = Track::new("Kick".into(), 0);
        track.clips.push(Clip::new(path, 0, 0, 4));
        let mut session = Session::with_tracks(vec![track]);
        session.loop_range = Some([0, 8]);
        let mix = Mix::new(&session, &library);
        assert_eq!(mix.end, 4);
        let (_sender, receiver) = mpsc::channel();
        let actual: Vec<_> = Render::new(mix, 0, true, receiver, SAMPLE_RATE)
            .take(16)
            .map(|frame| frame[0])
            .collect();
        assert_eq!(
            actual,
            [
                0.2, 0.2, 0.2, 0.2, 0.0, 0.0, 0.0, 0.0, 0.2, 0.2, 0.2, 0.2, 0.0, 0.0, 0.0, 0.0
            ]
        );
    }
    #[test]
    fn transport_repeats_only_the_selected_range() {
        let path = PathBuf::from("loop.wav");
        let library = Library::from([(
            path.clone(),
            Arc::new(Audio::new((0..10).map(|i| [i as f32 / 10.0; 2]).collect())),
        )]);
        let mut track = Track::new("Loop".into(), 0);
        track.clips.push(Clip::new(path, 0, 0, 10));
        let mut session = Session::with_tracks(vec![track]);
        session.loop_range = Some([2, 5]);
        let (_sender, receiver) = mpsc::channel();
        let mut render = Render::new(Mix::new(&session, &library), 2, true, receiver, SAMPLE_RATE);
        let actual: Vec<_> = render.by_ref().take(9).map(|frame| frame[0]).collect();
        assert_eq!(actual, [0.2, 0.3, 0.4, 0.2, 0.3, 0.4, 0.2, 0.3, 0.4]);
        let mut offline = [[0.0; 2]; 10];
        Mix::new(&session, &library)
            .render_unclamped(0, &mut offline)
            .unwrap();
        assert_eq!(offline[9], [0.9; 2]);
    }
}
