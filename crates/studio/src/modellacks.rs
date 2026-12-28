//! *What this model still lacks*, a block of the model workshop: what the game can ask of a figure's model and what the model has of it
//! (`editor_core::modellacks`), with a way to close each gap. A model that has everything is one closed line.

use editor_core::modellacks::{Asked, Has, Lacks};
use eframe::egui;

use crate::modelshop::{anim_help, anim_label};

/// What was asked for in the block.
#[derive(Clone, Debug, PartialEq)]
pub enum Close {
    /// *Make it*: a new clip for the animation.
    Make(String),
    /// The animation plays this clip of the model's files.
    Play(String, String),
    /// *Carry over…*: the animation taken from another model.
    Carry(String),
}

/// The block; `clips`: those the model's files hold; `refusal`: why no clip can be made for it or taken from another.
pub fn show(ui: &mut egui::Ui, id: &str, l: &Lacks, clips: &[(String, f32)], refusal: Option<&str>) -> Option<Close> {
    let mut does = None;
    let head = egui::RichText::new(format!("What this model still lacks: {}", l.said())).strong();
    // (Open or closed is remembered for each of the two: a gap that comes up opens it, the last one closed closes it.)
    let gaps = l.still || l.count() > 0;
    egui::CollapsingHeader::new(head).id_salt(("model lacks", id, gaps)).default_open(gaps).show(ui, |ui| {
        if l.still {
            ui.label("It has no skeleton, so nothing of it moves. A rig template under Skeleton gives it one, with its animations.");
            return;
        }
        if let (Some(why), true) = (refusal, l.count() > 0) {
            ui.weak(why);
        }
        for a in l.missing() {
            row(ui, id, a, clips, refusal.is_none(), &mut does);
        }
        let mut lacking: Vec<String> = Vec::new();
        for b in l.bones.iter().filter(|b| b.found.is_none()) {
            if l.holds {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("No bone for the {}", b.what)).on_hover_text(format!("The game looks for {}, capitals or not", b.names));
                    ui.label(b.without);
                });
            } else {
                lacking.push(b.what.to_string());
            }
        }
        if !lacking.is_empty() {
            ui.weak(format!("It has no bone for: {}. Nobody with this model holds anything, so nothing misses them.", lacking.join(", ")));
        }
        let has: Vec<String> = l.anims.iter().filter(|a| !a.lacks()).map(|a| anim_label(&a.anim)).collect();
        if !has.is_empty() {
            ui.weak(format!("It has: {}.", has.join(", ")));
        }
        let bones: Vec<String> = l.bones.iter().filter_map(|b| b.found.as_ref().map(|f| format!("{} {f}", b.what))).collect();
        if !bones.is_empty() {
            ui.weak(format!("Bones the game goes by: {}.", bones.join(", ")));
        }
        let others: Vec<&Asked> = l.others.iter().filter(|a| a.lacks()).collect();
        if !others.is_empty() {
            egui::CollapsingHeader::new(format!("Other animations the game knows ({})", others.len())).id_salt(("model lacks others", id)).show(ui, |ui| {
                ui.weak("Nothing in this project asks this model for them.");
                for a in others {
                    row(ui, id, a, clips, refusal.is_none(), &mut does);
                }
            });
        }
    });
    does
}

/// An animation without a clip: who asks for it, what the game does meanwhile, the ways to give it one.
fn row(ui: &mut egui::Ui, id: &str, a: &Asked, clips: &[(String, f32)], makes: bool, does: &mut Option<Close>) {
    let name = anim_label(&a.anim);
    let said = |r: egui::Response, what: &str| r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{what}: {name}")));
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(&name).strong()).on_hover_text(anim_help(&a.anim));
        if !a.by.is_empty() {
            ui.weak(format!("for {}", a.by));
        }
        if let Has::Gone(c) = &a.has {
            ui.colored_label(ui.visuals().warn_fg_color, format!("plays {c}, which its files don't hold"));
        }
        if let Has::Unused(c) = &a.has {
            let r = ui.small_button(format!("Use {c}")).on_hover_text("Its files hold a clip whose name says it is this one: the animation plays it from now on");
            if r.clicked() {
                *does = Some(Close::Play(a.anim.clone(), c.clone()));
            }
            said(r, "Use its clip");
        }
        if makes {
            let r = ui.small_button("Make it").on_hover_text("A new clip in the 3D view above, from the standing pose. Once it is saved, the animation plays it");
            if r.clicked() {
                *does = Some(Close::Make(a.anim.clone()));
            }
            said(r, "Make it");
        }
        if !clips.is_empty() {
            egui::ComboBox::from_id_salt(("lacks clip", id, &a.anim))
                .selected_text("Map a clip")
                .width(110.0)
                .show_ui(ui, |ui| {
                    for (clip, secs) in clips {
                        if ui.selectable_label(false, format!("{clip}  ·  {secs:.1} s")).clicked() {
                            *does = Some(Close::Play(a.anim.clone(), clip.clone()));
                        }
                    }
                })
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Map a clip: {name}")));
        }
        if makes {
            let r = ui.small_button("Carry over…").on_hover_text("The clip another model plays, carried over to this one's bones; its skeleton may be another");
            if r.clicked() {
                *does = Some(Close::Carry(a.anim.clone()));
            }
            said(r, "Carry over");
        }
        ui.weak(a.without);
    });
}
