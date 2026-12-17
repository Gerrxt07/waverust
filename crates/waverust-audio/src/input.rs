use crate::Result;
use cpal::{
    BufferSize, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, RingBuffer};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use waverust_core::Frame;

/// Bounded capture stream. Read stereo frames at the native device rate on a non-audio thread.
pub struct Input {
    _stream: Stream,
    receiver: Consumer<Frame>,
    pub sample_rate: u32,
    pub channels: u16,
    dropped: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
}

impl Input {
    pub fn open(name: Option<&str>, buffer_frames: Option<u32>) -> Result<Self> {
        let host = cpal::default_host();
        let device = if let Some(name) = name {
            host.input_devices()?
                .find(|device| device.name().as_deref().ok() == Some(name))
                .ok_or("Selected input device is unavailable")?
        } else {
            host.default_input_device()
                .ok_or("No default input device")?
        };
        let default = device.default_input_config()?;
        let supported = if default.channels() <= 2 {
            default
        } else {
            device
                .supported_input_configs()?
                .filter(|range| (1..=2).contains(&range.channels()))
                .find_map(|range| range.try_with_sample_rate(default.sample_rate()))
                .ok_or("No compatible mono or stereo input configuration")?
        };
        let mut config = supported.config();
        if let Some(frames) = buffer_frames {
            config.buffer_size = BufferSize::Fixed(frames.clamp(64, 4096));
        }
        let (sender, receiver) = RingBuffer::new(config.sample_rate.0 as usize);
        let dropped = Arc::new(AtomicUsize::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        macro_rules! stream {
            ($sample:ty) => {
                capture::<$sample>(
                    &device,
                    &config,
                    sender,
                    Arc::clone(&dropped),
                    Arc::clone(&failed),
                )
            };
        }
        let stream = match supported.sample_format() {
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
            _ => return Err("Unsupported input sample format".into()),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            receiver,
            sample_rate: config.sample_rate.0,
            channels: config.channels,
            dropped,
            failed,
        })
    }

    pub fn read(&mut self, frames: &mut [Frame]) -> usize {
        let count = frames.len().min(self.receiver.slots());
        for frame in &mut frames[..count] {
            if let Ok(value) = self.receiver.pop() {
                *frame = value;
            }
        }
        count
    }

    pub fn dropped_frames(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

fn capture<T: SizedSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut sender: rtrb::Producer<Frame>,
    dropped: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mut lost = 0;
            for samples in data.chunks_exact(channels) {
                let frame = [
                    f32::from_sample(samples[0]),
                    f32::from_sample(samples[channels - 1]),
                ];
                if sender.push(frame).is_err() {
                    lost += 1;
                }
            }
            if lost != 0 {
                dropped.fetch_add(lost, Ordering::Relaxed);
            }
        },
        move |_| {
            failed.store(true, Ordering::Release);
        },
        None,
    )?)
}
