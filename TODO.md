# WaveRust TODO

## 1. Architecture and modularization

- [ ] Convert WaveRust into a modular Cargo workspace.
- [ ] Create `waverust-core` for session, track, clip and editing data models.
- [ ] Create `waverust-app` for application state, commands, events and coordination.
- [ ] Create `waverust-audio` for playback, recording, mixing and transport.
- [ ] Create `waverust-dsp` for audio effects, resampling and analysis.
- [ ] Create `waverust-storage` for project persistence, audio decoding, encoding and caching.
- [ ] Create `waverust-ui` for the native graphical interface.
- [ ] Fully decouple the audio engine and editing logic from the graphical interface.
- [ ] Remove GUI-specific dependencies from the core, storage, DSP and audio crates.
- [ ] Split the existing large `app.rs` and `ui.rs` files into smaller modules.
- [ ] Introduce stable track and clip identifiers instead of relying exclusively on vector indices.
- [ ] Establish clear interfaces between application state, audio processing and UI components.
- [ ] Preserve existing project compatibility and functionality throughout the migration.
- [ ] Support headless testing of the audio engine and editing operations.

## 2. Audio libraries and engine

- [ ] Gradually replace Rodio with dedicated audio libraries.
- [ ] Integrate `cpal` for direct audio input and output.
- [ ] Integrate `symphonia` for audio decoding and metadata extraction.
- [ ] Replace the manually implemented WAV writer with `hound`.
- [ ] Integrate `rubato` for configurable, high-quality sample rate conversion.
- [ ] Implement mono and stereo channel conversion independently of Rodio.
- [ ] Integrate `rtrb` for real-time-safe communication between audio and application threads.
- [ ] Integrate `rustfft` or `realfft` when implementing spectral DSP features.
- [ ] Retain `serde`, `serde_json` and `tempfile`.
- [ ] Retain and improve the existing custom mixing engine.
- [ ] Remove Rodio after playback, decoding and resampling replacements are verified.
- [ ] Avoid memory allocations, blocking locks and file operations inside audio callbacks.
- [ ] Move expensive resource creation and destruction outside the real-time audio thread.
- [ ] Implement configurable audio buffer sizes.
- [ ] Support audio device selection.
- [ ] Handle audio device disconnections and configuration changes.
- [ ] Implement sample-accurate playback positioning.
- [ ] Support seamless looping.
- [ ] Handle buffer underruns and overruns gracefully.
- [ ] Keep playback and offline rendering consistent.
- [ ] Add audio engine performance and latency benchmarks.

## 3. Native wxDragon interface

- [ ] Port the editor shell to wxDragon from the existing native prototype.
- [ ] Port the timeline, sample library, themes and keyboard settings.
- [ ] Port native menus, toolbars and status indicators.
- [ ] Implement custom timeline and waveform drawing.
- [ ] Implement high-DPI and Retina display support.
- [ ] Verify playback, file drops, editing and project round trips on Apple Silicon and Windows.
- [ ] Switch the default interface to wxDragon after feature parity is achieved.
- [ ] Remove egui and eframe after completing the migration.
- [ ] Evaluate `wgpu` only if profiling identifies a significant rendering bottleneck that requires GPU acceleration.

## 4. Editor and workflow

- [ ] Remove the separate Beat Maker mode and its UI.
- [ ] Keep the audio timeline as the main editing workspace.
- [ ] Preserve compatibility with previously saved Beat Maker projects and placed audio clips.
- [ ] Add adjustable clip snapping.
- [ ] Allow users to configure beat snapping, clip-edge snapping and automatic overlaps independently.
- [ ] Allow Option on macOS and Alt on Windows to temporarily bypass snapping.
- [ ] Preserve intentional overlaps after the modifier is released.
- [ ] Add an easy new-track drop target.
- [ ] Allow existing clips to be dragged onto the new-track drop target.
- [ ] Add subtle UI motion for track and clip actions.
- [ ] Animate drag-and-drop operations with clear floating and placement feedback.
- [ ] Add small transitions for selection and common editing operations.
- [ ] Move the "+ Track" button below the last track in the track list.
- [ ] Allow imported files to be placed at the timeline start or exact drop position.
- [ ] Allow file drops to be cancelled by moving the pointer into the far-left track-list area.
- [ ] Ensure cancelled file drops do not import audio.
- [ ] Allow track reordering by dragging track headers.
- [ ] Show the track insertion point while dragging.
- [ ] Renumber tracks after reordering.
- [ ] Remove the top-right Import Audio, Export WAV and Settings controls.
- [ ] Move Settings into the top menu bar beside Tracks, Tools and Analyze.
- [ ] Keep import and export available through appropriate menus.
- [ ] Persist snapping, overlap, drag-and-drop, cancellation, track-reorder and animation preferences.
- [ ] Add optional automatic crossfades for overlapping clips.
- [ ] Add adjustable fade handles directly to clips.

## 5. Audio recording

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

## 6. Mixing and audio levels

