//! Dockable editor for Roblox-native visual effects.
//!
//! This first implementation edits the actual DataModel properties of selected
//! ParticleEmitter, Beam, and Trail instances. Values remain ordinary Roblox
//! properties and are therefore serialized by the normal place/model exporters.

use egui::{Color32, RichText};
use rbx_dom_weak::{ustr, types::{ContentId, Ref, Variant, Vector3, NumberRange, NumberSequence, NumberSequenceKeypoint, Color3, ColorSequence, ColorSequenceKeypoint}};
use rbx_dom_weak::InstanceBuilder;

use crate::app::Editor;

#[derive(Clone, Copy)]
struct NumericField {
    name: &'static str,
    min: f64,
    max: f64,
    step: f64,
}

const PARTICLE_FIELDS: &[NumericField] = &[
    NumericField { name: "Rate", min: 0.0, max: 1000.0, step: 1.0 },
    NumericField { name: "LightEmission", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "LightInfluence", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "VelocityInheritance", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "Drag", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "ZOffset", min: -10.0, max: 10.0, step: 0.1 },
];

const BEAM_FIELDS: &[NumericField] = &[
    NumericField { name: "LightEmission", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "LightInfluence", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "Width0", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "Width1", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "TextureLength", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "TextureSpeed", min: -100.0, max: 100.0, step: 0.1 },
];

const TRAIL_FIELDS: &[NumericField] = &[
    NumericField { name: "LightEmission", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "LightInfluence", min: 0.0, max: 1.0, step: 0.01 },
    NumericField { name: "Lifetime", min: 0.0, max: 60.0, step: 0.05 },
    NumericField { name: "MinLength", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "TextureLength", min: 0.0, max: 100.0, step: 0.1 },
    NumericField { name: "TextureSpeed", min: -100.0, max: 100.0, step: 0.1 },
];

fn number(value: &Variant) -> Option<f64> {
    match value {
        Variant::Float32(v) => Some(*v as f64),
        Variant::Float64(v) => Some(*v),
        Variant::Int32(v) => Some(*v as f64),
        Variant::Int64(v) => Some(*v as f64),
        _ => None,
    }
}

fn set_number(value: &Variant, next: f64) -> Variant {
    match value {
        Variant::Float64(_) => Variant::Float64(next),
        Variant::Int32(_) => Variant::Int32(next.round() as i32),
        Variant::Int64(_) => Variant::Int64(next.round() as i64),
        _ => Variant::Float32(next as f32),
    }
}

fn numeric_value(instance: &rbx_dom_weak::Instance, field: &str) -> Option<f64> {
    instance.properties.get(&ustr(field)).and_then(number).or_else(|| match field {
        "Rate" => Some(20.0),
        "LightEmission" => Some(0.0),
        "LightInfluence" => Some(1.0),
        "VelocityInheritance" => Some(0.0),
        "Drag" | "ZOffset" | "TextureSpeed" => Some(0.0),
        "Width0" | "Width1" | "TextureLength" => Some(1.0),
        "Lifetime" => Some(2.0),
        "MinLength" => Some(0.0),
        _ => None,
    })
}

fn fields_for(class: &str) -> &'static [NumericField] {
    match class {
        "ParticleEmitter" | "ParticleEmitter2D" => PARTICLE_FIELDS,
        "Beam" => BEAM_FIELDS,
        "Trail" => TRAIL_FIELDS,
        _ => &[],
    }
}

