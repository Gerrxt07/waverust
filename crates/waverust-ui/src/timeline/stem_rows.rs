use std::collections::{BTreeMap, BTreeSet};

use waverust_core::{ClipId, Session, TrackId};

/// Maps visual rows to session indices. Hidden stems stay in the session and in the mix.
pub(super) struct StemRows {
    pub rows: Vec<usize>,
    owners: BTreeMap<usize, usize>,
    positions: Vec<Option<usize>>,
    pub counts: BTreeMap<usize, usize>,
}

impl StemRows {
    pub fn new(session: &Session, grouped: bool, expanded: &BTreeSet<TrackId>) -> Self {
        let mut owners = BTreeMap::new();
        let mut children = BTreeMap::<usize, Vec<usize>>::new();
        if grouped {
            let sources: BTreeMap<ClipId, usize> = session
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, track)| track.stem_source.is_none())
                .flat_map(|(row, track)| track.clips.iter().map(move |clip| (clip.id, row)))
                .collect();
            for (row, track) in session.tracks.iter().enumerate() {
                if let Some(owner) = track
                    .stem_source
                    .and_then(|clip| sources.get(&clip))
                    .copied()
                {
                    owners.insert(row, owner);
                    children.entry(owner).or_default().push(row);
                }
            }

            // 0.4.3 stored the four names and ranges but did not record their relationship.
            for (row, track) in session.tracks.iter().enumerate() {
                if owners.contains_key(&row) || children.contains_key(&row) {
                    continue;
                }
                let Some(stems) = session.tracks.get(row + 1..row + 5) else {
                    continue;
                };
                for clip in track.clips.iter().filter(|clip| clip.effects.silent) {
                    let source = clip.display_name();
                    if stems
                        .iter()
                        .zip(["Vocals", "Drums", "Bass", "Other"])
                        .all(|(stem, name)| {
                            stem.stem_source.is_none()
                                && stem.name == format!("{source} · {name}")
                                && stem.clips.len() == 1
                                && stem.clips[0].start == clip.start
                                && stem.clips[0].length == clip.length
                        })
                    {
                        let group: Vec<_> = (row + 1..row + 5).collect();
                        owners.extend(group.iter().map(|&child| (child, row)));
                        children.insert(row, group);
                        break;
                    }
                }
            }
        }
        let mut rows = Vec::with_capacity(session.tracks.len());
        let mut positions = vec![None; session.tracks.len()];
        for (row, track) in session.tracks.iter().enumerate() {
            if owners.contains_key(&row) {
                continue;
            }
            positions[row] = Some(rows.len());
            rows.push(row);
            if expanded.contains(&track.id)
                && let Some(group) = children.get(&row)
            {
                for &child in group {
                    positions[child] = Some(rows.len());
                    rows.push(child);
                }
            }
        }
        let counts = children
            .into_iter()
            .map(|(row, group)| (row, group.len()))
            .collect();
        Self {
            rows,
            owners,
            positions,
            counts,
        }
    }

    pub fn position(&self, row: usize) -> Option<usize> {
        self.positions.get(row).copied().flatten()
    }

    pub fn position_or_parent(&self, row: usize) -> Option<usize> {
        self.position(row).or_else(|| {
            self.owners
                .get(&row)
                .and_then(|&parent| self.position(parent))
        })
    }

    pub fn children(&self, parent: usize) -> impl Iterator<Item = usize> + '_ {
        self.owners
            .iter()
            .filter_map(move |(&row, &owner)| (owner == parent).then_some(row))
    }

    pub fn parent(&self, row: usize) -> Option<usize> {
        self.owners.get(&row).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Clip;

    #[test]
    fn source_rows_and_legacy_sets_expand_independently() {
        let mut session = Session::default();
        let first = session.add_track("One".into());
        let original = session
            .insert_clip(first, Clip::new("One.wav".into(), 240, 0, 128))
            .unwrap();
        let child = session.add_track("Bass".into());
        session.track_mut(child).unwrap().stem_source = Some(original);
        let second = session.add_track("Two".into());
        let legacy = session
            .insert_clip(second, Clip::new("Two.wav".into(), 800, 0, 128))
            .unwrap();
        session.clip_mut(legacy).unwrap().effects.silent = true;
        for part in ["Vocals", "Drums", "Bass", "Other"] {
            let child = session.add_track(format!("Two · {part}"));
            session.insert_clip(child, Clip::new(format!("{part}.wav").into(), 800, 0, 128));
        }
        let collapsed = StemRows::new(&session, true, &BTreeSet::new());
        assert_eq!(collapsed.rows, [0, 2]);
        assert_eq!(collapsed.position_or_parent(6), Some(1));
        assert_eq!(collapsed.children(2).count(), 4);
        assert_eq!(
            StemRows::new(&session, true, &BTreeSet::from([second])).rows,
            [0, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            StemRows::new(&session, false, &BTreeSet::new()).rows.len(),
            7
        );
    }
}
