//! *Made by the figure kit*, a block of the model workshop on the starter library's figures and what they wear: what was changed by hand on what the
//! kit's scripts built (`editor_core::kitmade`), each with *Put back as built*. A model that isn't the kit's has no such block.

use editor_core::kitmade::KitPart;
use editor_core::Workspace;
use eframe::egui;

const HELP: &str = "kit | kit putback clips|fits|build";

/// What putting back does, for the button of `part`.
fn help(part: KitPart, piece: bool) -> &'static str {
    match part {
        KitPart::Clips => "Its animations play the clips the kit gave them again. The clips made in the editor stay in their file, to be played again or deleted in the 3D view",
        KitPart::Fits if piece => "It sits as it was built, on every figure",
        KitPart::Fits => "These pieces sit on this figure as they were built. One that is fitted on every figure stays so on the others: its own tab puts it back everywhere",
        KitPart::Build => "Its bones as wide and as deep as the kit made them (a slim figure is slim again)",
    }
}

/// The block; what was done, said.
pub fn show(ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Option<Result<String, String>> {
    let c = ws.kit_changes(id)?;
    let mut does = None;
    let head = egui::RichText::new(format!("Made by the figure kit: {}", if c.none() { "as built" } else { "changed by hand" })).strong();
    // (Open or closed is remembered for each of the two, as the list of what it lacks does.)
    egui::CollapsingHeader::new(head).id_salt(("figure kit", id, c.none())).default_open(!c.none()).show(ui, |ui| {
        for part in KitPart::ALL {
            let said = c.said(part);
            if said.is_empty() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(said);
                if c.any(part) {
                    let r = ui.small_button("Put back as built").on_hover_text(help(part, c.piece));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Put back as built: {}", part.word())));
                    if r.clicked() {
                        does = Some(part);
                    }
                }
            });
        }
        ui.weak("The kit's scripts are the source of this model. A rebuild of the kit keeps the clips, fits and proportions changed by hand; anything else changed in the form below it writes anew.");
    });
    does.map(|p| ws.kit_put_back(id, p))
}

/// `kit` (prints what was changed by hand) and `kit putback clips|fits|build` of the script.
pub fn word(ws: &mut Workspace, id: &str, args: &[String]) -> Result<String, String> {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match arg(1) {
        "" => {
            let c = ws.kit_changes(id).ok_or_else(|| format!("{id} is no model of the figure kit"))?;
            let said: Vec<String> = KitPart::ALL.into_iter().map(|p| c.said(p)).filter(|s| !s.is_empty()).collect();
            Ok(format!("Made by the figure kit: {}", if said.is_empty() { "as built".to_string() } else { said.join("; ") }))
        }
        "putback" => ws.kit_put_back(id, KitPart::ALL.into_iter().find(|p| p.word() == arg(2)).ok_or(HELP)?),
        _ => Err(HELP.into()),
    }
}