impl Editor {
    fn vfx_create(&mut self, class: &str) {
        let selected = self.game.doc.selection.last().copied();
        let selected_class = selected.and_then(|r| self.game.doc.class_of(r)).map(|c| c.to_string());
        let selected_parent = selected.and_then(|r| self.game.doc.dom.get_by_ref(r).map(|i| i.parent()));
        let base = match (selected, selected_class.as_deref()) {
            (Some(r), Some("Attachment")) => selected_parent.filter(|p| {
                self.game.doc.class_of(*p).is_some_and(|c| rustudio_core::doc::is_a(&c, "BasePart"))
            }),
            (Some(r), Some(c)) if rustudio_core::doc::is_a(c, "BasePart") => Some(r),
            _ => None,
        };

        if class == "ParticleEmitter" {
            let Some(base) = base else {
                self.warn("Select a BasePart or Attachment before adding a ParticleEmitter.");
                return;
            };
            let attachment = if selected_class.as_deref() == Some("Attachment") {
                selected.unwrap()
            } else {
                self.game.doc.insert(base, InstanceBuilder::new("Attachment").with_name("VFXAttachment"))
            };
            let emitter = self.game.doc.insert(attachment, InstanceBuilder::new(class).with_name(class));
            self.select(vec![emitter]);
            return;
        }

        if class == "Attachment" || class == "Beam" || class == "Trail" {
            let Some(base) = base else {
                self.warn("Select a BasePart first. Roblox Attachments, Beams, and Trails must be connected to a BasePart.");
                return;
            };
            if class == "Attachment" {
                let created = self.game.doc.insert(base, InstanceBuilder::new(class).with_name("VFXAttachment"));
                self.select(vec![created]);
                return;
            }
            let a0 = self.game.doc.insert(base, InstanceBuilder::new("Attachment").with_name("Attachment0"));
            let a1 = self.game.doc.insert(base, InstanceBuilder::new("Attachment").with_name("Attachment1"));
            self.game.doc.set_props(
                "Position VFX attachments",
                vec![(a1, ustr("Position"), Variant::Vector3(Vector3::new(2.0, 0.0, 0.0)))],
                None,
            );
            let effect = self.game.doc.insert(base, InstanceBuilder::new(class).with_name(class));
            self.game.doc.set_props(
                &format!("Connect {class} attachments"),
                vec![
                    (effect, ustr("Attachment0"), Variant::Ref(a0)),
                    (effect, ustr("Attachment1"), Variant::Ref(a1)),
                ],
                None,
            );
            self.select(vec![effect]);
        }
    }

    fn vfx_apply_particle_preset(&mut self, reference: Ref, preset: &str) {
        let (rate, lifetime, speed, spread, drag, size, transparency, colors) = match preset {
            "Spark Burst" => (0.0, (0.45, 0.9), (18.0, 30.0), (180.0, 180.0), 0.0,
                vec![(0.0, 0.25), (1.0, 0.0)], vec![(0.0, 0.0), (1.0, 1.0)],
                vec![(0.0, Color3::new(1.0, 0.85, 0.25)), (1.0, Color3::new(1.0, 0.25, 0.05))]),
            "Soft Smoke" => (8.0, (2.0, 4.0), (1.0, 3.0), (18.0, 18.0), 3.0,
                vec![(0.0, 0.5), (1.0, 3.0)], vec![(0.0, 0.35), (1.0, 1.0)],
                vec![(0.0, Color3::new(0.55, 0.57, 0.6)), (1.0, Color3::new(0.2, 0.22, 0.25))]),
            _ => (20.0, (0.4, 0.8), (2.0, 6.0), (12.0, 12.0), 0.5,
                vec![(0.0, 0.35), (1.0, 0.0)], vec![(0.0, 0.05), (1.0, 1.0)],
                vec![(0.0, Color3::new(1.0, 0.9, 0.2)), (0.5, Color3::new(1.0, 0.35, 0.03)), (1.0, Color3::new(0.25, 0.04, 0.01))]),
        };
        let number_sequence = |points: &[(f32, f32)]| NumberSequence {
            keypoints: points.iter().map(|(t, v)| NumberSequenceKeypoint::new(*t, *v, 0.0)).collect(),
        };
        let color_sequence = ColorSequence {
            keypoints: colors.iter().map(|(t, c)| ColorSequenceKeypoint::new(*t, *c)).collect(),
        };
        self.game.doc.set_props(
            &format!("Apply {preset} VFX preset"),
            vec![
                (reference, ustr("Rate"), Variant::Float32(rate)),
                (reference, ustr("Lifetime"), Variant::NumberRange(NumberRange::new(lifetime.0, lifetime.1))),
                (reference, ustr("Speed"), Variant::NumberRange(NumberRange::new(speed.0, speed.1))),
                (reference, ustr("SpreadAngle"), Variant::Vector2(rbx_dom_weak::types::Vector2::new(spread.0, spread.1))),
                (reference, ustr("Drag"), Variant::Float32(drag)),
                (reference, ustr("LightEmission"), Variant::Float32(if preset == "Soft Smoke" { 0.0 } else { 0.8 })),
                (reference, ustr("Size"), Variant::NumberSequence(number_sequence(&size))),
                (reference, ustr("Transparency"), Variant::NumberSequence(number_sequence(&transparency))),
                (reference, ustr("Color"), Variant::ColorSequence(color_sequence)),
            ],
            None,
        );
    }

