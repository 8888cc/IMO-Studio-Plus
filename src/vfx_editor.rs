//! Dockable editor for Roblox-native visual effects.
//!
//! This first implementation edits the actual DataModel properties of selected
//! ParticleEmitter, Beam, and Trail instances. Values remain ordinary Roblox
//! properties and are therefore serialized by the normal place/model exporters.

use egui::{Color32, RichText};
use rbx_dom_weak::{ustr, types::{Ref, Variant, Vector3}};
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
    instance.properties.get(field).and_then(number).or_else(|| match field {
        "Rate" => Some(20.0),
        "LightEmission" => Some(0.0),
        "LightInfluence" => Some(1.0),
        "Drag" | "ZOffset" | "TextureSpeed" => Some(0.0),
        "Width0" | "Width1" | "TextureLength" => Some(1.0),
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
        let parent = self.game.doc.selection.last().copied()
            .filter(|r| self.game.doc.exists(*r))
            .filter(|r| self.game.doc.dom.get_by_ref(*r).is_some_and(|i| {
                matches!(i.class.as_str(), "Part" | "MeshPart" | "UnionOperation" | "Attachment")
            }))
            .or_else(|| self.game.doc.workspace())
            .unwrap_or_else(|| self.game.doc.default_parent());
        if class == "ParticleEmitter" {
            let attachment = if self.game.doc.dom.get_by_ref(parent).is_some_and(|i| i.class == "Attachment") {
                parent
            } else {
                self.game.doc.insert(parent, InstanceBuilder::new("Attachment").with_name("VFXAttachment"))
            };
            let emitter = self.game.doc.insert(attachment, InstanceBuilder::new(class).with_name(class));
            self.select(vec![emitter]);
        } else if class == "Beam" || class == "Trail" {
            let a0 = self.game.doc.insert(parent, InstanceBuilder::new("Attachment").with_name("Attachment0"));
            let a1 = self.game.doc.insert(parent, InstanceBuilder::new("Attachment").with_name("Attachment1"));
            let effect = self.game.doc.insert(parent, InstanceBuilder::new(class).with_name(class));
            self.game.doc.set_props(
                &format!("Create {class} attachments"),
                vec![
                    (effect, ustr("Attachment0"), Variant::Ref(a0)),
                    (effect, ustr("Attachment1"), Variant::Ref(a1)),
                    (a1, ustr("Position"), Variant::Vector3(Vector3::new(2.0, 0.0, 0.0))),
                ],
                None,
            );
            self.select(vec![effect]);
        } else {
            let created = self.game.doc.insert(parent, InstanceBuilder::new(class).with_name(class));
            self.select(vec![created]);
        }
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
                .then(|| (*r, instance.class.clone(), instance.name.clone()))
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
                                    .and_then(|instance| instance.properties.get(field.name)).cloned();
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
                    } else {
                        self.vfx_enabled_toggle(ui, reference);
                        self.vfx_attachment_pickers(ui, reference);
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
                .and_then(|i| i.properties.get(property))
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
                        let hi = min.max(max).max(lo) as f32;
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
            .and_then(|i| i.properties.get("SpreadAngle"))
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
        for property in ["Enabled", "LockedToPart", "VelocityInheritance"] {
            let mut value = self.game.doc.dom.get_by_ref(reference)
                .and_then(|i| i.properties.get(property))
                .and_then(|v| if let Variant::Bool(v) = v { Some(*v) } else { None })
                .unwrap_or(property != "VelocityInheritance");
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
                .and_then(|i| i.properties.get(property))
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

    fn vfx_enabled_toggle(&mut self, ui: &mut egui::Ui, reference: Ref) {
        let mut value = self.game.doc.dom.get_by_ref(reference)
            .and_then(|i| i.properties.get("Enabled"))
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
