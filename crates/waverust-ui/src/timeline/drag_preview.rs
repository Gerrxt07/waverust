use eframe::egui::{self, Painter, Pos2, emath::Rot2, epaint::Primitive, layers::ShapeIdx};

/// Tilt the preview's paint only. The timeline hitboxes, guides and drop position stay flat.
pub fn paint_tilted(painter: &Painter, pivot: Pos2, radians: f32, paint: impl FnOnce()) {
    if radians.abs() < 0.001 {
        paint();
        return;
    }
    let ctx = painter.ctx();
    let layer = painter.layer_id();
    let start = ctx.graphics_mut(|layers| layers.entry(layer).next_idx());
    paint();
    let shapes = ctx.graphics_mut(|layers| {
        let list = layers.entry(layer);
        let end = list.next_idx().0;
        let shapes = list
            .all_entries()
            .skip(start.0)
            .cloned()
            .collect::<Vec<_>>();
        for index in start.0..end {
            list.reset_shape(ShapeIdx(index));
        }
        shapes
    });
    let rotation = Rot2::from_angle(radians);
    let painted = ctx.tessellate(shapes, painter.pixels_per_point());
    ctx.graphics_mut(|layers| {
        let list = layers.entry(layer);
        for primitive in painted {
            if let Primitive::Mesh(mut mesh) = primitive.primitive {
                mesh.rotate(rotation, pivot);
                let clip = primitive
                    .clip_rect
                    .translate(-pivot.to_vec2())
                    .rotate_bb(rotation)
                    .translate(pivot.to_vec2())
                    .intersect(painter.clip_rect());
                list.add(clip, egui::Shape::mesh(mesh));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Rect, pos2};

    #[test]
    fn tilt_rotates_only_preview_shapes_and_keeps_viewport_clip() {
        let ctx = egui::Context::default();
        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(300.0, 200.0));
        let input = egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            let painter = ctx
                .layer_painter(egui::LayerId::background())
                .with_clip_rect(bounds);
            painter.line_segment(
                [pos2(10.0, 10.0), pos2(50.0, 10.0)],
                egui::Stroke::new(1.0_f32, Color32::WHITE),
            );
            paint_tilted(&painter, pos2(80.0, 70.0), 0.08, || {
                let mut mesh = egui::Mesh::default();
                mesh.add_colored_rect(
                    Rect::from_min_max(pos2(50.0, 60.0), pos2(110.0, 80.0)),
                    Color32::WHITE,
                );
                painter.add(egui::Shape::mesh(mesh));
            });
        });
        let mut meshes = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Mesh(mesh) => Some((mesh, shape.clip_rect)),
            _ => None,
        });
        let (mesh, clip) = meshes.next().unwrap();
        assert_eq!(clip, bounds);
        assert!(
            mesh.vertices.iter().any(
                |vertex| (vertex.pos.y - 60.0).abs() > 0.5 && (vertex.pos.y - 80.0).abs() > 0.5
            )
        );
        assert!(meshes.next().is_none());
        assert!(
            output
                .shapes
                .iter()
                .any(|shape| matches!(shape.shape, egui::Shape::LineSegment { .. }))
        );
    }
}
