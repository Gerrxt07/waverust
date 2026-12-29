# WaveRust

<img src="assets/waverust.png" width="160" height="160" alt="WaveRust logo">

WaveRust is a native Rust editor for arranging songs and audio files. It supports Apple Silicon macOS and 64-bit Windows.

The top menu organizes project, editing, transport, track and analysis commands. The arrangement timeline is the editing workspace, with Settings in the top menu bar.

## WaveRust 0.4.4

- **Settings → General → Single-track stems** collapses a song’s stem tracks under
  its source track. Click the stem count to expand the children. Collapse changes
  only the visible rows. Drag a collapsed song horizontally to move its stems
  with it. Group gain and pan adjust children relative to their own
  values. Group mute and solo apply to the child tracks. The original 0.4.3 stem
  layout is recognized if the four tracks still have their original names and ranges.
- Open **Tools → Sample Builder**. Choose your own kick or other one-shot, set
  steps, and preview the pattern in the song. Choose the project grid or set a
  tempo for the song at the selected start. Timing offset adjusts placement in
  milliseconds. **Insert editable clips** adds one track per active sample, with
  editable clips for every step and one undo for the insertion.
- The interface language also applies to the editor menus, transport, timeline,
  effects, the sample builder and file dialogs.

## WaveRust 0.4.3

- Open track and clip effects from the **FX** button on any track. Adjust EQ and dynamics in a window that stays open during editing.
- Settings now have a sidebar, descriptions for General options, English and German text, and shortcuts grouped by task.
- Choose Light, Dark, Midnight, Forest or Sand. Each theme keeps its own timeline colors.
- Configure playhead following, automatic tempo detection on import, the stereo meter and the beat grid behind clips.

## WaveRust 0.4.2

- Choose **File → Direct Download…**, paste a link, then click **Download to new track**. WaveRust adds the audio at the start of a new track and keeps the file for reopening the project.
- The macOS app and Windows ZIP bundle yt-dlp and Deno. On Windows, extract the full ZIP and keep the `tools` folder next to `WaveRust.exe`.
- Use individual YouTube or SoundCloud links, or direct links to supported audio files. Only download audio you have permission to download. Each import is limited to one compatible item, two hours and 512 MiB.

## WaveRust 0.4.1

- Settings are grouped into General, Audio, Export, Appearance and Shortcuts.
- File imports can start from either side of the window.
- Press **M** to switch between Move and Select. Use **Edit → Merge clips** to combine clips on one track.

## WaveRust 0.4.0

- Arrange sets up to two hours long with up to eight hours of source audio per project.
- Stretch and pitch clips, fade selected ranges, and crossfade across tracks.
- Use three-band EQ, compression and limiting per track. Master compression and limiting also work across the whole mix.
- Rename individual clips, choose beat or bar snapping independently of clip-edge snapping, and adjust an existing fade at its handle.
- The release includes the new icon and splash screen, consistent faders and optional interface motion.

## Make a remix

1. Choose **Import audio** or drop an audio file from Finder or Explorer onto the timeline. Drop over a track to insert at the marked time, or below the tracks to create a new track at that time. You can drag across the track list from the left. With track-list cancellation enabled, releasing there cancels the import. Multiple files dropped onto an existing track go end to end. Import reads mono and stereo WAV, MP3, FLAC, Ogg Vorbis and AAC in M4A/MP4. The first song is analyzed for a steady tempo and beat offset.
2. Drag clips across tracks or along the timeline. **Tracks → Snap to grid** aligns the clip start with beats or bars. **Tracks → Snap to clip edges** independently snaps to neighboring clips or the playhead. If the estimate is off, enter BPM to two decimal places and use **Analyze › Set beat at playhead**.
3. Click a clip to select it and place the playhead. Use **Edit** to split, trim either edge, copy, paste, duplicate or undo. Each track has gain, mute, solo and separate track and waveform colors.
4. Save a `.wave` project, or choose **File → Export Audio…** to render the mix.

Press **M** or use **Move / Select** in the toolbar to switch tools. **Move** lets you drag a clip from anywhere. In **Select**, drag the clip header to move it or drag the waveform to select time. Shift-click clips to move them together, or click a track number to select all its clips and Shift-click more track numbers. Grab any selected clip to move the group. The grabbed clip lifts above its destination and tilts with pointer movement. The outline below shows the exact drop position and a guide marks snapping. Hold Alt (Option on Mac) while dragging to bypass snapping. Use Left/Right for 1 ms nudges or Shift + Left/Right for 10 ms. Nudge keys can be reassigned in Settings.

Select a clip and choose **Edit → Rename clip** to label it independently of the audio filename.
In **Move** mode the clip's context menu also offers renaming. Clear the custom name to show the filename again.

