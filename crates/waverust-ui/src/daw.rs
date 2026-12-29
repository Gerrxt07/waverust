//! Sample painting workspace. Project tracks remain the same editable arrangement.
use eframe::egui::{self, Color32, Sense, Stroke, vec2};
use waverust_app::Studio;
use waverust_core::{MAX_FRAMES, beat_frames, display_name};

pub fn workspace_switch(ctx: &egui::Context, studio: &mut Studio) {
    egui::TopBottomPanel::top("workspace_switch").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let lang = studio.preferences.language;
            ui.label(lang.text("Workspace", "Arbeitsbereich"));
            let mut mode = studio.preferences.daw_mode;
            ui.selectable_value(&mut mode, false, lang.text("Audio editor", "Audio-Editor"));
            ui.selectable_value(
                &mut mode,
                true,
                lang.text("DAW · sample painting", "DAW · Samples zeichnen"),
            );
            if mode != studio.preferences.daw_mode {
                studio.preferences.daw_mode = mode;
                studio.persist_preferences();
                if mode && studio.sample_index.is_empty() {
                    studio.scan_samples();
                }
            }
        });
    });
}

pub fn library(ctx: &egui::Context, studio: &mut Studio) {
    if !studio.preferences.daw_mode {
        return;
    }
    let lang = studio.preferences.language;
    egui::SidePanel::left("sample_library")
        .default_width(220.0)
        .width_range(180.0..=360.0)
        .show(ctx, |ui| {
            ui.heading(lang.text("Samples", "Samples"));
            ui.label(lang.text(
                "Select a sound, then paint clips into the grid.",
                "Sound wählen, dann Clips ins Raster zeichnen.",
            ));
            let pending = studio.pending.is_some();
            if ui
                .add_enabled(
                    !pending,
                    egui::Button::new(lang.text("Add folder…", "Ordner hinzufügen…")),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new().pick_folder()
                && studio.preferences.sample_folders.len() < 64
                && !studio.preferences.sample_folders.contains(&path)
            {
                studio.preferences.sample_folders.push(path);
                studio.persist_preferences();
                studio.scan_samples();
            }
            if ui
                .add_enabled(
                    !pending,
                    egui::Button::new(lang.text("Refresh", "Neu einlesen")),
                )
                .clicked()
            {
                studio.scan_samples();
            }
            let mut remove = None;
            for (index, folder) in studio.preferences.sample_folders.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(display_name(folder)).small())
                        .on_hover_text(folder.display().to_string());
                    if ui.add_enabled(!pending, egui::Button::new("×")).clicked() {
                        remove = Some(index);
                    }
                });
            }
            if let Some(index) = remove {
                studio.preferences.sample_folders.remove(index);
                studio.persist_preferences();
                studio.scan_samples();
            }
            let id = ui.id().with("filter");
            let mut filter = ui
                .data_mut(|data| data.remove_temp::<String>(id))
                .unwrap_or_default();
            ui.text_edit_singleline(&mut filter);
            let search = filter.to_lowercase();
            ui.data_mut(|data| data.insert_temp(id, filter));
            ui.separator();
            let mut choose = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for path in &studio.sample_index {
                    let name = display_name(path);
                    if !name.to_lowercase().contains(&search) {
                        continue;
                    }
                    if ui
                        .add_enabled(
                            !pending,
                            egui::Button::selectable(
                                studio.paint_sample.as_ref() == Some(path),
                                name,
                            ),
                        )
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        choose = Some(path.clone());
                    }
                }
            });
            if let Some(path) = choose {
                studio.select_paint_sample(path);
            }
        });
}

