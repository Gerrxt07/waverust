use crate::state::{MoveBy, Studio};
use std::collections::BTreeSet;
use waverust_core::{Action, Clip, ClipId, MAX_FRAMES, display_name};
use waverust_dsp as tempo;

pub struct TrackEdit {
    pub name: String,
    pub gain: f32,
    pub mute: bool,
    pub solo: bool,
    pub color: [u8; 3],
    pub waveform: [u8; 3],
}

impl Studio {
    pub fn store_undo(&mut self) {
        self.group.clear();
        self.drag = None;
        self.undo.push(self.session.clone());
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn undo_or_redo(&mut self, undo: bool) {
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(mut previous) = from.pop() {
            let (track_floor, clip_floor) = self.session.id_floors();
            previous.sync_id_floors(track_floor, clip_floor);
            previous.ensure_ids();
            to.push(std::mem::replace(&mut self.session, previous));
            if let Some(track_id) = self.track
                && self.session.track_index(track_id).is_none()
            {
                self.track = self.session.tracks.first().map(|t| t.id);
            }
            self.selected = None;
            self.group.clear();
            self.drag = None;
            self.range = None;
            self.dirty = true;
            self.refresh_beat();
            self.update_mix();
        }
    }

    pub fn snap(&self, frame: usize) -> usize {
        if self.preferences.snap {
            tempo::snap(frame, self.session.bpm, self.session.anchor)
        } else {
            frame
        }
    }

    pub fn insert_clip_at_row(&mut self, mut clip: Clip, row: usize, start: usize) -> ClipId {
        self.session.ensure_ids();
        clip.start = start.min(MAX_FRAMES - clip.length);
        let track_id = if row >= self.session.tracks.len() {
            self.session.add_track(display_name(&clip.path))
        } else {
            self.session.tracks[row].id
        };
        self.track = Some(track_id);
        let clip_id = self
            .session
            .insert_clip(track_id, clip)
            .expect("target track should exist");
        self.selected = Some(clip_id);
        clip_id
    }

    pub fn clip_to_split(&self) -> Option<ClipId> {
        let spans_cursor = |&id: &ClipId| {
            self.clip(id)
                .is_some_and(|clip| clip.start < self.cursor && self.cursor < clip.end())
        };
        self.selected.filter(spans_cursor).or_else(|| {
            let track_id = self.track?;
            self.session
                .clip_at(track_id, self.cursor)
                .filter(spans_cursor)
        })
    }

    pub fn pick_clips(&mut self, row: usize, clip: Option<ClipId>, extend: bool) {
        self.session.ensure_ids();
        let Some(track) = self.session.tracks.get(row) else {
            return;
        };
        let track_id = track.id;
        self.track = Some(track_id);
        self.range = None;
        if !extend {
            self.group.clear();
            self.selected = clip;
            return;
        }
        let mut ids = self.moving_clips();
        let candidates: Vec<_> = match clip {
            Some(id) => vec![id],
            None => track.clips.iter().map(|c| c.id).collect(),
        };
        let remove = !candidates.is_empty() && candidates.iter().all(|id| ids.contains(id));
        for id in candidates {
            if remove {
                ids.remove(&id);
            } else {
                ids.insert(id);
            }
        }
        self.selected = ids
            .iter()
            .copied()
            .find(|&id| {
                self.session
                    .clip_location(id)
                    .is_some_and(|(clip_row, _)| clip_row == row)
            })
            .or_else(|| ids.iter().copied().next());
        self.group = ids;
    }

    pub fn moving_clips(&self) -> BTreeSet<ClipId> {
        self.group
            .iter()
            .copied()
            .chain(self.selected)
            .filter(|&id| self.session.clip_location(id).is_some())
            .collect()
    }

    pub fn plan_clip_move(
        &self,
        anchor: ClipId,
        rows: isize,
        frames: isize,
        magnet: Option<usize>,
    ) -> MoveBy {
        let anchor_row = self.session.clip_location(anchor).map_or(0, |(row, _)| row);
        let ids = self.moving_clips();
        let min_row = ids
            .iter()
            .filter_map(|&id| self.session.clip_location(id).map(|(row, _)| row))
            .min()
            .unwrap_or(anchor_row);
        let max_row = ids
            .iter()
            .filter_map(|&id| self.session.clip_location(id).map(|(row, _)| row))
            .max()
            .unwrap_or(anchor_row);
        let first = ids
            .iter()
            .filter_map(|&id| self.clip(id).map(|clip| clip.start))
            .min()
            .unwrap_or(0);
        let last = ids
            .iter()
            .filter_map(|&id| self.clip(id).map(Clip::end))
            .max()
            .unwrap_or(MAX_FRAMES);
        let min_frames = -(first as isize);
        let max_frames = (MAX_FRAMES - last) as isize;
        let max_track_row = self.session.tracks.len().saturating_sub(1);
        let mut result = MoveBy {
            rows: rows.clamp(
                -(min_row as isize),
                (max_track_row.saturating_sub(max_row)) as isize,
            ),
            frames: frames.clamp(min_frames, max_frames),
            guide: None,
        };
        if let Some(tolerance) = magnet
            && let Some(clip) = self.clip(anchor)
        {
            let start = (clip.start as isize + result.frames) as usize;
            let end = (clip.end() as isize + result.frames) as usize;
            let beat = self.snap(start);
            let mut best = tolerance.saturating_add(1);
            let mut align = |target: usize, edge: usize| {
                let distance = target.abs_diff(edge);
                let candidate = result.frames + target as isize - edge as isize;
                if distance < best && (min_frames..=max_frames).contains(&candidate) {
                    best = distance;
                    result.guide = Some(target);
                    Some(candidate)
                } else {
                    None
                }
            };
            let mut snapped = align(beat, start);
            let ids = &ids;
            for target in std::iter::once(self.cursor).chain(
                self.session
                    .tracks
                    .iter()
                    .flat_map(|track| track.clips.iter())
                    .filter(|clip| !ids.contains(&clip.id))
                    .flat_map(|clip| [clip.start, clip.end()]),
            ) {
                if let Some(candidate) = align(target, start) {
                    snapped = Some(candidate);
                }
                if let Some(candidate) = align(target, end) {
                    snapped = Some(candidate);
                }
            }
            if let Some(snapped) = snapped {
                result.frames = snapped;
            }
        }
        result
    }

    pub fn apply_clip_move(&mut self, anchor: ClipId, movement: MoveBy) {
        if movement.rows == 0 && movement.frames == 0 {
            return;
        }
        self.session.ensure_ids();
        let ids = self.moving_clips();
        if ids.is_empty() {
            return;
        }
        let mut clips = Vec::with_capacity(ids.len());
        self.store_undo();
        for id in ids {
            if let Some((row, _)) = self.session.clip_location(id)
                && let Some(clip) = self.session.remove_clip(id)
            {
                clips.push((row, clip));
            }
        }
        for (old_row, mut clip) in clips {
            let at = (clip.start as isize + movement.frames) as usize;
            let row = (old_row as isize + movement.rows) as usize;
            clip.start = at.min(MAX_FRAMES - clip.length);
            let target_track = self.session.tracks[row].id;
            let moved_id = self
                .session
                .insert_clip(target_track, clip)
                .expect("destination track should exist");
            self.group.insert(moved_id);
            if moved_id == anchor {
                self.track = Some(target_track);
            }
        }
        if self.session.clip_location(anchor).is_some() {
            self.selected = Some(anchor);
        } else {
            self.selected = self.group.iter().copied().next();
        }
        self.update_mix();
    }

    pub fn selected_clips(&self) -> Vec<Clip> {
        if let Some((from, to)) = self.range {
            let Some(row) = self.track.and_then(|id| self.session.track_index(id)) else {
                return Vec::new();
            };
            return self.session.tracks[row]
                .clips
                .iter()
                .filter_map(|clip| clip.slice(from, to))
                .map(|mut clip| {
                    clip.start -= from;
                    clip
                })
                .collect();
        }
        self.selected
            .and_then(|id| self.clip(id))
            .into_iter()
            .map(|source| {
                let mut clip = source.clone();
                clip.id = ClipId::NONE;
                clip.start = 0;
                clip
            })
            .collect()
    }

    pub fn paste_clips(&mut self, clips: Vec<Clip>, start: usize) {
        if clips.is_empty() || clips.iter().any(|clip| start + clip.end() > MAX_FRAMES) {
            return;
        }
        self.store_undo();
        self.range = None;
        let row = self.active_track_index();
        for mut clip in clips {
            clip.id = ClipId::NONE;
            let at = start + clip.start;
            self.insert_clip_at_row(clip, row, at);
        }
        self.update_mix();
    }

    pub fn remove_selection(&mut self, action: Action) {
        if let Some((from, to)) = self.range {
            let Some(row) = self.track.and_then(|id| self.session.track_index(id)) else {
                return;
            };
            let mut clips = Vec::new();
            for clip in &self.session.tracks[row].clips {
                if action == Action::Crop {
                    clips.extend(clip.slice(from, to));
                } else {
                    clips.extend(clip.slice(0, from));
                    clips.extend(clip.slice(to, MAX_FRAMES).map(|mut tail| {
                        if action == Action::RippleDelete {
                            tail.start -= to - from;
                        }
                        tail
                    }));
                }
            }
            self.store_undo();
            self.session.tracks[row].clips = clips;
            self.session.ensure_ids();
            self.selected = None;
            self.range = None;
            self.update_mix();
        } else if matches!(action, Action::Delete | Action::Cut)
            && let Some(id) = self.selected.take()
            && self.session.clip_location(id).is_some()
        {
            self.store_undo();
            self.session.remove_clip(id);
            self.update_mix();
        }
    }

    pub fn edit_track(&mut self, row: usize, edit: TrackEdit) {
        if row >= self.session.tracks.len() {
            return;
        }
        self.store_undo();
        let track = &mut self.session.tracks[row];
        let audio_changed =
            (track.gain, track.mute, track.solo) != (edit.gain, edit.mute, edit.solo);
        track.name = edit.name;
        track.gain = edit.gain;
        track.mute = edit.mute;
        track.solo = edit.solo;
        track.color = edit.color;
        track.waveform = edit.waveform;
        if audio_changed {
            self.update_mix();
        }
    }

    pub fn remove_track_at(&mut self, row: usize) {
        if row >= self.session.tracks.len() {
            return;
        }
        self.store_undo();
        self.session.tracks.remove(row);
        if self.session.tracks.is_empty() {
            self.track = None;
        } else {
            let next_row = row.min(self.session.tracks.len() - 1);
            self.track = Some(self.session.tracks[next_row].id);
        }
        self.selected = None;
        self.group.clear();
        self.range = None;
        self.update_mix();
    }
}
