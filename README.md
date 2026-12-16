# WaveRust

![WaveRust logo](assets/waverust.png)

WaveRust is a native Rust editor for arranging original songs and local samples. It supports Apple Silicon macOS and 64-bit Windows.

The top menu organizes project, editing, transport, track and analysis commands. Use the Editor and Beat Maker tabs to switch workspaces.

## Make a remix

1. Choose **Import audio** or drop an audio file from Finder or Explorer onto the timeline. Drop over a track to insert at the marked time, or below the tracks to create a new track at that time. Multiple files dropped onto an existing track go end to end. Import reads mono and stereo WAV, MP3, FLAC, Ogg Vorbis and AAC in M4A/MP4. The first song is analyzed for a steady tempo and beat offset.
2. Choose a sample folder. Search its files, select one and click **Preview**. Add a track, click the timeline to position the playhead, then use **Insert at playhead**.
3. Drag clips across tracks or along the timeline. **Snap to beat** aligns the clip start with the detected grid. If the estimate is off, enter BPM to two decimal places and use **Analyze › Set beat at playhead**.
4. Click a clip to select it and place the playhead. Use **Edit** to split, trim either edge, copy, paste, duplicate or undo. Each track has gain, mute, solo and separate track and waveform colors.
5. Save a `.wave` project, or choose **Export WAV** to render a 48 kHz, stereo, 16-bit mix.

Use **Move** to drag clips. Shift-click clips to move them together, or click a track number to select all its clips and Shift-click more track numbers. Grab any selected clip to move the group. The waveform preview tracks the destination and a guide shows when a clip edge snaps. Hold Alt (Option on Mac) while dragging to bypass snapping. Use Left/Right for 1 ms nudges or Shift + Left/Right for 10 ms. Nudge keys can be reassigned in Settings.

Use **Select** to drag a time range on a track, or drag the ruler to select a range on the current track. Copy, cut, duplicate or delete a range, keep only the selected audio, or use ripple delete to close the gap on that track. Click a clip in either tool mode to select it. A split or trim uses the playhead inside the clip. Editing is available even when no steady tempo is detected.

In the timeline, Cmd-scroll on Mac or Ctrl-scroll on Windows zooms around the playhead. To anchor scroll zoom to the pointer instead, choose **Settings › Timeline › Zoom around › Mouse pointer**. Shift-scroll pans horizontally. Unmodified vertical scrolling moves through the tracks. The ruler reveals musical subdivisions as you zoom in. At sample zoom it shows sample numbers and individual points for both channels. **Fit** displays the selection or the whole project.

## Make a beat

Open **Beat Maker** and load the built-in kick, snare and hat kit or add samples from the library. Each row is a drum lane and each square is a sixteenth note. Use up to four bars, set per-lane gain and mute, and listen with **Loop pattern**.

Set the number of repetitions and choose **Place at editor playhead** to create ordinary audio tracks in the editor. The original pattern stays editable. To hear the new version in the arrangement, place it again. Saving the project keeps both the pattern and the placed clips.

Choose **Settings › Appearance › Theme** to switch between Light and Dark. Each theme stores its own timeline, grid, accent and playhead colors. Use **Settings** to change, clear and reset shortcut bindings. Set track and waveform colors in each track header. Muted tracks and tracks excluded by solo appear gray. Explicit mute still applies to soloed tracks.

Projects refer to audio files at their original paths. Keep the source files in place when reopening a project. Each file and the arrangement are limited to 30 minutes. A project can load up to 60 minutes of source audio in total. Tempo detection estimates a steady beat across up to two minutes, then refines the period between analysis steps to reduce grid drift. The grid moves when BPM changes and clip audio keeps its original speed.

## Build and run

Install Rust with Cargo. Windows needs the MSVC build tools. On macOS, install the Xcode command line tools.

```sh
cargo run --locked --release
```

On Apple Silicon, run `sh packaging/bundle-macos.sh` to create `target/dist/WaveRust.app`. On Windows, run `cargo build --locked --release` for `target/release/waverust.exe`.

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --locked
```