Use **Edit → Merge clips** after Shift-clicking clips on one track or marking a range
that touches at least two clips. The command merges the complete clips. Contiguous
pieces of one source with matching edits can rejoin directly. Other selections
are combined automatically as project media with clip effects and gaps included. Undo
restores the original clips, and track and master effects continue to apply.

Use **C** and **V** or the standard clipboard shortcuts to copy and paste audio outside text fields.

Use **Select** to drag a time range on a track, or drag the ruler to select a range on the current track. Copy, cut, duplicate or delete a range, keep only the selected audio, or use ripple delete to close the gap on that track. Click a clip in either tool mode to select it. A split or trim uses the playhead inside the clip. Editing is available even when no steady tempo is detected.

In the timeline, Cmd-scroll on Mac or Ctrl-scroll on Windows zooms around the playhead. To anchor scroll zoom to the pointer instead, choose **Settings › General › Zoom around › Mouse pointer**. Shift-scroll pans horizontally. Unmodified vertical scrolling moves through the tracks. The ruler reveals musical subdivisions as you zoom in. At sample zoom it shows sample numbers and individual points for both channels. **Fit** displays the selection or the whole project.

## Make a beat

Projects created with the older Beat Maker workspace still open: their pattern data and any audio tracks placed from the pattern are preserved and editable as ordinary clips on the timeline.

Use **Settings → Appearance → Interface animations** to turn off animated transitions and feedback.
The timeline cursor, selection boundaries and drag targets always follow the current edit position.

Choose **Settings › Appearance › Theme** to switch between Light and Dark. Each theme stores its own timeline, grid, accent and playhead colors. Use **Settings** to change, clear and reset shortcut bindings. Set track and waveform colors in each track header. Muted tracks and tracks excluded by solo appear gray. Explicit mute still applies to soloed tracks.

Projects refer to audio files at their original paths. Keep the source files in place when reopening a project. Each file and the arrangement are limited to 120 minutes. A project can load up to eight hours of source audio in total. Tempo detection estimates a steady beat across up to two minutes, then refines the period between analysis steps to reduce grid drift. Changing project BPM moves the grid. To match a clip to a different tempo, use Stretch and pitch.

## Audio engine

In **Settings → Audio**, choose a device, select the system default or a fixed
buffer size, and enable loop playback. If a device disconnects, reconnect it or
choose another device, then start playback again.

Playback and WAV export share the 48 kHz stereo project mix. Symphonia reads
WAV, MP3, FLAC, Ogg Vorbis and AAC in M4A/MP4 containers. Mono imports are copied to
both channels. Rubato converts other sample rates to the project rate.
The storage API offers fast and high-quality conversion and returns the original
rate, channel count, title and artist when available. Hound writes 16-bit stereo WAV.

The CPAL capture API provides mono/stereo input frames and tracks dropped frames.
Recording controls and disk recording are tracked separately in the roadmap.

```sh
cargo bench -p waverust-audio --bench mix --locked
cargo bench -p waverust-audio --bench mix --locked -- --device
```

The first command measures median and p99 mixer render time per 512-frame block.
The second plays silence on the default output and reports time to the first
callback, CPAL's callback-to-device timing estimate, and underrun callbacks.
The device timing estimate excludes the mixer queue and is not end-to-end latency.

## Mixing and clip effects

The **Monitor volume** slider in **Settings → Audio** applies to monitoring.
Audio export uses track and clip settings.

The stereo peak meter in the top transport bar shows playback level in dBFS
after monitoring volume. It briefly shows **CLIP** when playback crosses 0 dBFS.

Under **Tracks → Master dynamics**, enable the compressor to reduce loud passages
and the limiter to cap peaks on the combined mix. Adjust the compressor threshold
and ratio and the limiter ceiling. Both apply in playback and audio export and are
saved with the project. The limiter controls sample peaks.

Click **FX** on a track header to open its effects window. The **Track** tab has
a three-band EQ, compressor and limiter. The window stays open as you adjust
effects. Track effects process the clips together, after clip effects, gain and pan
and before the master stage. Track effects are saved in the project and apply in
preview and audio export.

In **Move** mode, drag a top corner to create a clip fade. Grab the square at
the top of the fade line to change its length later.

Open the track’s **FX → Clip** tab and choose a clip for gain, reverse, silence, fade curve,
spectral noise reduction, and a three-band EQ. The EQ controls low, mid and high
bands with transitions near 250 Hz and 2.5 kHz. Clips keep their original audio. Undo restores
the previous project settings. With a time range selected, peak normalization,
gain changes and silence split overlapping clips on the selected track so only
the range changes. **Insert silent clip** fills a range without a source file.

