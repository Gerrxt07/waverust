# WaveRust TODO

## 1. Architecture and modularization

- [x] Convert WaveRust into a modular Cargo workspace.
- [x] Create `waverust-core` for session, track, clip and editing data models.
- [x] Create `waverust-app` for application state, commands, events and coordination.
- [x] Create `waverust-audio` for playback, recording, mixing and transport.
- [x] Create `waverust-dsp` for audio effects, resampling and analysis.
- [x] Create `waverust-storage` for project persistence, audio decoding, encoding and caching.
- [x] Create `waverust-ui` for the native graphical interface.
- [x] Fully decouple the audio engine and editing logic from the graphical interface.
- [x] Remove GUI-specific dependencies from the core, storage, DSP and audio crates.
- [x] Split the existing large `app.rs` and `ui.rs` files into smaller modules.
- [x] Introduce stable track and clip identifiers instead of relying exclusively on vector indices.
- [x] Establish clear interfaces between application state, audio processing and UI components.
- [x] Preserve existing project compatibility and functionality throughout the migration.
- [x] Support headless testing of the audio engine and editing operations.

## 2. Audio libraries and engine

- [x] Gradually replace Rodio with dedicated audio libraries.
- [x] Integrate `cpal` for direct audio output and an input stream API. Recording controls remain in section 4.
- [x] Integrate `symphonia` for audio decoding and metadata extraction.
- [x] Replace the manually implemented WAV writer with `hound`.
- [x] Integrate `rubato` for configurable, high-quality sample rate conversion.
- [x] Implement mono and stereo channel conversion independently of Rodio.
- [x] Integrate `rtrb` for real-time-safe communication between audio and application threads.
- [x] Integrate `rustfft` or `realfft` when implementing spectral DSP features.
- [x] Retain `serde`, `serde_json` and `tempfile`.
- [x] Retain and improve the existing custom mixing engine.
- [x] Remove Rodio after playback, decoding and resampling replacements are verified.
- [x] Avoid memory allocations, blocking locks and file operations inside audio callbacks.
- [x] Move expensive resource creation and destruction outside the real-time audio thread.
- [x] Implement configurable audio buffer sizes.
- [x] Support audio device selection.
- [x] Handle audio stream errors and reopen the device on the next play command.
- [x] Implement sample-accurate playback positioning.
- [x] Support seamless looping.
- [x] Handle buffer underruns and overruns gracefully.
- [x] Keep playback and offline rendering consistent.
- [x] Add audio engine performance and latency benchmarks.

## 3. Editor and workflow

- [x] Remove the separate Beat Maker mode and its UI.
- [x] Keep the audio timeline as the main editing workspace.
- [x] Preserve compatibility with previously saved Beat Maker projects and placed audio clips.
- [x] Add independent track-menu controls for grid (beats or bars) and clip-edge snapping.
- [x] Allow users to configure beat snapping, clip-edge snapping and automatic overlaps independently.
- [x] Allow Option on macOS and Alt on Windows to temporarily bypass snapping.
- [x] Preserve intentional overlaps after the modifier is released.
- [x] Add an easy new-track drop target.
- [x] Allow existing clips to be dragged onto the new-track drop target.
- [x] Add subtle UI motion for track and clip actions.
- [x] Animate drag-and-drop operations with clear floating and placement feedback.
- [x] Add small transitions for selection and common editing operations.
- [x] Move the "+ Track" button below the last track in the track list.
- [x] Allow imported files to be placed at the timeline start or exact drop position.
- [x] Cancel file imports when released over the far-left track list. Dragging through the track list keeps valid drop targets available.
- [x] Ensure cancelled file drops do not import audio.
- [x] Allow track reordering by dragging track headers.
- [x] Show the track insertion point while dragging.
- [x] Renumber tracks after reordering.
- [x] Remove the top-right Import Audio, Export WAV and Settings controls.
- [x] Move Settings into the top menu bar beside Tracks, Tools and Analyze.
- [x] Keep import and export available through appropriate menus.
- [x] Persist snapping, overlap, drag-and-drop, cancellation, track-reorder and animation preferences.
- [x] Add optional automatic crossfades for overlapping clips.
- [x] Add adjustable fade handles directly to clips, including at the existing fade endpoint.
- [x] Crossfade a selected clip pair across tracks.