    /// Draw the VFX workspace. Edits target real Roblox DataModel properties.
    pub(crate) fn vfx_editor_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("VFX Editor");
        ui.label(RichText::new("Roblox-native effects").color(Color32::from_rgb(75, 190, 135)));
        ui.add_space(6.0);
        ui.label("Edit ParticleEmitter, Beam, and Trail instances directly. These are standard Roblox instances and properties, not IMOS-only effects.");
        ui.separator();
        ui.label(RichText::new("Create effect").strong());
        ui.horizontal_wrapped(|ui| {
            if ui.button("＋ Particle Emitter").clicked() { self.vfx_create("ParticleEmitter"); }
            if ui.button("＋ Beam").clicked() { self.vfx_create("Beam"); }
            if ui.button("＋ Trail").clicked() { self.vfx_create("Trail"); }
            if ui.button("＋ Attachment").clicked() { self.vfx_create("Attachment"); }
        });
        ui.weak("ParticleEmitter is inserted under an Attachment. Beam and Trail need two Attachments; assign Attachment0 and Attachment1 in Properties.");
        ui.separator();

        let selected: Vec<Ref> = self.game.doc.selection.clone();
        if selected.is_empty() {
            ui.add_space(12.0);
            ui.weak("Select a ParticleEmitter, Beam, or Trail in Explorer or the viewport to edit it here.");
            return;
        }

        let supported: Vec<(Ref, String, String)> = selected.iter().filter_map(|r| {
            let instance = self.game.doc.dom.get_by_ref(*r)?;
            matches!(instance.class.as_str(), "ParticleEmitter" | "ParticleEmitter2D" | "Beam" | "Trail")
                .then(|| (*r, instance.class.to_string(), instance.name.clone()))
        }).collect();