To reduce stationary noise, select a noise-only part of the source and capture
its profile. Apply the profile to a clip and adjust **Noise reduction** while
playing. Expand **Noise spectrum** to inspect the profile. A controlled test
with added tonal noise is not a substitute for listening to your own material.

```sh
cargo bench -p waverust-dsp --bench tempo --locked
```

## Stem separation

Right-click an audio clip or select it and choose **Edit → Separate into stems**.
WaveRust uses Demucs HTDemucs locally to create **Vocals**, **Drums**, **Bass**
and **Other** tracks below the source track, aligned to the selected clip. It processes the trimmed
clip with its clip effects, then mutes the original clip. Undo removes the four
tracks and restores the original. Use **Cancel** while processing. Clips up to
20 minutes are supported.

The first run downloads the model from the Demucs model host. Processing uses
local audio and uses one pass per clip. On Apple Silicon, the managed runtime
uses the GPU for clips of 45 seconds or longer when it is available. If GPU
processing fails because of the device, WaveRust retries on the CPU. Separation
time and quality depend on the computer and the audio.

Install the runtime once with Python 3.12:

**macOS**

```sh
runtime="$HOME/Library/Application Support/WaveRust/Stem Separation"
python3.12 -m venv "$runtime"
"$runtime/bin/python" -m pip install demucs==4.0.1 torch==2.8.0 torchaudio==2.8.0 soundfile
```

**Windows PowerShell**

```powershell
$runtime = Join-Path $env:APPDATA 'WaveRust\Stem Separation'
py -3.12 -m venv $runtime
& "$runtime\Scripts\python.exe" -m pip install demucs==4.0.1 torch==2.8.0 torchaudio==2.8.0 soundfile
```

