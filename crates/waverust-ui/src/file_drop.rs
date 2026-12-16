use eframe::egui::{self, Pos2};
use std::path::PathBuf;

pub struct FileDrop {
    pub position: Option<Pos2>,
    pub paths: Vec<PathBuf>,
}

impl FileDrop {
    pub fn read(ctx: &egui::Context) -> Option<Self> {
        let (hovering, paths) = ctx.input(|input| {
            (
                !input.raw.hovered_files.is_empty(),
                input
                    .raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| file.path.clone())
                    .collect::<Vec<_>>(),
            )
        });
        if !hovering && paths.is_empty() {
            return None;
        }
        if hovering {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        let position = pointer_position(ctx);
        Some(Self { position, paths })
    }
}

// System file drags suspend normal window cursor events. Read the OS pointer
// only while handling a file drag, then convert it to timeline points.
#[cfg(target_os = "macos")]
fn pointer_position(ctx: &egui::Context) -> Option<Pos2> {
    use core_graphics::{
        event::CGEvent,
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let cursor = CGEvent::new(source).ok()?.location();
    let (origin, scale) = ctx.input(|input| {
        let viewport = input.viewport();
        Some((viewport.inner_rect?.min, viewport.native_pixels_per_point?))
    })?;
    let point = egui::pos2(cursor.x as f32, cursor.y as f32);
    Some(point / (ctx.pixels_per_point() / scale) - origin.to_vec2())
}

#[cfg(target_os = "windows")]
fn pointer_position(ctx: &egui::Context) -> Option<Pos2> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut cursor = POINT { x: 0, y: 0 };
    // SAFETY: cursor is a valid, writable POINT for the duration of this call.
    if unsafe { GetCursorPos(&mut cursor) } == 0 {
        return None;
    }
    let origin = ctx.input(|input| input.viewport().inner_rect.map(|rect| rect.min))?;
    let point = egui::pos2(cursor.x as f32, cursor.y as f32);
    Some(point / ctx.pixels_per_point() - origin.to_vec2())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn pointer_position(ctx: &egui::Context) -> Option<Pos2> {
    ctx.input(|input| input.pointer.interact_pos())
}
