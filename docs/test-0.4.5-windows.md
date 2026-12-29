# Windows acceptance for local 0.4.5

This checklist needs real Windows. Cross-compilation and PowerShell function tests
on macOS do not prove these device and GUI behaviors.

1. Run `WaveRust-Setup.exe`, cancel the first dialog and confirm no app installation
   was created. Run again and finish. Start WaveRust from the Start menu.
2. Change language, theme and monitor level. Restart. Confirm values survive under
   `%APPDATA%\WaveRust`.
3. Play user audio, open the Windows Volume Mixer and find WaveRust. Adjust/mute
   only WaveRust; other apps and an offline export must retain their own levels.
4. Check for updates. With local 0.4.5 and current published 0.4.4, expect up to date.
   Applying an actual newer release needs that release to exist. Close WaveRust
   when the updater asks. Verify settings and project paths after updating.
5. Install optional download tools. Interrupt the download or disconnect the
   network, then retry. A prior working tool directory must remain usable. Stem
   setup downloads its private Python, packages and model; test separation offline
   after setup completes.
6. Extract the portable ZIP. Create `portable.txt` beside its EXE, start it and
   confirm its `WaveRust` subfolder receives settings. Keep the existing AppData
   copy until the switch has been checked.
7. Uninstall using Windows Apps settings. Confirm only the application and its
   Start menu entry are removed. Projects, AppData and portable copies must remain.

Local automated evidence: 96 Rust tests including synthetic stem separation,
MP3 encoding and live GitHub release metadata; PowerShell syntax, activation,
rollback, backup protection, wrong checksum and offline-download fixtures;
macOS setup cancellation and process cleanup; private Python installation,
model download and an offline cached model load. Windows native acceptance is pending.
