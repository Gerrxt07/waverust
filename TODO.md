# WaveRust TODO

## Native wxDragon interface

- [ ] Port the editor shell to wxDragon from the [native prototype](prototypes/wxdragon), with the existing audio engine and project format.
- [ ] Port the timeline, sample library, themes and keyboard settings.
- [ ] Verify playback, file drops, editing and project round trips on Apple Silicon and Windows before switching the default interface.

## Editor and workflow

- [ ] Remove the separate Beat Maker mode and its UI. Keep the audio timeline as the main editing workspace.
- [ ] Add adjustable clip snapping. Let users enable or disable snapping and choose whether clips snap to other clips, overlap automatically, or both.
- [ ] While snapping is enabled, let users hold Option on macOS or Alt on Windows to move a clip freely. Preserve intentional overlaps after the modifier is released; do not snap the clip back.
- [ ] Add an easy new track drop target. Let users drag a clip created by splitting another clip onto “Drop audio to create a track” to move it to a new track.
- [ ] Add subtle UI motion for track and clip actions. Animate drag and drop with clear floating and placement feedback, including small transitions for selection and other common edits.
- [ ] Move the “+ Track” button below the last track in the left track list.
- [ ] Improve audio file drop placement. Let users add a file as a new track at the start of the timeline or at the exact drop position, while keeping free placement.
- [ ] Allow users to cancel a file drop by moving the pointer into the far-left track-list area, including when dropping near timeline start. A cancelled drop must not insert the file.
- [ ] Allow track reordering by dragging a track header up or down. Show the insertion point while dragging and renumber tracks after the move.
- [ ] Remove the top-right Import Audio, Export WAV and Settings controls. Put Settings in the top menu bar beside Tracks, Tools and Analyze; keep import and export available from suitable menus.
- [ ] Add feature settings for clip snapping, automatic overlap, the Option/Alt free-move modifier, new-track drop behavior, drag-and-drop placement and cancellation, track reorder feedback, and UI animation level. Save these settings between launches.

## Audio levels

- [ ] Add a master volume slider at the top of the editor, styled like Audacity's level control. Set its range from −60 dB to 0 dB and update playback level while the user moves it.
- [ ] Show a live master output meter beside the master volume slider. Mark clipping clearly and make peak level visible during playback.
- [ ] Replace each track's Gain control with a volume slider in decibels, ranging from −20 dB through 0 dB (normal level) to +20 dB. Use discrete steps and show the current value.
