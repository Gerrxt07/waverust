use crate::{Studio, jobs::Job};
use std::sync::Arc;
use waverust_audio::{Mix, output::BLOCK};
use waverust_core::{Audio, Clip, Session, Track, TrackId};

impl Studio {
    pub(crate) fn merge_candidates(&self) -> Option<(TrackId, Vec<Clip>)> {
        let track = self.session.track(self.track?)?;
        let ids = self.moving_clips();
        let mut clips: Vec<_> = track
            .clips
            .iter()
            .filter(|clip| {
                self.range.map_or_else(
                    || ids.contains(&clip.id),
                    |(from, to)| clip.start < to && clip.end() > from,
                )
            })
            .cloned()
            .collect();
        if clips.len() < 2 || (self.range.is_none() && clips.len() != ids.len()) {
            return None;
        }
        clips.sort_by_key(|clip| (clip.start, clip.id));
        Some((track.id, clips))
    }

    pub(crate) fn merge_clips(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let Some((track, clips)) = self.merge_candidates() else {
            self.set_status("Select at least two clips on one track to merge.");
            return;
        };
        let start = clips[0].start;
        let end = clips.iter().map(Clip::end).max().unwrap_or(start);
        if self.session.track(track).is_some_and(|track| {
            track.clips.iter().any(|clip| {
                clip.start < end
                    && clip.end() > start
                    && !clips.iter().any(|selected| selected.id == clip.id)
            })
        }) {
            self.set_status("Select every clip that overlaps the merge range.");
            return;
        }

        if let Some(joined) = join_adjacent(&clips) {
            self.replace_merged(track, &clips, joined);
            return;
        }

        let length = end - start;
        let remaining = waverust_storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum());
        if length > remaining {
            self.set_status("Merged audio would exceed the project's source limit.");
            return;
        }
        let media = self
            .path
            .as_ref()
            .map(|path| path.with_extension("wave.audio"))
            .or_else(|| {
                waverust_storage::preferences_path()
                    .map(|path| path.with_file_name("Generated Audio"))
            });
        let Some(media) = media else {
            self.set_status("Save the project to give merged audio a storage location.");
            return;
        };

        let mut source_track = Track::new("Merged clips".into(), 0);
        source_track.clips = clips
            .iter()
            .cloned()
            .map(|mut clip| {
                clip.start -= start;
                clip
            })
            .collect();
        let audio = self.audio.clone();
        let automatic_fades = self.preferences.auto_crossfade;
        self.controlled_job("Rendering merged clips…", move |progress| {
            let session = Session::with_tracks(vec![source_track]);
            let mix = Mix::new_with_crossfade(&session, &audio, automatic_fades);
            let (source, audio) =
                waverust_storage::codec::prepare_managed_source(&media, length, |write| {
                    let mut block = [[0.0; 2]; BLOCK];
                    for at in (0..length).step_by(BLOCK) {
                        let samples = &mut block[..(length - at).min(BLOCK)];
                        mix.render_unclamped(at, samples)?;
                        if samples.iter().flatten().any(|sample| sample.abs() > 1.0) {
                            return Err(
                                "Merged clips would clip. Lower their clip gain before merging."
                                    .into(),
                            );
                        }
                        write(samples)?;
                        progress.report(at + samples.len(), length)?;
                    }
                    Ok(())
                })?;
            Ok(Job::ClipsMerged {
                track,
                clips,
                source,
                audio: Arc::new(audio),
            })
        });
    }

    pub(crate) fn complete_merge(
        &mut self,
        track: TrackId,
        clips: Vec<Clip>,
        source: waverust_storage::codec::ManagedSource,
        audio: Arc<Audio>,
    ) {
        if !self
            .session
            .track(track)
            .is_some_and(|track| clips.iter().all(|clip| track.clips.contains(clip)))
        {
            self.set_status("The source clips changed during rendering.");
            return;
        }
        let path = match source.persist() {
            Ok(path) => path,
            Err(error) => {
                self.set_status(format!("Could not store merged audio: {error}"));
                return;
            }
        };
        let first = &clips[0];
        let mut merged = Clip::new(path.clone(), first.start, 0, audio.len());
        merged.id = first.id;
        merged.name = Some(first.display_name());
        self.audio.insert(path, audio);
        self.replace_merged(track, &clips, merged);
    }

    fn replace_merged(&mut self, track: TrackId, clips: &[Clip], merged: Clip) {
        let id = merged.id;
        self.store_undo();
        if let Some(track) = self.session.track_mut(track) {
            track
                .clips
                .retain(|clip| !clips.iter().any(|selected| clip.id == selected.id));
            track.clips.push(merged);
        }
        self.selected = Some(id);
        self.track = Some(track);
        self.range = None;
        self.update_mix();
        self.set_status("Clips merged");
    }
}

fn join_adjacent(clips: &[Clip]) -> Option<Clip> {
    let first = clips.first()?;
    let last = clips.last()?;
    let can_join = clips.windows(2).all(|pair| {
        let [left, right] = [&pair[0], &pair[1]];
        left.end() == right.start
            && left.path == right.path
            && left.effects == right.effects
            && left.range_fades == right.range_fades
            && left.fade_out == 0
            && right.fade_in == 0
            && if left.effects.reversed {
                right.offset + right.length == left.offset
            } else {
                left.offset + left.length == right.offset
            }
    });
    if !can_join || first.effects.eq_db != [0.0; 3] {
        return None;
    }
    let mut combined = first.clone();
    combined.length = last.end() - first.start;
    combined.offset = first.offset.min(last.offset);
    combined.fade_out = last.fade_out;
    Some(combined)
}
