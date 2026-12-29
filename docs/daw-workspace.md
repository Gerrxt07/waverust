# WaveRust 0.4.5: DAW workspace and clip timing

This is a local test build. The new controls use the same tracks, clips, history
and project format as the audio editor. Older projects open with the new options
disabled or empty. Save a separate copy before opening a new project in an older
WaveRust version: older versions do not preserve these new effect fields.

## Paint samples into the arrangement

Choose **DAW · sample painting** in the workspace bar below the transport.
Choose **Add folder…** in the sample library. The folder list and workspace choice
persist in settings. Refresh rescans the folders; removing a folder removes only
its library entry. Files on disk are kept.

Click a sound in the library to load it, then use **Add track** or an existing row.
Left-click the arrangement to place a normal editable clip. Right-click a clip to
remove it; right-clicking its grid cell also removes a short sample placed there.
Undo restores it. A click at an occupied sample/start does not create duplicates.
The grid uses sixteenth notes at the project tempo and beat offset. The 2/4/8/16
bar buttons change the visible span; arrows page through the song.

Alt-click a clip to open its clip effects. Double-click a track header to open
track effects. Switch to **Audio editor** for the existing move, trim, split and
range-editing tools. Both workspaces edit the same project.

Scanning runs in the background, skips symlinks, and is bounded to 64 roots,
16 nested levels and 10,000 files/directories. Samples decode only when selected.
The library accepts WaveRust's usual audio formats and supports name filtering.

## Transient snapping and kick replacement

Open clip FX, then **Transients and kick replacement**. Adjust **Threshold** and
the minimum distance between hits. **Analyze transients** finds broadband attacks;
**Analyze kick hits** emphasizes low-frequency attacks. The resulting markers are
saved in the clip and drawn on both timelines. Detection uses 2.5 ms analysis hops.

Enable **Snap to transients** together with the main snap switch. Moving a clip
or painting a sample can snap its start to a nearby marker. Disable snapping for
free placement; Alt-drag in the audio editor also bypasses snapping.

**Choose replacement kick…** creates a sample track at the detected hits, with
one undo for the operation. Audition and adjust the detector first. To replace a
kick completely, use an isolated kick source. **Mute entire source clip** mutes
that entire clip after insertion; it does not remove kick frequencies from a full
song or preserve the other sounds inside that muted clip. Replacement samples are
limited to 30 seconds, with at most 20,000 triggered clips per operation.

## Warp markers

In clip FX, expand **Warp markers**. Place the playhead inside the clip and choose
**Add at playhead**. Drag an anchor's target time to align that source point with
the intended time. **Apply warp** prepares the audio in a cancellable background
job. The original source, pitch and marker map stay editable and are saved with
the project, including portable project copies. Undo restores the previous clip.

Markers must stay in order. A clip supports at most 64 markers; each segment must
remain between 25% and 400% of its source duration. Endpoints represent the whole
source and output duration. **Reset markers**, then **Apply warp**, removes the
internal timing changes while keeping the current total length. Stretch and pitch
still control the overall duration and pitch. Cutting a warped clip preserves the
audible result of each cut; the cut pieces use their rendered audio as their new
source. This is background rendering, not continuous real-time elastic audio.

## Phase and polarity

Clip FX offers separate left/right polarity inversion and sample delays from
-2048 to +2048 samples per channel. Positive values delay that channel; negative
values advance it. The shift is bounded to the clip's trimmed source, with silence
at the exposed edge. These settings affect playback and export and support undo.

## Loop region

Drag the ruler to select a time range. **Loop selection** stores that range and
enables looping. **Clear loop** returns looping to the whole arrangement. The
normal Loop toggle controls playback. The range is saved with the project and can
extend past the last clip, playing silence until the loop boundary. Offline export
keeps its selected export range and does not repeat the playback loop.

## VST3 track effects

Open a track's FX window and expand **VST3 effects**. Select an installed `.vst3`
file, or use **Choose VST3 bundle…** for macOS or Windows bundle folders. Only audio effects are
supported. A track supports up to eight slots. Edit normalized parameters, bypass,
remove or move a slot up, then choose **Apply effect chain**. These changes support
undo. WaveRust provides a generic parameter view; vendor editor windows and VST
instruments are not included.

Plugins run in separate helper processes provided by the WaveRust executable.
The host uses pinned `vst3-host` 0.13.0 under the MIT license, with its process
isolation feature and without its separate audio/UI dependencies. No third-party
plugin binaries are shipped. Initial opaque plugin state and explicit parameter
values are saved in the project; the plugin installation is referenced by path
and must remain available. Portable project saves copy audio, not plugins. Open
projects and load plugins only from trusted sources: process isolation is not an
operating-system security sandbox.

Playback and export share the effect chain and compensate reported latency up to
two seconds per chain. If latency changes during processing, playback reports an
error and the chain must be reapplied. Missing or failed plugins report an error.
Effect tails are rendered only inside the chosen timeline/export range.

## Validation and platform limits

101 standard tests pass; five opt-in tests are skipped in that run. Two of those
VST3 tests pass separately through the packaged helper. Formatting, strict
workspace Clippy and package/signature checks pass. The dependency audit reports
no known vulnerability and four existing unmaintained warnings; dependency
license/source checks pass.

The automated checks cover sample scanning, left/right arrangement clicks and
undo, kick insertion, warp project roundtrips, clip polarity/delay, loop boundaries
and silence past the last source. Two real VST3 fixtures run through the isolated
helper: a gain effect and a 32-sample delay effect verify parameters and wet/dry
alignment. These fixtures are local test data and are not distributed.

The macOS app started in a native window. That check exposed a missing workspace
bar in the editor; its placement was fixed. The follow-up native click test was
blocked because the Mac was locked. Windows binaries are cross-built on macOS;
native Windows audio, installer and third-party plugin compatibility still need
testing. Synthetic DSP checks do not establish sound quality on every song.