- [ ] Add a master volume slider ranging from −60 dB to 0 dB.
- [ ] Update master playback volume continuously while adjusting the slider.
- [ ] Add a live master output meter.
- [ ] Clearly display clipping and peak levels.
- [ ] Measure clipping before applying final output clamping.
- [ ] Replace track gain controls with volume sliders ranging from −20 dB to +20 dB.
- [ ] Use discrete decibel steps and display the current value.
- [ ] Update project validation to support the new gain range.
- [ ] Add live per-track level meters.
- [ ] Add stereo panning controls.
- [ ] Add individual clip gain controls.
- [ ] Support real-time gain, mute, solo and pan changes during playback.
- [ ] Preserve floating-point headroom throughout internal audio processing.
- [ ] Apply appropriate final output clipping protection.
- [ ] Add short gain ramps to prevent clicks during sudden parameter changes.
- [ ] Define whether master gain affects monitoring, export or both.

## 7. DSP and audio effects

- [ ] Implement a modular DSP processing interface.
- [ ] Keep audio effects non-destructive wherever possible.
- [ ] Add per-clip effect parameters.
- [ ] Add real-time effect previews.
- [ ] Integrate audio effects into undo and redo history.

### Basic effects

- [ ] Add peak normalization.
- [ ] Add configurable normalization targets in dBFS.
- [ ] Add amplification and attenuation for clips and selected ranges.
- [ ] Add fade-in and fade-out.
- [ ] Add linear and logarithmic fade curves.
- [ ] Add adjustable crossfades.
- [ ] Add silence generation.
- [ ] Add audio reversal.

### Noise reduction and spectral processing

- [ ] Implement FFT-based frequency analysis using RustFFT or RealFFT.
- [ ] Implement windowing and overlap-add processing.
- [ ] Add noise profile capture from a selected audio range.
- [ ] Implement spectral noise reduction.
- [ ] Add configurable noise reduction strength.
- [ ] Add noise reduction preview.
- [ ] Evaluate a dedicated speech-denoising library if needed.
- [ ] Test noise reduction against speech, music and mixed recordings.
- [ ] Prevent excessive spectral artifacts and unintended signal degradation.

### Audio analysis

- [ ] Retain the existing BPM and beat detection algorithms.
- [ ] Benchmark existing tempo detection before changing it.
- [ ] Evaluate FFT-based onset detection if it improves accuracy.
- [ ] Add optional spectral visualization.

## 8. Waveform rendering and performance

- [ ] Preserve sample-accurate waveform rendering.
- [ ] Implement multi-resolution waveform peak caches.
- [ ] Store separate minimum and maximum waveform peaks.
- [ ] Support independent left and right channel waveform rendering.
- [ ] Render only visible timeline regions.
- [ ] Cache waveform geometry where beneficial.
- [ ] Avoid unnecessary timeline redraws.
- [ ] Generate waveform caches asynchronously.
- [ ] Implement disk-backed audio storage and block caching.
- [ ] Decode and resample long audio files incrementally.
- [ ] Prefetch audio data before it is required by the audio callback.
- [ ] Avoid loading every complete audio source into RAM.
- [ ] Implement configurable memory and cache limits.
- [ ] Reevaluate the current 30-minute arrangement and 60-minute source-audio limits.
- [ ] Benchmark large projects containing many tracks and clips.

## 9. Project format and storage

- [ ] Retain the custom `.wave` project format.
- [ ] Introduce explicit project schema migrations.
- [ ] Support relative audio file paths.
- [ ] Add missing-file detection and relinking.
- [ ] Add a portable project mode that includes source audio files.
- [ ] Preserve original audio files during all editing operations.
- [ ] Persist clip gain, fades and DSP effect settings.
- [ ] Persist track and master mixer settings.
- [ ] Add automatic project saving.
- [ ] Add crash recovery.
- [ ] Add optional project backups.
- [ ] Preserve atomic project saving.
- [ ] Validate project files before loading audio resources.
- [ ] Verify compatibility with projects created by earlier WaveRust versions.

## 10. Import and export

- [ ] Preserve existing WAV, MP3, FLAC, Ogg Vorbis and AAC import support.
- [ ] Add audio metadata extraction.
- [ ] Improve handling of invalid or corrupted audio files.
- [ ] Add import and export progress indicators.
- [ ] Support cancellation of long-running operations.
- [ ] Add configurable WAV sample rates.
- [ ] Add 16-bit, 24-bit and 32-bit floating-point WAV export.
- [ ] Add optional dithering for integer PCM export.
- [ ] Add mono and stereo export options.
- [ ] Add export of selected tracks and timeline ranges.
- [ ] Evaluate FLAC export.
- [ ] Evaluate MP3 and Ogg Vorbis export using dedicated encoders.
- [ ] Add clipping warnings before export.
- [ ] Keep offline rendering independent of the selected playback device.

## 11. Undo and redo

- [ ] Preserve existing undo and redo functionality during refactoring.
- [ ] Move history management into the core editing architecture.
- [ ] Evaluate command-based undo and redo instead of complete session snapshots.
- [ ] Group continuous drag and slider operations into single undo steps.
- [ ] Add configurable history limits.
- [ ] Ensure effects, recordings and mixer changes support undo and redo.
- [ ] Test undo and redo across track reordering and clip movement.

## 12. Testing and quality assurance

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

## 13. Future optional features

- [ ] Evaluate time stretching without changing pitch.
- [ ] Evaluate pitch shifting without changing duration.
- [ ] Add a spectrogram view.
- [ ] Evaluate equalizer and compressor effects.
- [ ] Evaluate loudness normalization based on LUFS.
- [ ] Evaluate GPU-accelerated waveform rendering if required.