WaveRust also recognizes an installed `demucs` executable on PATH.
See the [Demucs project](https://github.com/adefossez/demucs) for model details.

## Stretch, pitch and crossfade

Open the track’s **FX → Clip** tab, choose a clip and expand **Stretch and pitch**. Set length as a
percentage of the current clip and pitch in semitones. For example, to fit
138 BPM into a 142 BPM grid, set length to approximately 97.18% and pitch to 0.
Choose **Render to new WAV…** and save to a new filename. WaveRust replaces the
clip in place after rendering, keeps its effects and scales its fade handles.
Undo restores the original clip. The project references the rendered WAV when
saved, so keep that file with your other sources.

To fade a time selection, use **Select** to mark audio on a track. Then choose
**FX → Clip → Timeline selection** and click **Fade in** or **Fade out**. A single
linear fade spans the whole selection, even across clips or gaps. Undo
restores the previous mix.

To crossfade across tracks, overlap the outgoing clip's end with the incoming
clip's start. Shift-select both and use **FX → Clip → Crossfade**.
WaveRust sets both fade handles to the overlap length. Adjust the handles to
fine-tune the transition.

## Move or relink a project

Use **File → Save portable copy** to write a `.wave` file with a sibling
`WaveRust-audio-…` folder. Move both together. Use **File → Open and relink audio**
to select a replacement folder. WaveRust matches missing sources by exact
filename. Save the reopened project to keep the new paths.

WaveRust 0.3.2 reads schema 1 and saves schema 2 with support for paths relative
to the project folder. Use a portable copy when sharing a project across computers.

## Recover a project

WaveRust writes a separate recovery snapshot every 30 seconds while a project has
unsaved edits. Use **File → Recover latest autosave** and then **Save** to choose
a destination for the recovered project. **Settings → General → Project files** controls
recovery snapshots and can keep the previous save as a sibling `.wave.bak` file.
The project stores track mixer settings and its monitoring master level.

## Audio export

Choose the format and tracks in **Settings → Export**, then use
**File → Export Audio…**. WAV supports 44.1, 48, 88.2 and 96 kHz, with 16-bit PCM,
24-bit PCM or 32-bit float. Dither applies only to integer PCM. MP3 uses 320 kb/s
at 44.1 or 48 kHz and requires FFmpeg with the
[libmp3lame encoder](https://ffmpeg.org/ffmpeg-codecs.html#libmp3lame) on PATH.
On macOS, WaveRust also looks in the usual Homebrew bin folders. On Windows,
restart WaveRust after adding the folder containing `ffmpeg.exe` to PATH.
Both formats support mono or stereo.

**Mix** follows project mute and solo. **All tracks separately** and **Selected
tracks separately** make one file per included track in a new `WaveRust-Tracks-…`
folder. Selected tracks are checked in the Export settings. Separate files
include muted tracks when chosen, preserve timing, and share the full timeline
length or the selected time range. Clip, track, and master effects are applied
when rendering each file.

**Auto export level** is on by default. It measures each rendered file, aims for
−18 dBFS RMS on active audio, and boosts by at most 6 dB. It lowers gain as
needed to keep sample peaks at or below −2 dBFS before encoding. Turn it off
when you need to preserve the level differences between separate tracks.

The status bar shows progress and offers cancellation. If a render exceeds
0 dBFS with auto level off, WaveRust asks before keeping the export. If a WAV
would exceed 4 GiB, use a lower sample rate or bit depth, or export in parts.

## Disk audio cache

WaveRust decodes and resamples imported audio in a background job into temporary
disk files. The project keeps its original source paths and rebuilds the cache
when reopened. Waveform peaks are built in the same job. The playback worker
reads and renders source blocks ahead of time, while the audio callback consumes
the existing ring buffer.

Set **Settings → Audio → Audio cache in RAM** to limit the shared decoded-block cache in RAM.
This budget covers cached source blocks. Waveform peaks, analysis windows and
the playback ring use separate memory. Eight hours of decoded stereo source audio
can use about 11 GB of temporary disk space.

## Edit history

Undo and redo store project and mixer settings. A continuous slider or drag uses
one history step. Set **Undo / redo steps** in Settings (0 disables history).
History uses bounded snapshots of edit metadata, which preserve stable IDs and
sharing of the source audio. A command log would require invertible operations
for imports, multi-clip moves and range splits. Snapshot history remains the
simpler design while the history is short. Direct microphone recording still
requires the recording workflow. Imported takes participate in history.

## Build and run

Install Rust with Cargo. Windows needs the MSVC build tools. On macOS, install the Xcode command line tools.

```sh
cargo run --locked --release
```

On Apple Silicon, run `sh packaging/bundle-macos.sh` to create `target/dist/WaveRust.app`. For Windows, build the release EXE and pass it to `sh packaging/bundle-windows.sh path/to/waverust.exe` to make the ZIP. Packages are slim by default. Set `WAVERUST_BUNDLE_TOOLS=1` to also bundle pinned download tools with checksum verification. The Windows script also produces `WaveRust-Setup.exe`.

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --locked
```

## 0.4.5 local test build

The workspace bar now offers **DAW · sample painting** with sample folders,
sixteenth-note arrangement painting and right-click clip removal. Clip FX adds
transient detection/snapping, kick replacement, warp markers and stereo polarity
and timing controls. Track FX supports isolated VST3 effect chains with a generic
parameter view. The transport can loop a selected region.
See the [DAW workspace guide](docs/daw-workspace.md) for controls and test limits.

The transport includes a monitor volume fader beside the stereo meter. It shares
its value with Settings and changes playback immediately without changing export levels.

Settings already persist in `%APPDATA%\WaveRust` on Windows. To opt into portable
storage, create an empty `portable.txt` beside the executable. Settings and managed
app data then use the `WaveRust` subfolder beside that executable. Copy existing
settings and managed app data from AppData before switching; removing the marker
restores the AppData location. The application folder must be writable in portable mode.

The transport Metronome button toggles a playback-only click on the project beat
grid. Audio settings offer the same switch and a separate click level. The first
beat of each four-beat bar is accented. Tempo changes, seeks and loops use project
positions; the click is excluded from all offline exports.

Clip FX offers **Stretch and pitch → Apply to clip**. WaveRust prepares the sound
in a cancellable background job and swaps it into playback. No export dialog is
needed. It retains the original source and parameters in the project, including
portable saves. Large clips take time to prepare; this is not a continuous audio
callback time-stretch engine.

Windows setup is available as `WaveRust-Setup.exe` or `WaveRust.exe --install`.
It installs per user, creates a Start menu entry and supports uninstall without
removing projects or AppData. Settings → General includes release checking and
an update wizard for installed Windows copies. Close WaveRust before applying an
update. Updates are staged, verified using the official GitHub asset digest and
activated with rollback on file activation failure. macOS users replace the app
with the newer published app package after checking for updates.

Settings → General → Optional features installs download tools or the stem
runtime only after user choice. Downloads require internet. Stem setup installs
its own Python with uv, Demucs 4.0.1, PyTorch/torchaudio 2.8.0 and the htdemucs
model; size depends on platform and can exceed 1 GB on Windows. The model and
runtime remain available offline after setup. uv 0.14.0 bootstraps the private
Python; its archive and the Deno/yt-dlp downloads are pinned and checksum-checked.
Python and Python packages are fetched from their standard upstream repositories.
These components remain outside the application bundle and user projects.

The 0.4.5 Windows package is cross-built on macOS. Native Windows setup, audio
mixer behavior and GUI acceptance still require Windows testing. Setup activation
and rollback are also exercised by `packaging/test-maintenance.ps1` without GUI.
