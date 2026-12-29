use crate::state::{FadeSide, MoveBy, Studio};
use std::collections::BTreeSet;
use waverust_core::history::{EditSnapshot, Gesture};
use waverust_core::{Action, Clip, ClipId, MAX_FRAMES, display_name};
use waverust_dsp as tempo;

pub struct TrackEdit {
    pub name: String,
    pub gain: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub color: [u8; 3],
    pub waveform: [u8; 3],
}

impl Studio {
    pub fn store_undo(&mut self) {
        self.store_grouped_undo(None);
    }

    pub fn store_grouped_undo(&mut self, gesture: Option<Gesture>) {
        self.group.clear();
        self.drag = None;
        self.history.record(
            || EditSnapshot {
                session: self.session.clone(),
                master_db: self.preferences.master_db,
            },
            gesture,
            self.preferences.history_limit,
        );
        self.dirty = true;
    }

    pub fn end_undo_gesture(&mut self) {
        self.history.end_gesture();
    }

    pub fn set_history_limit(&mut self, limit: usize) {
        self.preferences.history_limit = limit.min(256);
        self.history.trim(self.preferences.history_limit);
    }

    pub fn edit_master_db(&mut self, db: f32, gesture: Option<Gesture>) {
        if (-60.0..=0.0).contains(&db) && self.preferences.master_db != db {
            self.store_grouped_undo(gesture);
            self.set_master_db(db);
        }
    }

    pub fn undo_or_redo(&mut self, undo: bool) {
        if let Some(mut previous) = self.history.step(
            undo,
            || EditSnapshot {
                session: self.session.clone(),
                master_db: self.preferences.master_db,
            },
            self.preferences.history_limit,
        ) {
            let (track_floor, clip_floor) = self.session.id_floors();
            previous.session.sync_id_floors(track_floor, clip_floor);
            previous.session.ensure_ids();
            self.session = previous.session;
            self.set_master_db(previous.master_db);
            if let Some(track_id) = self.track
                && self.session.track_index(track_id).is_none()
            {
                self.track = self.session.tracks.first().map(|t| t.id);
            }
            self.selected = None;
            self.group.clear();
            self.drag = None;
            self.drag_free = false;
            self.range = None;
            self.dirty = true;
            self.update_mix();
        }
    }

