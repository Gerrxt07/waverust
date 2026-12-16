[OUTCOMES]
- 2026-12-16T19:27:00+01:00 [CODE] Created WaveRust's native Rust remix editor, including local sample browsing, arrangement, beat detection, project storage and WAV rendering.
- 2026-12-16T20:25:00+01:00 [CODE] Added a light editor, original logo, time range edits and a step sequencer with a built-in drum kit. Patterns can be placed as ordinary arrangement tracks and reopen with the project.
- 2026-12-16T19:27:00+01:00 [DECISIONS] Project files reference original audio by absolute path. The tempo grid guides placement at original audio speed.
- 2026-12-16T20:42:00+01:00 [CODE] Added grouped clip and track moves, waveform previews, edge snapping, free movement and configurable millisecond nudges.
- 2026-12-16T20:57:04+01:00 [CODE] Separated the project menu from the workspace and transport toolbar. Tempo analysis now refines the beat period and phase across up to two minutes and displays BPM to two decimals.
- 2026-12-16T21:02:47+01:00 [CODE] Added saved Light and Dark themes with separate color settings, a compact desktop-style toolbar and a version label in the status bar.
- 2026-12-16T21:15:02+01:00 [CODE] Aligned track de-emphasis with playback mute and solo, added sample-detail waveform zoom and documented the wxDragon migration in TODO.md.
- 2026-12-16T21:29:58+01:00 [CODE] Fixed clip selection in Select mode and verified editing after a failed tempo estimate. Tempo detection can fall back to a steady section of the audio.
