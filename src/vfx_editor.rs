//! Dockable editor for Roblox-native visual effects.
//!
//! This first implementation edits the actual DataModel properties of selected
//! ParticleEmitter, Beam, and Trail instances. Values remain ordinary Roblox
//! properties and are therefore serialized by the normal place/model exporters.

use egui::{Color32, RichText};
use rbx_dom_weak::types::{Ref, Variant};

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
    NumericField { name: "VelocitySpread", min: 0.0, max: 180.0, step: 1.0 },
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

fn fields_for(class: &str) -> &'static [NumericField] {
    match class {
        "ParticleEmitter" | "ParticleEmitter2D" => PARTICLE_FIELDS,
        "Beam" => BEAM_FIELDS,
        "Trail" => TRAIL_FIELDS,
        _ => &[],
    }
}

impl Editor {
    /// Draw the VFX workspace. Edits target real Roblox DataModel properties.
    pub(crate) fn vfx_editor_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("VFX Editor");
        ui.label(RichText::new("Roblox-native effects").color(Color32::from_rgb(75, 190, 135)));
        ui.add_space(6.0);
        ui.label("Edit ParticleEmitter, Beam, and Trail instances directly. These are standard Roblox instances and properties, not IMOS-only effects.");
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
                            .and_then(|instance| instance.properties.get(field.name))
                            .and_then(number) else {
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
                                if let Some(instance) = self.game.doc.dom.get_by_ref_mut(reference) {
                                    if let Some(property) = instance.properties.get_mut(field.name) {
                                        *property = set_number(property, value);
                                    }
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.weak("Color, Size, Transparency, and WidthScale use the existing sequence editors in the Properties panel.");
                });
        }
    }
}