pub fn arrangement(ui: &mut egui::Ui, studio: &mut Studio) {
    let lang = studio.preferences.language;
    let beat = beat_frames(studio.session.bpm);
    let id = ui.id().with("visible_bars");
    let mut bars = ui.data(|data| data.get_temp::<usize>(id)).unwrap_or(4);
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text(
            "Left: paint · Right: erase · Alt-click: clip FX · Drag ruler: loop",
            "Links: zeichnen · Rechts: löschen · Alt-Klick: Clip-FX · Lineal: Loop",
        ));
        for count in [2, 4, 8, 16] {
            ui.selectable_value(
                &mut bars,
                count,
                format!("{count} {}", lang.text("bars", "Takte")),
            );
        }
        if ui.small_button("◀").clicked() {
            studio.view_start = studio
                .view_start
                .saturating_sub((beat * bars as f64 * 4.0) as usize);
        }
        if ui.small_button("▶").clicked() {
            studio.view_start = studio
                .view_start
                .saturating_add((beat * bars as f64 * 4.0) as usize)
                .min(MAX_FRAMES - 1);
        }
        if ui
            .button(lang.text("Add track", "Spur hinzufügen"))
            .clicked()
        {
            studio.store_undo();
            let track = studio.session.add_track("Samples".into());
            studio.track = Some(track);
        }
    });
    ui.data_mut(|data| data.insert_temp(id, bars));
    if let Some(path) = &studio.paint_sample {
        ui.label(format!(
            "{}: {}",
            lang.text("Active sample", "Aktives Sample"),
            display_name(path)
        ));
    }
    let header = 150.0;
    let width = (ui.available_width() - header).max(100.0);
    let span = beat * bars as f64 * 4.0;
    let scale = width as f64 / span;
    studio.zoom = (width as f64 / (span / f64::from(waverust_core::SAMPLE_RATE))) as f32;
    if studio.playing
        && studio.follow_playhead
        && (studio.cursor < studio.view_start
            || studio.cursor as f64 >= studio.view_start as f64 + span)
    {
        studio.view_start = ((studio.cursor as f64 / (beat * 4.0)).floor() * beat * 4.0) as usize;
    }
    let view = studio.view_start;
    let frame_at = |x: f32, origin: f32| {
        (view as f64 + f64::from((x - origin).max(0.0)) / scale)
            .round()
            .clamp(0.0, MAX_FRAMES as f64 - 1.0) as usize
    };
    let (ruler, response) =
        ui.allocate_exact_size(vec2(width + header, 28.0), Sense::click_and_drag());
    let left = ruler.left() + header;
    ui.painter()
        .rect_filled(ruler, 0.0, Color32::from_rgb(28, 30, 35));
    let first_bar = ((view as f64 - studio.session.anchor as f64) / (beat * 4.0)).floor() as i64;
    for index in 0..=bars + 1 {
        let bar = first_bar + index as i64;
        let x = left
            + ((studio.session.anchor as f64 + bar as f64 * beat * 4.0 - view as f64) * scale)
                as f32;
        if x < left || x > ruler.right() {
            continue;
        }
        ui.painter().text(
            egui::pos2(x + 4.0, ruler.top() + 5.0),
            egui::Align2::LEFT_TOP,
            (bar + 1).to_string(),
            egui::FontId::proportional(12.0),
            Color32::LIGHT_GRAY,
        );
    }
    if response.clicked()
        && let Some(point) = response.interact_pointer_pos()
        && point.x >= left
    {
        studio.seek(frame_at(point.x, left));
    }
    if response.drag_started()
        && let Some(point) = response.interact_pointer_pos()
    {
        studio.range_start = Some(frame_at(point.x, left));
    }
    if response.dragged()
        && let Some(point) = response.interact_pointer_pos()
        && let Some(start) = studio.range_start
    {
        let end = frame_at(point.x, left);
        studio.range = (start != end).then_some((start.min(end), start.max(end)));
    }
    let mut paint = None;
    let mut erase = None;
    let mut selection = None;
    let mut selected_clip = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (row, track) in studio.session.tracks.iter().enumerate() {
            let (rect, response) =
                ui.allocate_exact_size(vec2(header + width, 68.0), Sense::click());
            let grid =
                egui::Rect::from_min_max(egui::pos2(rect.left() + header, rect.top()), rect.max);
            let background = if row % 2 == 0 {
                Color32::from_rgb(37, 39, 45)
            } else {
                Color32::from_rgb(32, 34, 40)
            };
            ui.painter().rect_filled(rect, 0.0, background);
            ui.painter().text(
                rect.left_top() + vec2(8.0, 10.0),
                egui::Align2::LEFT_TOP,
                &track.name,
                egui::FontId::proportional(13.0),
                Color32::LIGHT_GRAY,
            );
            let first_step =
                ((view as f64 - studio.session.anchor as f64) / (beat / 4.0)).floor() as i64;
            for index in 0..=bars * 16 + 1 {
                let step = first_step + index as i64;
                let x = grid.left()
                    + ((studio.session.anchor as f64 + step as f64 * beat / 4.0 - view as f64)
                        * scale) as f32;
                if !grid.x_range().contains(x) {
                    continue;
                }
                let color = if step.rem_euclid(16) == 0 {
                    Color32::from_gray(95)
                } else if step.rem_euclid(4) == 0 {
                    Color32::from_gray(64)
                } else {
                    Color32::from_gray(47)
                };
                ui.painter().line_segment(
                    [egui::pos2(x, grid.top()), egui::pos2(x, grid.bottom())],
                    Stroke::new(1.0_f32, color),
                );
            }
            if let Some([from, to]) = studio
                .session
                .loop_range
                .or(studio.range.map(|(a, b)| [a, b]))
            {
                let a = grid.left() + ((from as f64 - view as f64) * scale) as f32;
                let b = grid.left() + ((to as f64 - view as f64) * scale) as f32;
                let band = egui::Rect::from_min_max(
                    egui::pos2(a.max(grid.left()), grid.top()),
                    egui::pos2(b.min(grid.right()), grid.bottom()),
                );
                if band.is_positive() {
                    ui.painter().rect_filled(
                        band,
                        0.0,
                        Color32::from_rgba_unmultiplied(255, 165, 65, 20),
                    );
                }
            }
            for clip in &track.clips {
                let x = grid.left() + ((clip.start as f64 - view as f64) * scale) as f32;
                let right = grid.left() + ((clip.end() as f64 - view as f64) * scale) as f32;
                if right < grid.left() || x > grid.right() {
                    continue;
                }
                let clip_rect = egui::Rect::from_min_max(
                    egui::pos2(x.max(grid.left()), grid.top() + 6.0),
                    egui::pos2(
                        right.min(grid.right()).max(x.max(grid.left()) + 2.0),
                        grid.bottom() - 6.0,
                    ),
                );
                let color = if clip.effects.silent {
                    Color32::from_gray(70)
                } else {
                    Color32::from_rgb(track.color[0], track.color[1], track.color[2])
                };
                ui.painter().rect_filled(clip_rect, 3.0, color);
                ui.painter_at(clip_rect).text(
                    clip_rect.left_top() + vec2(4.0, 3.0),
                    egui::Align2::LEFT_TOP,
                    clip.display_name(),
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
                if let Some(audio) = studio.audio.get(&clip.path) {
                    let painter = ui.painter_at(clip_rect);
                    let columns = ((clip_rect.width() / 4.0) as usize).clamp(1, 128);
                    for column in 0..columns {
                        let x = clip_rect.left()
                            + (column as f32 + 0.5) * clip_rect.width() / columns as f32;
                        let from = frame_at(x, grid.left())
                            .saturating_sub(clip.start)
                            .min(clip.length);
                        let to = frame_at(x + clip_rect.width() / columns as f32, grid.left())
                            .saturating_sub(clip.start)
                            .min(clip.length);
                        let (from, to) = if clip.effects.reversed {
                            (clip.length - to, clip.length - from)
                        } else {
                            (from, to)
                        };
                        if from < to && clip.offset + to <= audio.len() {
                            let peaks = audio.extrema(clip.offset + from, clip.offset + to);
                            let top = peaks
                                .max
                                .into_iter()
                                .fold(0.0_f32, f32::max)
                                .clamp(0.0, 1.0)
                                * 14.0;
                            let bottom = peaks
                                .min
                                .into_iter()
                                .fold(0.0_f32, f32::min)
                                .clamp(-1.0, 0.0)
                                * 14.0;
                            let mid = clip_rect.center().y + 8.0;
                            painter.line_segment(
                                [egui::pos2(x, mid - top), egui::pos2(x, mid - bottom)],
                                Stroke::new(1.0_f32, Color32::from_white_alpha(150)),
                            );
                        }
                    }
                }
                if let Some(source) = &clip.stretch {
                    for marker in source
                        .warp
                        .iter()
                        .skip(1)
                        .take(source.warp.len().saturating_sub(2))
                    {
                        let target = if clip.effects.reversed {
                            clip.length - marker.target
                        } else {
                            marker.target
                        };
                        let x = grid.left()
                            + ((clip.start as f64 + target as f64 - view as f64) * scale) as f32;
                        if grid.x_range().contains(x) {
                            ui.painter().line_segment(
                                [
                                    egui::pos2(x, grid.top() + 6.0),
                                    egui::pos2(x, grid.bottom() - 6.0),
                                ],
                                Stroke::new(2.0_f32, Color32::from_rgb(255, 165, 65)),
                            );
                        }
                    }
                }
                for marker in &clip.transients {
                    let x = grid.left()
                        + ((clip.start as f64 + *marker as f64 - view as f64) * scale) as f32;
                    if grid.x_range().contains(x) {
                        ui.painter().line_segment(
                            [
                                egui::pos2(x, grid.top() + 20.0),
                                egui::pos2(x, grid.bottom() - 7.0),
                            ],
                            Stroke::new(1.0_f32, Color32::YELLOW),
                        );
                    }
                }
            }
            let position = response
                .interact_pointer_pos()
                .filter(|point| grid.contains(*point));
            if response.clicked()
                && let Some(point) = position
            {
                let frame = frame_at(point.x, grid.left());
                if ui.input(|input| input.modifiers.alt) {
                    selected_clip = track
                        .clips
                        .iter()
                        .rev()
                        .find(|clip| clip.start <= frame && frame < clip.end())
                        .map(|clip| (row, track.id, clip.id));
                } else {
                    paint = Some((row, frame));
                }
            }
            if response.secondary_clicked()
                && let Some(point) = position
            {
                let frame = frame_at(point.x, grid.left());
                let cell = studio.paint_position(frame);
                erase = track
                    .clips
                    .iter()
                    .rev()
                    .find(|clip| clip.start <= frame && frame < clip.end())
                    .or_else(|| track.clips.iter().rev().find(|clip| clip.start == cell))
                    .map(|clip| clip.id);
            }
            if response.double_clicked()
                && response
                    .interact_pointer_pos()
                    .is_some_and(|point| point.x < grid.left())
            {
                selection = Some(track.id);
            }
            let x = grid.left() + ((studio.cursor as f64 - view as f64) * scale) as f32;
            if grid.x_range().contains(x) {
                ui.painter().line_segment(
                    [egui::pos2(x, grid.top()), egui::pos2(x, grid.bottom())],
                    Stroke::new(1.5_f32, Color32::WHITE),
                );
            }
        }
    });
    if let Some((row, track, clip)) = selected_clip {
        studio.pick_clips(row, Some(clip), false);
        crate::effects::open_clip(ui.ctx(), track, clip);
    }
    if let Some((row, frame)) = paint {
        studio.paint_clip(row, frame);
    }
    if let Some(id) = erase {
        studio.erase_clip(id);
    }
    if let Some(track) = selection {
        crate::effects::toggle(ui.ctx(), track);
    }
    if studio.session.tracks.is_empty() {
        ui.label(lang.text(
            "Add a track, choose a sample and click the grid.",
            "Spur hinzufügen, Sample wählen und ins Raster klicken.",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, sync::Arc};
    #[test]
    fn left_click_paints_and_right_click_erases_the_same_cell() {
        let ctx = egui::Context::default();
        let mut studio = Studio::with_preferences(waverust_core::Preferences::default());
        let path = PathBuf::from("kick.wav");
        studio.audio.insert(
            path.clone(),
            Arc::new(waverust_core::Audio::new(vec![[0.2; 2]; 960])),
        );
        studio.paint_sample = Some(path);
        studio.session.add_track("Kick".into());
        let run = |studio: &mut Studio, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(950.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| arrangement(ui, studio));
                },
            )
        };
        let _ = run(&mut studio, vec![]);
        let frame = run(&mut studio, vec![]);
        let row = frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == Color32::from_rgb(37, 39, 45) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .unwrap();
        let position = egui::pos2(row.left() + 180.0, row.center().y);
        for (button, count) in [
            (egui::PointerButton::Primary, 1),
            (egui::PointerButton::Secondary, 0),
        ] {
            for pressed in [true, false] {
                let _ = run(
                    &mut studio,
                    vec![
                        egui::Event::PointerMoved(position),
                        egui::Event::PointerButton {
                            pos: position,
                            button,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            assert_eq!(studio.session.tracks[0].clips.len(), count);
        }
        studio.undo_or_redo(true);
        assert_eq!(studio.session.tracks[0].clips.len(), 1);
    }
}
