use crate::{ClipId, Session, TrackId};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    TrackGain(TrackId),
    TrackPan(TrackId),
    TrackEffects(TrackId),
    ClipGain(ClipId),
    ClipPhase(ClipId, usize),
    ClipNoise(ClipId),
    ClipEq(ClipId, usize),
    Tempo,
    Master,
    MasterDynamics,
}

pub struct EditSnapshot {
    pub session: Session,
    pub master_db: f32,
}

#[derive(Default)]
pub struct History {
    undo: VecDeque<EditSnapshot>,
    redo: VecDeque<EditSnapshot>,
    active: Option<Gesture>,
}

impl History {
    pub fn record(
        &mut self,
        snapshot: impl FnOnce() -> EditSnapshot,
        gesture: Option<Gesture>,
        limit: usize,
    ) {
        self.trim(limit);
        if limit != 0 && (gesture.is_none() || self.active != gesture) {
            self.undo.push_back(snapshot());
            Self::trim_stack(&mut self.undo, limit);
            self.redo.clear();
        }
        self.active = gesture;
    }

    pub fn step(
        &mut self,
        undo: bool,
        current: impl FnOnce() -> EditSnapshot,
        limit: usize,
    ) -> Option<EditSnapshot> {
        self.end_gesture();
        self.trim(limit);
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let previous = from.pop_back()?;
        to.push_back(current());
        Self::trim_stack(to, limit);
        Some(previous)
    }

    pub fn end_gesture(&mut self) {
        self.active = None;
    }

    pub fn trim(&mut self, limit: usize) {
        Self::trim_stack(&mut self.undo, limit);
        Self::trim_stack(&mut self.redo, limit);
    }

    fn trim_stack(stack: &mut VecDeque<EditSnapshot>, limit: usize) {
        while stack.len() > limit {
            stack.pop_front();
        }
    }
}