## 4. Audio recording

- [ ] Implement microphone recording using CPAL input streams.
- [ ] Add input device selection.
- [ ] Support mono and stereo recording.
- [ ] Add configurable input sample rates and buffer sizes.
- [ ] Add record, pause and stop controls.
- [ ] Record into a new or selected track.
- [ ] Display the recorded waveform while recording.
- [ ] Add live input level meters.
- [ ] Display input clipping warnings.
- [ ] Add optional input monitoring.
- [ ] Support playback of existing tracks while recording.
- [ ] Implement recording latency compensation.
- [ ] Transfer recorded samples through preallocated `rtrb` buffers.
- [ ] Write recordings to disk from a non-real-time worker thread.
- [ ] Handle recording permissions on macOS.
- [ ] Recover incomplete recordings where possible.

## 5. Mixing and audio levels

- [x] Add a master volume slider ranging from −60 dB to 0 dB.
- [x] Update master playback volume continuously while adjusting the slider.
- [x] Replace track gain controls with volume sliders ranging from −20 dB to +20 dB.
- [x] Use discrete decibel steps and display the current value.
- [x] Update project validation to support the new gain range.
- [x] Add stereo panning controls.
- [x] Add individual clip gain controls.
- [x] Support real-time gain, mute, solo and pan changes during playback.
- [x] Preserve floating-point headroom throughout internal audio processing.
- [x] Apply appropriate final output clipping protection.
- [x] Add short gain ramps to prevent clicks during sudden parameter changes.
- [x] Define master gain as monitoring-only. Export uses the project mix.

## 6. DSP and audio effects

- [x] Implement a modular DSP processing interface.
- [x] Keep audio effects non-destructive wherever possible.
- [x] Add per-clip effect parameters.
- [x] Add real-time effect previews.
- [x] Integrate audio effects into undo and redo history.

### Basic effects

- [x] Add peak normalization.
- [x] Add configurable normalization targets in dBFS.
- [x] Add amplification and attenuation for clips and selected ranges.
- [x] Add fade-in and fade-out.
- [x] Add linear and logarithmic fade curves.
- [x] Add adjustable crossfades.
- [x] Add silence generation.
- [x] Add audio reversal.

### Noise reduction and spectral processing

- [x] Implement FFT-based frequency analysis using RustFFT or RealFFT.
- [x] Implement windowing and overlap-add processing.
- [x] Add noise profile capture from a selected audio range.
- [x] Implement spectral noise reduction.
- [x] Add configurable noise reduction strength.
- [x] Add noise reduction preview.
- [ ] Evaluate a dedicated speech-denoising library if real-world speech testing exposes limitations.
- [x] Test noise reduction against generated speech, music and mixed audio with controlled tonal noise.
- [x] Prevent excessive spectral artifacts and unintended signal degradation.

### Audio analysis

- [x] Retain the existing BPM and beat detection algorithms.
- [x] Benchmark existing tempo detection before changing it.
- [x] Evaluate FFT-based onset detection on a click track and retain the existing tempo estimator.
- [x] Add optional spectral visualization.

## 7. Waveform rendering and performance

- [x] Draw overview waveforms with cached meshes through the GPU renderer.

- [x] Preserve sample-accurate waveform rendering.
- [x] Implement multi-resolution waveform peak caches.
- [x] Store separate minimum and maximum waveform peaks.
- [x] Support independent left and right channel waveform rendering.
- [x] Render only visible timeline regions.
- [x] Cache waveform geometry where beneficial.
- [x] Avoid unnecessary timeline redraws.
- [x] Generate waveform caches asynchronously.
- [x] Implement disk-backed audio storage and block caching.
- [x] Decode and resample long audio files incrementally.
- [x] Prefetch audio data before it is required by the audio callback.
- [x] Avoid loading every complete audio source into RAM.
- [x] Implement configurable memory and cache limits.
- [x] Support 120 minutes per arrangement and source file, and eight hours of source audio per project.
- [ ] Benchmark large projects containing many tracks and clips.