    pub fn snap(&self, frame: usize) -> usize {
        if self.preferences.snap && self.preferences.snap_to_beat {
            let grid_bpm = if self.preferences.snap_to_bar {
                self.session.bpm / 4.0
            } else {
                self.session.bpm
            };
            tempo::snap(frame, grid_bpm, self.session.anchor)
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

    pub fn rename_clip(&mut self, id: ClipId, name: &str) {
        let name = name.trim();
        let name = (!name.is_empty()).then_some(name);
        if self.pending.is_some()
            || self
                .clip(id)
                .is_none_or(|clip| clip.name.as_deref() == name)
        {
            return;
        }
        self.store_undo();
        if let Some(clip) = self.session.clip_mut(id) {
            clip.name = name.map(str::to_owned);
        }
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
        free: bool,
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
            new_track: false,
        };
        self.plan_move_snap(anchor, &ids, min_frames, max_frames, magnet, &mut result);
        if !self.preferences.auto_overlap && !free {
            self.plan_move_no_overlap(anchor, &ids, min_frames, max_frames, &mut result);
        }
        result
    }

    /// Plans a move of the selected clips onto a new track created at the drop point.
    pub fn plan_clip_move_new_track(
        &self,
        anchor: ClipId,
        frames: isize,
        magnet: Option<usize>,
    ) -> MoveBy {
        let ids = self.moving_clips();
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
        let mut result = MoveBy {
            rows: 0,
            frames: frames.clamp(min_frames, max_frames),
            guide: None,
            new_track: true,
        };
        self.plan_move_snap(anchor, &ids, min_frames, max_frames, magnet, &mut result);
        result
    }

    fn plan_move_snap(
        &self,
        anchor: ClipId,
        ids: &BTreeSet<ClipId>,
        min_frames: isize,
        max_frames: isize,
        magnet: Option<usize>,
        result: &mut MoveBy,
    ) {
        let Some(tolerance) = magnet else {
            return;
        };
        if !self.preferences.snap {
            return;
        }
        let Some(clip) = self.clip(anchor) else {
            return;
        };
        let start = (clip.start as isize + result.frames) as usize;
        let end = (clip.end() as isize + result.frames) as usize;
        let mut best = tolerance.saturating_add(1);
        let mut snapped = None;
        {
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
            if self.preferences.snap_to_beat {
                let beat = self.snap(start);
                snapped = align(beat, start);
            }
            if self.preferences.snap_to_transients {
                for target in self
                    .session
                    .tracks
                    .iter()
                    .flat_map(|track| &track.clips)
                    .filter(|clip| !ids.contains(&clip.id))
                    .flat_map(|clip| {
                        clip.transients
                            .iter()
                            .map(move |position| clip.start + position)
                    })
                {
                    if let Some(candidate) = align(target, start) {
                        snapped = Some(candidate);
                    }
                }
            }
            if self.preferences.snap_to_clip_edges {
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
            }
        }
        if let Some(snapped) = snapped {
            result.frames = snapped;
        }
    }

    /// When automatic overlaps are off, nudge a moved clip clear of clips already on its target
    /// track, choosing the closest non-overlapping position.
    fn plan_move_no_overlap(
        &self,
        anchor: ClipId,
        ids: &BTreeSet<ClipId>,
        min_frames: isize,
        max_frames: isize,
        result: &mut MoveBy,
    ) {
        let Some((anchor_row, _)) = self.clip_location(anchor) else {
            return;
        };
        let Some(clip) = self.clip(anchor) else {
            return;
        };
        let target_row = (anchor_row as isize + result.rows) as usize;
        let Some(track) = self.session.tracks.get(target_row) else {
            return;
        };
        let length = clip.length as isize;
        for _ in 0..track.clips.len().saturating_add(1) {
            let start = (clip.start as isize + result.frames).max(0);
            let end = start + length;
            let mut pushed = None;
            for other in track.clips.iter().filter(|other| !ids.contains(&other.id)) {
                let other_start = other.start as isize;
                let other_end = other.end() as isize;
                if start < other_end && end > other_start {
                    let left = other_start - length - clip.start as isize;
                    let right = other_end - clip.start as isize;
                    let preferred = if result.frames >= 0 { right } else { left };
                    let other_side = if result.frames >= 0 { left } else { right };
                    let choice = if (min_frames..=max_frames).contains(&preferred) {
                        preferred
                    } else if (min_frames..=max_frames).contains(&other_side) {
                        other_side
                    } else {
                        break;
                    };
                    let distance = (choice - result.frames).abs();
                    if pushed.is_none_or(|(best, _)| distance < best) {
                        pushed = Some((distance, choice));
                    }
                }
            }
            match pushed {
                Some((_, frames)) if frames != result.frames => {
                    result.frames = frames;
                    result.guide = None;
                }
                _ => break,
            }
        }
    }

    pub fn apply_clip_move(&mut self, anchor: ClipId, movement: MoveBy) {
        if !movement.new_track && movement.rows == 0 && movement.frames == 0 {
            return;
        }
        self.session.ensure_ids();
        let ids = self.moving_clips();
        if ids.is_empty() {
            return;
        }
        let mut clips = Vec::with_capacity(ids.len());
        self.store_undo();
        self.drag = None;
        self.drag_free = false;
        for id in ids {
            if let Some((row, _)) = self.session.clip_location(id)
                && let Some(clip) = self.session.remove_clip(id)
            {
                clips.push((row, clip));
            }
        }
        let new_track_id = movement.new_track.then(|| {
            let name = self
                .clip(anchor)
                .map(|clip| display_name(&clip.path))
                .or_else(|| clips.first().map(|(_, clip)| display_name(&clip.path)))
                .unwrap_or_else(|| "Audio".into());
            self.session.add_track(name)
        });
        for (old_row, mut clip) in clips {
            let at = (clip.start as isize + movement.frames) as usize;
            clip.start = at.min(MAX_FRAMES - clip.length);
            let target_track = match new_track_id {
                Some(id) => id,
                None => {
                    let row = (old_row as isize + movement.rows) as usize;
                    self.session.tracks[row].id
                }
            };
            let moved_id = self
                .session
                .insert_clip(target_track, clip)
                .expect("destination track should exist");
            self.group.insert(moved_id);
            if moved_id == anchor || new_track_id.is_some() {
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

    pub fn edit_track(
        &mut self,
        row: usize,
        edit: TrackEdit,
        gesture: Option<Gesture>,
        stems: impl Iterator<Item = usize>,
    ) {
        if row >= self.session.tracks.len() {
            return;
        }
        self.store_grouped_undo(gesture);
        let track = &mut self.session.tracks[row];
        let old = (track.gain, track.pan, track.mute, track.solo);
        let audio_changed = old != (edit.gain, edit.pan, edit.mute, edit.solo);
        track.name = edit.name;
        track.gain = edit.gain;
        track.pan = edit.pan;
        track.mute = edit.mute;
        track.solo = edit.solo;
        track.color = edit.color;
        track.waveform = edit.waveform;
        for row in stems {
            if let Some(stem) = self.session.tracks.get_mut(row) {
                if old.0 != edit.gain {
                    stem.gain = if old.0 > 0.0 {
                        (stem.gain * edit.gain / old.0).clamp(0.0, 10.0)
                    } else {
                        edit.gain
                    };
                }
                if old.1 != edit.pan {
                    stem.pan = (stem.pan + edit.pan - old.1).clamp(-1.0, 1.0);
                }
                if old.2 != edit.mute {
                    stem.mute = edit.mute;
                }
                if old.3 != edit.solo {
                    stem.solo = edit.solo;
                }
            }
        }
        if audio_changed {
            self.refresh_playing_mix();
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

    pub fn reorder_track(&mut self, from: usize, to: usize) -> bool {
        if self.session.tracks.len() < 2
            || from >= self.session.tracks.len()
            || to >= self.session.tracks.len()
            || from == to
        {
            return false;
        }
        self.store_undo();
        self.session.reorder_track(from, to);
        if let Some(track_id) = self.track
            && self.session.track_index(track_id).is_none()
        {
            self.track = self.session.tracks.first().map(|t| t.id);
        }
        self.update_mix();
        true
    }

    pub fn set_fade(&mut self, id: ClipId, side: FadeSide, length: usize) {
        let Some(clip) = self.session.clip_mut(id) else {
            return;
        };
        match side {
            FadeSide::In => clip.fade_in = length.min(clip.length),
            FadeSide::Out => clip.fade_out = length.min(clip.length),
        }
        self.dirty = true;
    }
}
