//! An editor-only 3D collaborator. Project and depth-sort its faces without
//! allocating instances in the user's place or adding anything to exports.
use crate::app::Editor;
use egui::{Align2, Color32, FontId, Painter, Rect, Shape, Stroke, Vec2};
use glam::{Quat, Vec3};
impl Editor {
    pub(crate) fn draw_collaborators(&mut self, p: &Painter, rect: Rect) {
        let doc = self.game.scene.doc_id;
        if self.mcp.hide_avatar {
            return;
        }
        let mut names: Vec<String> = self
            .mcp
            .clients()
            .into_iter()
            .filter(|c| c.last_seen.elapsed().as_secs() < 180)
            .map(|c| {
                c.name
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(28)
                    .collect::<String>()
            })
            .filter(|s| !s.trim().is_empty())
            .collect();
        names.sort();
        names.dedup();
        names.truncate(6);
        let eye = self
            .mcp
            .drone
            .filter(|(id, _, at)| *id == doc && at.elapsed().as_secs() < 45)
            .map(|(_, v, _)| v);
        if names.is_empty() && eye.is_some() {
            names.push("AI observer".into())
        }
        if names.is_empty() {
            self.mcp.presence_anchor = None;
            return;
        }
        let cam = &self.game.cam;
        let time = p.ctx().input(|i| i.time) as f32;
        if self.mcp.presence_anchor.is_none_or(|(d, _)| d != doc) {
            let distance = cam.pos.distance(cam.focus).clamp(9., 34.);
            self.mcp.presence_anchor = Some((
                doc,
                cam.pos + cam.forward() * distance + cam.right() * distance * 0.29,
            ));
        }
        let base = self.mcp.presence_anchor.unwrap().1;
        let p = p.with_clip_rect(rect);
        for (index, name) in names.iter().enumerate() {
            let phase = time * 2.3 + index as f32;
            let origin = if index == 0 {
                eye.unwrap_or(base)
            } else {
                base - cam.right() * 3.3 * index as f32
            } + Vec3::Y * (0.14 * phase.sin());
            let to_cam = cam.pos - origin;
            if to_cam.length() < 3. || cam.forward().dot(-to_cam) < 2. {
                continue;
            }
            let Some(label) = cam.project(rect, origin + Vec3::Y * 1.66) else {
                continue;
            };
            if !rect.expand(60.).contains(label) {
                continue;
            }
            let spin = Quat::from_rotation_y(to_cam.x.atan2(to_cam.z) - 0.36 + 0.12 * phase.sin());
            let mut faces = Vec::with_capacity(42);
            let mut block = |center: Vec3, size: Vec3, angle: f32, rgb: [u8; 3]| {
                let q = Quat::from_rotation_z(angle);
                let corners: [Vec3; 8] = std::array::from_fn(|i| {
                    let dir = Vec3::new(
                        if i & 1 == 0 { -1. } else { 1. },
                        if i & 2 == 0 { -1. } else { 1. },
                        if i & 4 == 0 { -1. } else { 1. },
                    );
                    origin + spin * (center + q * (dir * size * 0.5))
                });
                for (idx, light) in [
                    ([0, 1, 3, 2], 0.55),
                    ([4, 5, 7, 6], 1.),
                    ([0, 1, 5, 4], 0.46),
                    ([2, 3, 7, 6], 1.15),
                    ([0, 4, 6, 2], 0.73),
                    ([1, 5, 7, 3], 0.80),
                ] {
                    let pts = idx.map(|i| corners[i]);
                    let depth = pts
                        .iter()
                        .map(|v| (*v - cam.pos).dot(cam.forward()))
                        .sum::<f32>()
                        * 0.25;
                    let Some(poly) = pts
                        .iter()
                        .map(|&v| cam.project(rect, v))
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    let [r, g, b] = rgb.map(|v| (v as f32 * light) as u8);
                    faces.push((
                        depth,
                        Shape::convex_polygon(
                            poly,
                            Color32::from_rgb(r, g, b),
                            Stroke::new(0.45, Color32::from_rgb(27, 126, 176)),
                        ),
                    ));
                }
            };
            block(
                Vec3::Y * 0.19,
                Vec3::new(1.06, 1.05, 0.60),
                0.,
                [14, 97, 174],
            );
            block(
                Vec3::Y * 1.10,
                Vec3::new(0.83, 0.73, 0.76),
                0.,
                [179, 239, 255],
            );
            block(
                Vec3::new(0., 1.11, 0.4),
                Vec3::new(0.75, 0.34, 0.07),
                0.,
                [7, 20, 47],
            );
            block(
                Vec3::new(0., 0.33, 0.31),
                Vec3::new(0.28, 0.28, 0.04),
                0.785,
                [79, 240, 255],
            );
            for side in [-1., 1.] {
                block(
                    Vec3::new(side * 0.17, 1.12, 0.45),
                    Vec3::new(0.09, 0.16, 0.04),
                    0.,
                    [88, 255, 255],
                );
                block(
                    Vec3::new(side * 0.84, 0.20 + side * 0.06 * phase.cos(), 0.),
                    Vec3::new(0.44, 0.96, 0.54),
                    side * (0.16 + 0.06 * phase.sin()),
                    [60, 187, 242],
                );
                block(
                    Vec3::new(side * 0.30, -0.81, 0.),
                    Vec3::new(0.49, 0.90, 0.54),
                    side * 0.07,
                    [17, 54, 101],
                );
            }
            faces.sort_by(|a, b| b.0.total_cmp(&a.0));
            p.extend(faces.into_iter().map(|(_, s)| s));
            let cyan = Color32::from_rgb(92, 225, 255);
            let tag = p.layout_no_wrap(name.clone(), FontId::proportional(12.), Color32::WHITE);
            let r = Align2::CENTER_BOTTOM.anchor_size(label, tag.size() + Vec2::new(20., 8.));
            p.rect_filled(r, 7., Color32::from_rgba_unmultiplied(3, 12, 25, 228));
            p.circle_filled(r.left_center() + Vec2::X * 6., 2.3, cyan);
            p.galley(r.min + Vec2::new(12., 4.), tag, Color32::WHITE);
            p.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
}