## 8. Project format and storage

- [x] Retain the custom `.wave` project format.
- [x] Introduce explicit project schema migrations.
- [x] Support relative audio file paths.
- [x] Add missing-file detection and relinking.
- [x] Add a portable project mode that includes source audio files.
- [x] Preserve original audio files during all editing operations.
- [x] Persist clip gain, fades and DSP effect settings.
- [x] Persist track and master mixer settings.
- [x] Add automatic project saving.
- [x] Add crash recovery.
- [x] Add optional project backups.
- [x] Preserve atomic project saving.
- [x] Validate project files before loading audio resources.
- [x] Verify compatibility with projects created by earlier WaveRust versions.

## 9. Import and export

- [x] Preserve existing WAV, MP3, FLAC, Ogg Vorbis and AAC import support.
- [x] Add audio metadata extraction.
- [ ] Improve handling of invalid or corrupted audio files.
- [x] Add import and export progress indicators.
- [x] Support cancellation of audio import and export.
- [x] Add configurable WAV sample rates.
- [x] Add 16-bit, 24-bit and 32-bit floating-point WAV export.
- [x] Add optional dithering for integer PCM export.
- [x] Add mono and stereo export options.
- [x] Export the mix, all tracks separately, or selected tracks separately, with optional timeline ranges.
- [x] Add automatic gain and sample-peak protection for export.
- [x] Add a live stereo playback peak meter.
- [ ] Evaluate FLAC export.
- [x] Add MP3 export using FFmpeg with libmp3lame.
- [ ] Evaluate Ogg Vorbis export.
- [x] Ask for confirmation before replacing the output file if rendered WAV samples clip.
- [x] Keep offline rendering independent of the selected playback device.

## 10. Undo and redo

- [x] Preserve existing undo and redo functionality during refactoring.
- [x] Move history management into the core editing architecture.
- [x] Evaluate command-based undo and redo instead of complete session snapshots.
- [x] Group continuous drag and slider operations into single undo steps.
- [x] Add configurable history limits.
- [x] Support undo and redo for effects, imported takes and mixer changes.
- [ ] Connect direct recording to history when the recording workflow in section 4 is implemented.
- [x] Test undo and redo across track reordering and clip movement.

## 11. Testing and quality assurance

- [ ] Preserve existing automated tests.
- [ ] Add independent unit tests for every workspace crate.
- [ ] Add audio engine tests without requiring physical audio hardware.
- [ ] Add DSP correctness tests using generated audio signals.
- [ ] Add resampling quality tests.
- [ ] Add mixing and clipping tests.
- [ ] Add recording and ring-buffer tests.
- [ ] Add project migration and compatibility tests.
- [ ] Add malformed audio and project file tests.
- [ ] Add regression tests for timeline interactions.
- [ ] Add performance benchmarks for waveform rendering, mixing and audio decoding.
- [ ] Run `cargo fmt --check`.
- [ ] Run `cargo clippy --workspace --all-targets --all-features -- -D warnings`.
- [ ] Run `cargo test --workspace --locked`.
- [ ] Audit dependency licenses and security vulnerabilities.

## 12. Future optional features

See [evaluation notes](docs/optional-dsp-evaluation.md).

- [x] Render time stretching without changing pitch.
- [x] Render pitch shifting without changing duration.
- [x] Add a spectrogram view.
- [x] Add a three-band clip equalizer.
- [x] Add a master compressor and sample-peak limiter for playback and WAV export.
- [x] Evaluate loudness normalization based on LUFS.
- [x] Evaluate GPU-accelerated waveform rendering if required.
