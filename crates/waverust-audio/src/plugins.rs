//! Isolated VST3 effects, with a generic parameter editor supplied by the UI.
use crate::Result;
use vst3_host::{AudioBuffers, Plugin, Vst3Host};
use waverust_core::{
    Frame, SAMPLE_RATE,
    model::{VstEffect, VstParameter},
};

pub fn helper_entry() -> bool {
    vst3_host::maybe_run_helper_from_args()
}
fn host() -> Result<Vst3Host> {
    let builder = Vst3Host::builder()
        .sample_rate(f64::from(SAMPLE_RATE))
        .block_size(crate::output::BLOCK)
        .with_process_isolation(true)
        .self_hosted_helper();
    #[cfg(test)]
    let builder = if let Some(path) = std::env::var_os("WAVERUST_VST_TEST_HELPER") {
        builder.self_hosted_helper_executable(path, [vst3_host::DEFAULT_SELF_HOSTED_HELPER_ARG])
    } else {
        builder
    };
    Ok(builder.build()?)
}

pub fn inspect(path: &std::path::Path) -> Result<VstEffect> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("vst3"))
    {
        return Err("Select an installed .vst3 file or bundle".into());
    }
    let mut host = host()?;
    let plugin = host.load_plugin(path)?;
    if plugin.info().audio_inputs == 0 {
        return Err("Choose an audio effect, not a VST instrument".into());
    }
    let parameters = plugin
        .get_parameters()?
        .into_iter()
        .filter(|parameter| !parameter.is_read_only)
        .take(2048)
        .map(|parameter| VstParameter {
            id: parameter.id,
            name: parameter.name,
            value: parameter.value,
        })
        .collect();
    let effect = VstEffect {
        path: path.to_path_buf(),
        uid: plugin.info().uid.clone(),
        name: plugin.info().name.clone(),
        bypass: false,
        state: plugin.save_state()?,
        parameters,
    };
    if !effect.valid() {
        return Err("Plugin state exceeds the project limits".into());
    }
    Ok(effect)
}

pub struct Chain {
    plugins: Vec<Plugin>,
    buffer: AudioBuffers,
    pub latency: usize,
    pub primed: bool,
}
impl Chain {
    pub fn new(effects: &[VstEffect]) -> Result<Self> {
        let mut host = host()?;
        let mut plugins = Vec::new();
        for effect in effects.iter().filter(|effect| !effect.bypass) {
            if !effect.valid() {
                return Err("Invalid VST3 effect settings".into());
            }
            let mut plugin = host.load_plugin_class(&effect.path, &effect.uid)?;
            plugin.load_state(&effect.state)?;
            for parameter in &effect.parameters {
                plugin.set_parameter(parameter.id, parameter.value)?;
            }
            plugin.start_processing()?;
            plugin.set_playing(true)?;
            // Apply queued parameter changes before querying processing latency.
            let mut initial = AudioBuffers::new(2, 2, crate::output::BLOCK, f64::from(SAMPLE_RATE));
            plugin.process_audio(&mut initial)?;
            plugins.push(plugin);
        }
        let latency: usize = plugins
            .iter()
            .map(|plugin| plugin.latency_samples() as usize)
            .sum();
        if latency > SAMPLE_RATE as usize * 2 {
            return Err("VST3 chain latency exceeds two seconds".into());
        }
        Ok(Self {
            latency,
            primed: false,
            plugins,
            buffer: AudioBuffers::new(2, 2, crate::output::BLOCK, f64::from(SAMPLE_RATE)),
        })
    }
    pub fn process(
        &mut self,
        frames: &mut [Frame],
        start: usize,
        bpm: f64,
        anchor: usize,
    ) -> Result<()> {
        self.buffer.block_size = frames.len();
        for plugin in &mut self.plugins {
            plugin.set_tempo(bpm)?;
            for (index, frame) in frames.iter().enumerate() {
                self.buffer.inputs[0][index] = frame[0];
                self.buffer.inputs[1][index] = frame[1];
                self.buffer.outputs[0][index] = 0.0;
                self.buffer.outputs[1][index] = 0.0;
            }
            plugin.set_transport_position(vst3_host::TransportPosition {
                samples: start as i64,
                quarter_notes: (start as f64 - anchor as f64) / waverust_core::beat_frames(bpm),
            })?;
            plugin.process_audio(&mut self.buffer)?;
            for (index, frame) in frames.iter_mut().enumerate() {
                *frame = [self.buffer.outputs[0][index], self.buffer.outputs[1][index]];
                if frame.iter().any(|sample| !sample.is_finite()) {
                    return Err("VST3 produced non-finite audio".into());
                }
            }
        }
        if self
            .plugins
            .iter()
            .map(|plugin| plugin.latency_samples() as usize)
            .sum::<usize>()
            != self.latency
        {
            return Err("VST3 latency changed during processing; reapply the effect chain".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires WAVERUST_VST_DELAY_PLUGIN and WAVERUST_VST_TEST_HELPER"]
    fn latency_compensation_keeps_wet_and_dry_impulses_aligned() {
        use std::{path::PathBuf, sync::Arc};
        use waverust_core::{Audio, Clip, Library, Session, Track};
        let plugin =
            std::path::PathBuf::from(std::env::var_os("WAVERUST_VST_DELAY_PLUGIN").unwrap());
        let effect = inspect(&plugin).unwrap();
        let path = PathBuf::from("impulse.wav");
        let mut frames = vec![[0.0; 2]; 512];
        frames[100] = [0.4; 2];
        let library = Library::from([(path.clone(), Arc::new(Audio::new(frames)))]);
        let mut dry = Track::new("Dry".into(), 0);
        dry.clips.push(Clip::new(path, 0, 0, 512));
        let mut wet = dry.clone();
        wet.plugins.push(effect);
        let session = Session::with_tracks(vec![dry, wet]);
        let mix = crate::Mix::new(&session, &library);
        let mut output = [[0.0; 2]; 512];
        let mut state = crate::mix::TrackMixState::default();
        mix.render_with_state(0, &mut output[..256], &mut state)
            .unwrap();
        mix.render_with_state(256, &mut output[256..], &mut state)
            .unwrap();
        assert!(
            (output[100][0] - 0.6).abs() < 0.0001,
            "wet/dry impulse: {:?}",
            output[100]
        );
        assert!(
            output
                .iter()
                .enumerate()
                .all(|(index, frame)| index == 100 || frame[0].abs() < 0.0001)
        );
    }

    #[test]
    #[ignore = "requires WAVERUST_VST_TEST_PLUGIN and WAVERUST_VST_TEST_HELPER"]
    fn isolated_effect_changes_audio_and_restores_parameters() {
        let path = std::path::PathBuf::from(std::env::var_os("WAVERUST_VST_TEST_PLUGIN").unwrap());
        let mut effect = inspect(&path).unwrap();
        let gain = effect
            .parameters
            .iter_mut()
            .find(|parameter| parameter.id == 0)
            .unwrap();
        gain.value = 0.25;
        let mut chain = Chain::new(&[effect]).unwrap();
        let mut frames = [[0.4, -0.4]; 64];
        chain.process(&mut frames, 0, 120.0, 0).unwrap();
        assert!(
            frames
                .iter()
                .all(|frame| (frame[0] - 0.1).abs() < 0.0001 && (frame[1] + 0.1).abs() < 0.0001)
        );
    }
}