        if supported.is_empty() {
            ui.add_space(12.0);
            ui.weak("The current selection contains no supported VFX instances.");
            ui.label(format!("{} selected object(s)", selected.len()));
            ui.label("Supported: ParticleEmitter, Beam, Trail.");
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} effect(s) selected", supported.len()));
            if supported.len() != selected.len() {
                ui.weak(format!("{} other object(s) ignored", selected.len() - supported.len()));
            }
        });

        for (reference, class, name) in supported {
            ui.add_space(8.0);
            egui::CollapsingHeader::new(format!("{} — {}", class, name))
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Core properties").strong());
                    for field in fields_for(&class) {
                        let Some(current) = self.game.doc.dom.get_by_ref(reference)
                            .and_then(|instance| numeric_value(instance, field.name)) else {
                                continue;
                            };
                        let mut value = current.clamp(field.min, field.max);
                        ui.horizontal(|ui| {
                            ui.label(field.name);
                            let response = ui.add(
                                egui::DragValue::new(&mut value)
                                    .range(field.min..=field.max)
                                    .speed(field.step)
                                    .max_decimals(3)
                            );
                            if response.changed() {
                                let current = self.game.doc.dom.get_by_ref(reference)
                                    .and_then(|instance| instance.properties.get(&ustr(field.name))).cloned();
                                self.game.doc.set_props(
                                    &format!("Set VFX {}", field.name),
                                    vec![(reference, ustr(field.name), current.as_ref()
                                        .map(|v| set_number(v, value))
                                        .unwrap_or(Variant::Float32(value as f32)))],
                                    Some(format!("vfx:{}", field.name)),
                                );
                            }
                        });
                    }
                    if class == "ParticleEmitter" || class == "ParticleEmitter2D" {
                        self.vfx_particle_ranges(ui, reference);
                        self.vfx_particle_toggles(ui, reference);
                        ui.separator();
                        ui.label(RichText::new("Live preview").strong());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Emit 1").clicked() {
                                rustudio_render::effects::emit(self.game.doc.id, reference, 1);
                            }
                            if ui.button("Emit 20").clicked() {
                                rustudio_render::effects::emit(self.game.doc.id, reference, 20);
                            }
                            if ui.button("Clear particles").clicked() {
                                rustudio_render::effects::clear(self.game.doc.id, reference);
                            }
                        });
                        ui.weak("Preview runs in the 3D viewport using the same Roblox effect simulation.");
                        ui.separator();
                        ui.label(RichText::new("Quick presets").strong());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Spark Burst").clicked() { self.vfx_apply_particle_preset(reference, "Spark Burst"); }
                            if ui.button("Soft Smoke").clicked() { self.vfx_apply_particle_preset(reference, "Soft Smoke"); }
                            if ui.button("Fire").clicked() { self.vfx_apply_particle_preset(reference, "Fire"); }
                        });
                    } else {
                        self.vfx_enabled_toggle(ui, reference);
                        self.vfx_attachment_pickers(ui, reference);
                        self.vfx_texture_field(ui, reference);
                    }
                    if class == "ParticleEmitter" || class == "ParticleEmitter2D" {
                        self.vfx_texture_field(ui, reference);
                    }
                    ui.separator();
                    ui.label(RichText::new("Curve editors").strong());
                    ui.horizontal_wrapped(|ui| {
                        if class == "ParticleEmitter" || class == "ParticleEmitter2D" {
                            if ui.button("Color gradient").clicked() { self.open_color_sequence_editor(&[reference], "Color"); }
                            if ui.button("Size curve").clicked() { self.open_number_sequence_editor(&[reference], "Size"); }
                            if ui.button("Transparency curve").clicked() { self.open_number_sequence_editor(&[reference], "Transparency"); }
                            if ui.button("Squash curve").clicked() { self.open_number_sequence_editor(&[reference], "Squash"); }
                        } else if class == "Beam" || class == "Trail" {
                            if ui.button("Color gradient").clicked() { self.open_color_sequence_editor(&[reference], "Color"); }
                            if ui.button("Transparency curve").clicked() { self.open_number_sequence_editor(&[reference], "Transparency"); }
                            if class == "Trail" && ui.button("Width curve").clicked() { self.open_number_sequence_editor(&[reference], "WidthScale"); }
                        }
                    });
                });
        }
    }

    fn vfx_particle_ranges(&mut self, ui: &mut egui::Ui, reference: Ref) {
        for property in ["Lifetime", "Speed", "Rotation", "RotSpeed"] {
            let range = self.game.doc.dom.get_by_ref(reference)
                .and_then(|i| i.properties.get(&ustr(property)))
                .and_then(|v| if let Variant::NumberRange(r) = v { Some((r.min as f64, r.max as f64)) } else { None })
                .or_else(|| match property {
                    "Lifetime" => Some((5.0, 10.0)),
                    "Speed" => Some((5.0, 5.0)),
                    "Rotation" | "RotSpeed" => Some((0.0, 0.0)),
                    _ => None,
                });
            if let Some((mut min, mut max)) = range {
                ui.horizontal(|ui| {
                    ui.label(property);
                    let a = ui.add(egui::DragValue::new(&mut min).speed(0.05).max_decimals(2)).changed();
                    let b = ui.add(egui::DragValue::new(&mut max).speed(0.05).max_decimals(2)).changed();
                    if a || b {
                        let lo = min.min(max).max(0.0) as f32;
                        let hi = min.max(max).max(lo as f64) as f32;
                        self.game.doc.set_props(
                            &format!("Set VFX {property}"),
                            vec![(reference, ustr(property), Variant::NumberRange(rbx_dom_weak::types::NumberRange::new(lo, hi)))],
                            Some(format!("vfx:{property}")),
                        );
                    }
                });
            }
        }
        let spread = self.game.doc.dom.get_by_ref(reference)
            .and_then(|i| i.properties.get(&ustr("SpreadAngle")))
            .and_then(|v| if let Variant::Vector2(v) = v { Some((v.x as f64, v.y as f64)) } else { None })
            .or(Some((0.0, 0.0)));
        if let Some((mut x, mut y)) = spread {
            ui.horizontal(|ui| {
                ui.label("SpreadAngle");
                let a = ui.add(egui::DragValue::new(&mut x).range(0.0..=180.0).speed(1.0)).changed();
                let b = ui.add(egui::DragValue::new(&mut y).range(0.0..=180.0).speed(1.0)).changed();
                if a || b {
                    self.game.doc.set_props(
                        "Set VFX SpreadAngle",
                        vec![(reference, ustr("SpreadAngle"), Variant::Vector2(rbx_dom_weak::types::Vector2::new(x as f32, y as f32)))],
                        Some("vfx:SpreadAngle".to_string()),
                    );
                }
            });
        }
    }

    fn vfx_particle_toggles(&mut self, ui: &mut egui::Ui, reference: Ref) {
        for property in ["Enabled", "LockedToPart"] {
            let mut value = self.game.doc.dom.get_by_ref(reference)
                .and_then(|i| i.properties.get(&ustr(property)))
                .and_then(|v| if let Variant::Bool(v) = v { Some(*v) } else { None })
                .unwrap_or(property == "Enabled");
            if ui.checkbox(&mut value, property).changed() {
                self.game.doc.set_props(
                    &format!("Set VFX {property}"),
                    vec![(reference, ustr(property), Variant::Bool(value))],
                    None,
                );
            }
        }
    }

    fn vfx_attachment_pickers(&mut self, ui: &mut egui::Ui, reference: Ref) {
        let attachments: Vec<(Ref, String)> = self.game.doc.dom.descendants()
            .filter(|i| i.class == "Attachment")
            .map(|i| (i.referent(), i.name.clone()))
            .collect();
        if attachments.is_empty() {
            ui.weak("Create or select Attachments to connect this effect.");
            return;
        }
        for property in ["Attachment0", "Attachment1"] {
            let current = self.game.doc.dom.get_by_ref(reference)
                .and_then(|i| i.properties.get(&ustr(property)))
                .and_then(|v| if let Variant::Ref(r) = v { Some(*r) } else { None });
            let selected_name = current.and_then(|r| attachments.iter().find(|(a, _)| *a == r).map(|(_, n)| n.as_str()))
                .unwrap_or("Choose attachment");
            egui::ComboBox::from_id_salt((reference, property))
                .selected_text(format!("{property}: {selected_name}"))
                .show_ui(ui, |ui| {
                    for (attachment, name) in &attachments {
                        let label = format!("{name} ({:?})", attachment);
                        if ui.selectable_label(current == Some(*attachment), label).clicked() {
                            self.game.doc.set_props(
                                &format!("Set VFX {property}"),
                                vec![(reference, ustr(property), Variant::Ref(*attachment))],
                                None,
                            );
                        }
                    }
                });
        }
    }

    /// Edit Roblox's ContentId texture property without introducing an IMOS-only asset type.
    fn vfx_texture_field(&mut self, ui: &mut egui::Ui, reference: Ref) {
        let current = self.game.doc.dom.get_by_ref(reference)
            .and_then(|instance| instance.properties.get(&ustr("Texture")))
            .and_then(|value| match value {
                Variant::ContentId(content) => Some(content.as_str().to_string()),
                Variant::String(value) => Some(value.clone()),
                Variant::Content(content) => content.as_uri().map(str::to_string),
                _ => None,
            })
            .unwrap_or_default();
        let mut edited = current.clone();
        ui.horizontal(|ui| {
            ui.label("Texture");
            let response = ui.add(
                egui::TextEdit::singleline(&mut edited)
                    .hint_text("rbxassetid://…")
                    .desired_width(ui.available_width())
            );
            let commit = response.lost_focus()
                && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if commit && edited.trim() != current {
                let value = edited.trim();
                let content = if value.is_empty() {
                    ContentId::from("")
                } else if value.chars().all(|ch| ch.is_ascii_digit()) {
                    ContentId::from(format!("rbxassetid://{value}"))
                } else {
                    ContentId::from(value)
                };
                self.game.doc.set_props(
                    "Set VFX Texture",
                    vec![(reference, ustr("Texture"), Variant::ContentId(content))],
                    None,
                );
            }
        });
        ui.weak("Paste a Roblox asset URI or numeric image asset ID, then press Enter.");
    }

    fn vfx_enabled_toggle(&mut self, ui: &mut egui::Ui, reference: Ref) {
        let mut value = self.game.doc.dom.get_by_ref(reference)
            .and_then(|i| i.properties.get(&ustr("Enabled")))
            .and_then(|v| if let Variant::Bool(v) = v { Some(*v) } else { None })
            .unwrap_or(true);
        if ui.checkbox(&mut value, "Enabled").changed() {
            self.game.doc.set_props(
                "Set VFX Enabled",
                vec![(reference, ustr("Enabled"), Variant::Bool(value))],
                None,
            );
        }
    }
}
