use crate::mix::Mix;
use rodio::{OutputStream, OutputStreamBuilder, Sink, Source};
use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;
use waverust_core::{Frame, SAMPLE_RATE};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub const BLOCK: usize = 512;

/// Abstraction over real-time audio playback and transport state for decoupling and headless tests.
pub trait AudioEngine {
    fn play(&mut self, mix: Mix, start: usize, looped: bool);
    fn preview(&mut self, mix: Mix);
    fn update_loop(&self, mix: Mix);
    fn position(&self) -> Option<usize>;
    fn stop(&mut self);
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

impl AudioEngine for Output {
    fn play(&mut self, mix: Mix, start: usize, looped: bool) {
        Self::play(self, mix, start, looped);
    }

    fn preview(&mut self, mix: Mix) {
        Self::preview(self, mix);
    }

    fn update_loop(&self, mix: Mix) {
        Self::update_loop(self, mix);
    }

    fn position(&self) -> Option<usize> {
        Self::position(self)
    }

    fn stop(&mut self) {
        Self::stop(self);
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
    pub preview_count: usize,
    pub loop_update_count: std::sync::atomic::AtomicUsize,
}

impl NullOutput {
    pub fn advance(&mut self, frames: usize) {
        if !self.playing {
            return;
        }
        if self.looped && self.end > 0 {
            self.cursor_offset = (self.cursor_offset + frames) % self.end;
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
        self.end = mix.end;
    }

    fn preview(&mut self, _mix: Mix) {
        self.preview_count += 1;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use waverust_core::{Library, Pattern, built_in};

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
