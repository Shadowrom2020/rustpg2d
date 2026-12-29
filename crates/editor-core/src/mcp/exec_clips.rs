//! Agent tools that make animation clips: `clip_edit`, `clip_key`, the picture of a clip (`model_sheet` with `clip`) and what
//! `model_info` says of a model's bones and the clip being made. The work is `clipedit.rs`'s; nothing here changes the project
//! before a clip is saved.

use rustpg_engine::defs::Appearance;
use rustpg_engine::render::model::{ClipOf, Gear, Orbit};

use crate::clipedit::Numbers;
use crate::workspace::Workspace;

use super::exec::{suggestions, text, Reply};
use super::tools::*;

/// A cell of a clip's picture at enlargement 1 (pixels).
const CELL: u32 = 120;

/// Seconds as short as they can be said: `0`, `0.25`, `1.083`.
fn secs(t: f32) -> String {
    let s = format!("{t:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// What is held in a picture, and what of it can't be seen there: ` It holds crossbow. rope has no 3D model: it isn't shown.`
fn held_said(db: &rustpg_engine::defs::Database, gear: &Gear) -> String {
    let all: Vec<&str> = [&gear.weapon, &gear.offhand, &gear.back].into_iter().flatten().map(String::as_str).collect();
    let (shown, unseen): (Vec<&str>, Vec<&str>) = all.into_iter().partition(|i| db.item(i).is_some_and(|d| d.model.is_some()));
    let mut out = if shown.is_empty() { String::new() } else { format!(" It holds {}.", shown.join(", ")) };
    unseen.iter().for_each(|i| out += &format!(" {i} has no 3D model: it isn't shown."));
    out
}

impl Workspace {
    /// The model `id` named by an agent, or which there are.
    fn clip_model_there(&self, id: &str) -> Result<(), String> {
        let models = &self.project.db.models;
        if !models.iter().any(|m| m.id == id) {
            return Err(format!("no model \"{id}\"{}", suggestions(id, models.iter().map(|m| m.id.as_str()))));
        }
        Ok(())
    }

    /// The clips made for model `id`, and the one being edited with its keys (`model_info`, the clip tools' answers).
    pub(crate) fn clip_lines(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let made = self.made_clips(id);
        if !made.is_empty() {
            let said = |c: &String| {
                let by = self.clip_played_by(id, c);
                if by.is_empty() { c.clone() } else { format!("{c} (played by {})", by.join(", ")) }
            };
            out.push(format!("made here (clip_edit open): {}", made.iter().map(said).collect::<Vec<_>>().join(", ")));
        }
        let (Some(e), Some(m)) = (self.made.edits.get(id), self.assets.models.model(id)) else { return out };
        let (undo, redo) = e.steps();
        out.push(format!("being made: {}, {} s at {} frames a second, {}; steps to undo {undo}, to redo {redo}", e.clip.name, secs(e.clip.duration), e.fps, if e.saved() { "saved" } else { "NOT SAVED (clip_edit save)" }));
        // (Bones with keys at the same moments in one line.)
        let mut rows: Vec<(Vec<f32>, Vec<String>)> = Vec::new();
        for r in e.rows(m) {
            match rows.iter_mut().find(|(t, _)| *t == r.times) {
                Some((_, bones)) => bones.push(r.bone),
                None => rows.push((r.times, vec![r.bone])),
            }
        }
        for (times, bones) in rows {
            out.push(format!("  keys at {}: {}", times.iter().map(|t| secs(*t)).collect::<Vec<_>>().join(", "), bones.join(", ")));
        }
        if let Some((at, bones)) = e.not_keyed(m) {
            out.push(format!("  posed at {} and not keyed: {}", secs(at), bones.join(", ")));
        }
        out
    }

    /// Every bone of model `id` with its parent, its place and its axes at rest; with `at` (a clip, None = the one being made, and a
    /// moment) how it is there too.
    pub(crate) fn bone_lines(&self, id: &str, at: Option<(Option<&str>, f32)>) -> Result<Vec<String>, String> {
        let Some(m) = self.assets.models.model(id) else { return Ok(Vec::new()) };
        let height = self.clip_height(id, m);
        let world = m.pose(None, 0.0);
        let joints = m.joints_at_rest();
        let three = |v: gfx::math::Vec3| format!("{:.2} {:.2} {:.2}", v.x + 0.0, v.y + 0.0, v.z + 0.0);
        let mut out = vec!["bones (NAME < PARENT at PLACE; axes X | Y | Z), x to the model's left, y up, z to the front:".to_string()];
        let now = at.map(|(clip, at)| self.clip_numbers(id, clip, at)).transpose()?;
        if let Some((clip, at, _)) = &now {
            out.push(format!("(turn, move, reach: how it is in {clip} at {} s, as clip_key takes them; * = a key there)", secs(*at)));
        }
        let there = |name: &str| {
            let Some(b) = now.as_ref().and_then(|n| n.2.iter().find(|b| b.0 == name)).map(|b| &b.1) else { return String::new() };
            let said = |what: &str, v: Option<[f32; 3]>| v.map_or(String::new(), |[x, y, z]| format!(" {what} [{x}, {y}, {z}]"));
            format!(";{}{}{}{}", said("turn", Some(b.turned)), said("move", Some(b.moved).filter(|v| self.clip_moves(id, name) || *v != [0.0; 3])), said("reach", b.place), if b.key { " *" } else if b.draft { " (not keyed)" } else { "" })
        };
        out.extend(joints.iter().map(|(node, name, at, parent)| {
            let axes = [world[*node].x_axis, world[*node].y_axis, world[*node].z_axis].map(|a| three(a.truncate().normalize_or_zero()));
            let above = parent.map_or("-", |p| m.nodes[p].name.as_str());
            let reach = if self.clip_ends_limb(id, name) { "; can reach" } else { "" };
            format!("  {name} < {above} at {}; {}{reach}{}", three(*at / height), axes.join(" | "), there(name))
        }));
        Ok(out)
    }

    /// `clip_edit`: a clip begun, opened, changed as a whole, saved, given to animations, let go of.
    pub(crate) fn mcp_clip_edit(&mut self, p: ClipEditParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let id = p.model.as_str();
        self.clip_model_there(id)?;
        let name = || p.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).ok_or("name: the clip's name is needed");
        let op = p.op.as_deref().unwrap_or("");
        let mut said = Vec::new();
        match op {
            "" | "save" => {}
            "new" => said.push(self.clip_new(id, name()?)?),
            "copy" => said.push(self.clip_copy(id, p.from.as_deref().ok_or("from: the clip to copy is needed (model_info lists them)")?, name()?)?),
            "open" => said.push(self.clip_open(id, name()?)?),
            "mirror" => said.push(self.clip_mirror(id)?),
            "undo" | "redo" => said.push(self.clip_step(id, op == "redo")?),
            "discard" => said.push(self.clip_discard(id)?),
            "delete" => said.push(self.clip_delete(id, name()?)?),
            other => return Err(format!("unknown op \"{other}\": new, copy, open, save, discard, delete, mirror, undo or redo")),
        }
        if !matches!(op, "discard" | "delete") {
            // (What was done before a refusal stays done: the answer says both.)
            if let Err(e) = self.clip_whole(id, &p, op == "save", &mut said) {
                return Err(if said.is_empty() { e } else { format!("{}. Then refused: {e}", said.join("; ")) });
            }
        }
        said.extend(self.clip_lines(id));
        let done = said.join("\n");
        if matches!(op, "save" | "delete") || p.plays.as_ref().is_some_and(|a| !a.is_empty()) {
            return self.mcp_after_write(done);
        }
        text(done)
    }

    /// The length, the speed, the save and the animations of a `clip_edit` call, in that order.
    fn clip_whole(&mut self, id: &str, p: &ClipEditParams, save: bool, said: &mut Vec<String>) -> Result<(), String> {
        self.clip_rest(id);
        // (The speed first: the length is whole frames of it.)
        if let Some(fps) = p.fps {
            said.push(self.clip_fps(id, fps)?);
        }
        if let Some(s) = p.length {
            said.push(self.clip_length(id, s)?);
        }
        self.clip_rest(id);
        if save {
            said.push(self.clip_save(id)?);
        }
        for anim in p.plays.iter().flatten() {
            said.push(self.clip_plays(id, anim)?);
        }
        if said.is_empty() && !self.made.edits.contains_key(id) {
            return Err("no clip is being made: clip_edit with op new, copy or open begins one".into());
        }
        Ok(())
    }

    /// `clip_key`: keys of the clip being made, one step of its own.
    pub(crate) fn mcp_clip_key(&mut self, p: ClipKeyParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let id = p.model.as_str();
        self.clip_model_there(id)?;
        let Some(e) = self.made.edits.get(id) else { return Err("no clip is being made: clip_edit with op new, copy or open begins one".into()) };
        if !p.at.is_finite() || p.at < 0.0 || p.at > e.clip.duration + 1e-3 {
            return Err(format!("at {}: the clip lasts {} s (clip_edit length makes it longer)", p.at, secs(e.clip.duration)));
        }
        let (at, own) = (e.moment(p.at), e.clip.name.clone());
        // The bones a removal or a move is about.
        let named = |ws: &Workspace| -> Result<Vec<String>, String> {
            if let Some(n) = p.names.clone().filter(|n| !n.is_empty()) {
                return Ok(n);
            }
            let m = ws.assets.models.model(id).ok_or("not loaded")?;
            let there: Vec<String> = ws.made.edits[id].rows(m).into_iter().filter(|r| r.times.iter().any(|t| (t - at).abs() < 1e-3)).map(|r| r.bone).collect();
            if there.is_empty() { Err(format!("no bone has a key at {} s", secs(at))) } else { Ok(there) }
        };
        let said = match p.op.as_deref().unwrap_or("set") {
            "set" => {
                let bones = p.bones.as_deref().filter(|b| !b.is_empty()).ok_or("bones: [{bone, turn: [x, y, z]}] is needed for set")?;
                let whole = p.whole == Some(true);
                let step = if whole { format!("{} bone(s) through the whole clip", bones.len()) } else { format!("a pose of {} bone(s) at {at:.2} s", bones.len()) };
                let put = self.clip_at_once(id, &step, |ws| {
                    let mut put = Vec::new();
                    for b in bones {
                        if let Some(v) = b.turn {
                            ws.clip_turn(id, &b.bone, v, at)?;
                        }
                        if let Some(v) = b.turn_by {
                            ws.clip_by(id, &b.bone, Numbers::Turn, v, at)?;
                        }
                        if let Some(v) = b.place {
                            ws.clip_move(id, &b.bone, v, at)?;
                        }
                        if let Some(v) = b.move_by {
                            ws.clip_by(id, &b.bone, Numbers::Move, v, at)?;
                        }
                        let mut there = match b.reach {
                            Some(v) => Some(ws.clip_reach(id, &b.bone, v, at)?),
                            None => None,
                        };
                        if let Some(v) = b.reach_by {
                            there = Some(ws.clip_by(id, &b.bone, Numbers::Reach, v, at)?);
                        }
                        if whole {
                            put.push(ws.clip_key_all(id, &b.bone, at)?);
                        } else {
                            put.extend(there.map(|t| t.replace(", not keyed yet", "")));
                            if let Some(t) = b.turn_by.and_then(|_| ws.clip_bone(id, &b.bone, at).ok()).map(|n| n.turned) {
                                put.push(format!("{} is turned to {} {} {}", b.bone, t[0], t[1], t[2]));
                            }
                            ws.clip_key(id, &b.bone, at)?;
                        }
                    }
                    Ok(put)
                })?;
                let named = bones.iter().map(|b| b.bone.as_str()).collect::<Vec<_>>().join(", ");
                let head = if whole { format!("Changed through the whole clip: {named}") } else { format!("Keyed at {} s: {named}", secs(at)) };
                std::iter::once(head).chain(put).collect::<Vec<_>>().join("\n")
            }
            op @ ("paste" | "paste_mirrored") => {
                self.clip_copy_pose(id, Some(p.from_clip.as_deref().unwrap_or(&own)), p.from_at.unwrap_or(0.0))?;
                self.clip_paste(id, op == "paste_mirrored", at)?
            }
            "remove" => {
                let names = named(self)?;
                self.clip_at_once(id, &format!("the keys at {at:.2} s removed"), |ws| names.iter().try_for_each(|b| ws.clip_unkey(id, b, at).map(|_| ())))?;
                format!("Removed the keys at {} s of {}", secs(at), names.join(", "))
            }
            "move" => {
                let to = p.to.ok_or("to: the moment the keys go to is needed")?;
                let names = named(self)?;
                self.clip_at_once(id, &format!("the keys at {at:.2} s moved"), |ws| names.iter().try_for_each(|b| ws.clip_move_key(id, b, at, to).map(|_| ())))?;
                format!("Moved the keys at {} s to {} s of {}", secs(at), secs(to), names.join(", "))
            }
            other => return Err(format!("unknown op \"{other}\": set, paste, paste_mirrored, remove or move")),
        };
        text(format!("{said}\n{}", self.clip_lines(id).join("\n")))
    }

    /// `carry_clips`: the map of two skeletons said and corrected, clips carried through it.
    pub(crate) fn mcp_carry_clips(&mut self, p: CarryClipsParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        self.clip_model_there(&p.model)?;
        let held: Vec<String> = self.sources.keys().cloned().collect();
        let from = match (&p.from, &p.from_library, &p.from_file) {
            (Some(m), None, None) => m.clone(),
            (None, Some(m), None) => match self.carry_from_library(m) {
                Err(e) if e.contains("has no model") => return Err(format!("{e}{}", suggestions(m, self.carry_library(None)?.iter().map(|i| i.0.as_str())))),
                key => key?,
            },
            (None, None, Some(f)) => self.carry_from_file(&crate::files::typed_path(f))?,
            _ => return Err("name one source: from (a model of the project), from_library (a model of the asset library) or from_file (a .glb file)".into()),
        };
        let said = self.carry_through(p, &from);
        // (Opened for this call alone, not for a window that shows it.)
        if !held.contains(&from) {
            self.carry_let_go(&from);
        }
        said
    }

    /// `carry_clips` from the source `from` (a model's id, or the key of one opened).
    fn carry_through(&mut self, p: CarryClipsParams, from: &str) -> Result<Reply, String> {
        let (id, there) = (p.model.as_str(), self.carry_said(from));
        // (Asked first: a wrong name changes nothing.)
        let (own, theirs) = self.carry_bones(id, from)?;
        for (b, f) in p.bones.iter().flatten() {
            for (name, of, model) in [(Some(b), &own, id), (f.as_ref(), &theirs, there.as_str())] {
                if let Some(n) = name.filter(|n| !of.iter().any(|o| o.0 == **n)) {
                    return Err(format!("{model} has no bone {n}{}", suggestions(n, of.iter().map(|o| o.0.as_str()))));
                }
            }
        }
        if p.guess == Some(true) {
            self.bone_map_guess(id, from)?;
        }
        let mut said = Vec::new();
        for (b, f) in p.bones.iter().flatten() {
            said.push(self.bone_map_set(id, from, b, f.as_deref())?);
        }
        let clips: Vec<crate::carry::Carried> = p.clips.unwrap_or_default().into_iter().map(|c| crate::carry::Carried { clip: c.clip, name: c.name, plays: c.plays }).collect();
        if !clips.is_empty() {
            said.push(self.carry_clips(id, from, &clips, p.replace == Some(true))?);
            return self.mcp_after_write(said.join("\n"));
        }
        said.extend(self.bone_map_lines(id, from)?);
        let how = if p.from_file.is_some() { "by its name" } else { "there" };
        let list = self.carry_clips_of(from).into_iter().map(|(c, s, a)| format!("{c} ({} s{})", secs(s), a.map_or(String::new(), |a| format!(", {a} {how}"))));
        said.push(format!("{there}'s clips: {}", list.collect::<Vec<_>>().join(", ")));
        text(said.join("\n"))
    }

    /// `model_sheet` with `clip`: the model in moments of one clip (a column each) from any side (a row each), wearing and holding `gear`.
    pub(crate) fn clip_sheet(&self, look: &Appearance, gear: &Gear, clip: &str, at: Option<&[f32]>, views: Option<&[[f32; 2]]>, zoom: u32) -> Result<Reply, String> {
        let id = look.model.as_str();
        let models = &self.assets.models;
        let info = models.info(id).ok_or_else(|| models.error_of(id).unwrap_or_else(|| format!("{id} isn't loaded")))?;
        let edited = self.made.edits.get(id).filter(|e| e.clip.name == clip);
        let seconds = match edited {
            Some(e) => e.clip.duration,
            None => info.clips.iter().find(|c| c.0 == clip).map(|c| c.1).ok_or_else(|| format!("{id} has no clip \"{clip}\"{}", suggestions(clip, info.clips.iter().map(|c| c.0.as_str()))))?,
        };
        let times: Vec<f32> = match at {
            Some(t) if !t.is_empty() => t.to_vec(),
            _ => (0..4).map(|k| seconds * k as f32 / 4.0).collect(),
        };
        let views = views.filter(|v| !v.is_empty()).unwrap_or(&[[0.0, 0.0]]);
        if times.len() > 8 || views.len() > 4 {
            return Err("at most 8 moments and 4 views in a picture".into());
        }
        if times.iter().chain(views.iter().flatten()).any(|v| !v.is_finite()) {
            return Err("moments and views are plain numbers".into());
        }
        if !gfx::ready() {
            return Err("no picture: this editor has no graphics device (editor_state says so)".into());
        }
        let cell = CELL * zoom;
        let (w, h) = (cell * times.len() as u32, cell * views.len() as u32);
        let mut out = rustpg_engine::imageio::Rgba::new(w, h);
        let ground = [74u32, 112, 62];
        for px in out.px.chunks_mut(4) {
            px.copy_from_slice(&[ground[0] as u8, ground[1] as u8, ground[2] as u8, 255]);
        }
        for (col, t) in times.iter().enumerate() {
            let t = t.clamp(0.0, seconds);
            let given = edited.and_then(|_| self.clip_shown(id, t));
            let pose = models.clip_pose_with(&self.project.db, look, gear, given.as_ref().map_or_else(|| self.clip_of(id, clip), ClipOf::Given), t).ok_or_else(|| format!("{id} can't be posed in {clip}"))?;
            for (row, [yaw, elevation]) in views.iter().enumerate() {
                let orbit = Orbit { yaw: *yaw, elevation: elevation.clamp(-90.0, 90.0), ..Default::default() };
                let picture = models.clip_picture(&pose, &orbit, cell, cell).ok_or("the picture couldn't be drawn")?.get_texture_data();
                // (It may be drawn larger than asked for: the mean of what falls on a pixel.)
                let (pw, ph) = (picture.width() as u32, picture.height() as u32);
                let k = (pw / cell).max(1);
                for y in 0..cell {
                    for x in 0..cell {
                        let mut sum = [0u32; 4];
                        for (dx, dy) in (0..k).flat_map(|dy| (0..k).map(move |dx| (dx, dy))) {
                            let i = (((y * k + dy).min(ph - 1) * pw + (x * k + dx).min(pw - 1)) * 4) as usize;
                            sum.iter_mut().zip(&picture.bytes[i..i + 4]).for_each(|(s, b)| *s += *b as u32);
                        }
                        let [r, g, b, a] = sum.map(|s| s / (k * k));
                        let o = (((row as u32 * cell + y) * w + col as u32 * cell + x) * 4) as usize;
                        // (Premultiplied.)
                        for (c, (v, under)) in [r, g, b].into_iter().zip(ground).enumerate() {
                            out.px[o + c] = (v + under * (255 - a) / 255).min(255) as u8;
                        }
                    }
                }
            }
        }
        let png = out.encode().map_err(|e| format!("{e:#}"))?;
        let note = format!(
            "{id} in the clip {clip}{} ({} s): columns at {} s, rows seen from yaw,elevation {}; cells of {cell}x{cell} px.{}",
            if edited.is_some_and(|e| !e.saved()) { ", not saved yet" } else { "" },
            secs(seconds),
            times.iter().map(|t| secs(t.clamp(0.0, seconds))).collect::<Vec<_>>().join(", "),
            views.iter().map(|v| format!("{},{}", v[0], v[1])).collect::<Vec<_>>().join(" | "),
            held_said(&self.project.db, gear)
        );
        Ok(Reply::TextImages(note, vec![png]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(r: Result<Reply, String>) -> String {
        match r {
            Ok(Reply::Text(t)) | Ok(Reply::TextImages(t, _)) => t,
            Ok(_) => "another answer".into(),
            Err(e) => format!("refused: {e}"),
        }
    }

    fn edit(ws: &mut Workspace, p: serde_json::Value) -> String {
        said(ws.mcp_exec(Call::ClipEditing(serde_json::from_value(p).unwrap())))
    }

    fn key(ws: &mut Workspace, p: serde_json::Value) -> String {
        said(ws.mcp_exec(Call::ClipKeys(serde_json::from_value(p).unwrap())))
    }

    /// An agent reads the map of two skeletons, sets a pair, carries a clip; a wrong bone changes nothing.
    #[test]
    fn an_agent_carries_a_clip_over() {
        use serde_json::json;
        let (mut ws, dir) = crate::carry::tests::two("agent-carry", ("cow", &["cow.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        let mut carry = |p: serde_json::Value| said(ws.mcp_exec(Call::CarryClips(serde_json::from_value(p).unwrap())));
        let r = carry(json!({"model": "cow", "from": "wolf"}));
        assert!(r.contains("clavicle.R = frontUpr.R (by shape)") && r.contains("no partner, kept at rest: ") && r.contains("wolf_attack (0.6 s, attack there)"), "{r}");
        let r = carry(json!({"model": "cow", "from": "wolf", "bones": {"hips": null, "head": "nose"}}));
        assert!(r.starts_with("refused: wolf has no bone nose"), "{r}");
        assert!(carry(json!({"model": "cow", "from": "wolf"})).contains("hips = hips (same name)"), "nothing of the refused call stays");
        assert!(carry(json!({"model": "cow", "from": "wolf", "bones": {"tail1": null}})).starts_with("tail1 goes by none"));
        assert!(carry(json!({"model": "cow", "from": "wolf", "guess": true})).contains("tail1 = tail1 (same name)"));
        let r = carry(json!({"model": "cow", "from": "wolf", "clips": [{"clip": "wolf_attack", "name": "butt", "plays": "attack"}]}));
        assert!(r.contains("Carried over from wolf: wolf_attack as butt, played by attack. In models/cow_made.glb"), "{r}");
        // From a file and from the library, in place of a model of the project: one of the three, and nothing stays open.
        let file = dir.join("models/wolf_clips.glb");
        let r = carry(json!({"model": "cow", "from_file": file.to_string_lossy()}));
        assert!(r.starts_with("bones of cow on those of wolf_clips.glb: ") && r.contains("wolf_clips.glb's clips: ") && r.contains("wolf_attack (0.6 s, attack by its name)"), "{r}");
        let r = carry(json!({"model": "cow", "from_file": file.to_string_lossy(), "clips": [{"clip": "wolf_hurt"}]}));
        assert!(r.contains("Carried over from wolf_clips.glb: wolf_hurt. In models/cow_made.glb"), "{r}");
        for p in [json!({"model": "cow"}), json!({"model": "cow", "from": "wolf", "from_library": "wolf"})] {
            assert!(carry(p).starts_with("refused: name one source: "));
        }
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library")).unwrap());
        let mut carry = |p: serde_json::Value| said(ws.mcp_exec(Call::CarryClips(serde_json::from_value(p).unwrap())));
        let r = carry(json!({"model": "cow", "from_library": "wolff"}));
        assert!(r.starts_with("refused: the asset library has no model \"wolff\"") && r.contains("wolf"), "{r}");
        let r = carry(json!({"model": "cow", "from_library": "cat", "clips": [{"clip": "cat_sleep", "plays": "sleep"}]}));
        assert!(r.contains("Carried over from cat of the library: cat_sleep, played by sleep"), "{r}");
        assert!(ws.made_clips("cow") == ["butt", "wolf_hurt", "cat_sleep"] && !ws.is_dirty() && ws.sources.is_empty() && ws.project.db.model("cat").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An agent's whole clip without a window: begun, several bones keyed at once, pasted mirrored, keys moved and removed, a step
    /// undone, saved with its animation, deleted again; what is refused changes nothing.
    #[test]
    fn an_agent_makes_a_clip() {
        use serde_json::json;
        let (mut ws, dir) = crate::clipedit::tests::hero("agent");
        assert!(edit(&mut ws, json!({"model": "her", "op": "new", "name": "wave"})).contains("no model \"her\" Known: hero"));
        assert!(edit(&mut ws, json!({"model": "hero"})).contains("no clip is being made"));
        assert!(key(&mut ws, json!({"model": "hero", "at": 0.0, "op": "remove"})).contains("no clip is being made"));
        let r = edit(&mut ws, json!({"model": "hero", "op": "new", "name": "cheer", "length": 1.5, "fps": 10}));
        assert!(r.contains("cheer: a new clip of hero") && r.contains("being made: cheer, 1.5 s at 10 frames a second, NOT SAVED") && r.contains("keys at 0: Hips, "), "{r}");
        let r = key(&mut ws, json!({"model": "hero", "at": 0.5, "bones": [{"bone": "RightArm", "turn": [0, 0, 70]}, {"bone": "RightForeArm", "turn": [0, 0, 20]}, {"bone": "Hips", "move": [0, -0.05, 0]}]}));
        assert!(r.starts_with("Keyed at 0.5 s: RightArm, RightForeArm, Hips") && r.contains("keys at 0, 0.5: Hips, RightArm, RightForeArm"), "{r}");
        let steps = |ws: &Workspace| ws.made.edits["hero"].steps();
        assert_eq!(steps(&ws), (3, 0), "the speed, the length and the pose");
        // One wrong bone: none is keyed.
        assert!(key(&mut ws, json!({"model": "hero", "at": 0.8, "bones": [{"bone": "Head", "turn": [0, 9, 0]}, {"bone": "Tail", "turn": [0, 0, 0]}]})).contains("no bone Tail"));
        assert!(key(&mut ws, json!({"model": "hero", "at": 3.0, "op": "paste"})).contains("the clip lasts 1.5 s"));
        assert!(steps(&ws) == (3, 0) && ws.made.edits["hero"].not_keyed(ws.assets.models.model("hero").unwrap()).is_none());
        let r = key(&mut ws, json!({"model": "hero", "at": 1.0, "op": "paste_mirrored", "from_at": 0.5}));
        assert!(r.starts_with("The pose of cheer at 0.50 s pasted mirrored at 1.00 s"), "{r}");
        let left = ws.clip_bone("hero", "LeftArm", 1.0).unwrap();
        assert!(left.key && left.turned.iter().map(|v| v.abs()).fold(0.0, f32::max) > 60.0, "{left:?}");
        key(&mut ws, json!({"model": "hero", "at": 1.2, "op": "paste", "from_clip": "Walking", "from_at": 0.3}));
        assert!(key(&mut ws, json!({"model": "hero", "at": 1.2, "op": "move", "to": 1.4})).starts_with("Moved the keys at 1.2 s to 1.4 s of Hips"));
        assert!(key(&mut ws, json!({"model": "hero", "at": 1.4, "op": "remove"})).starts_with("Removed the keys at 1.4 s"));
        assert!(key(&mut ws, json!({"model": "hero", "at": 1.4, "op": "remove"})).contains("no bone has a key at 1.4 s"));
        assert!(edit(&mut ws, json!({"model": "hero", "op": "undo"})).contains("Undone in cheer: the keys at 1.40 s removed"));
        assert!(edit(&mut ws, json!({"model": "hero", "op": "redo"})).contains("steps to undo 7, to redo 0"));
        assert!(edit(&mut ws, json!({"model": "hero", "plays": ["wave"]})).contains("save cheer first"));
        assert!(ws.timeline.done.is_empty() && !ws.is_dirty());
        // Its picture needs a graphics device; what is asked wrongly is said before that.
        let sheet = |ws: &mut Workspace, p: serde_json::Value| said(ws.mcp_exec(Call::ModelSheet(serde_json::from_value(p).unwrap())));
        assert!(sheet(&mut ws, json!({"model": "hero", "clip": "cheers"})).contains("no clip \"cheers\""));
        assert!(sheet(&mut ws, json!({"model": "hero", "at": [0.5]})).contains("name it with clip"));
        let r = edit(&mut ws, json!({"model": "hero", "op": "save", "plays": ["wave"]}));
        assert!(r.contains("Saved the clip cheer in models/human_m_made.glb") && r.contains("wave plays cheer") && r.contains("made here (clip_edit open): cheer (played by wave)"), "{r}");
        assert!(!ws.is_dirty() && dir.join("models/human_m_made.glb").is_file());
        let r = said(ws.mcp_exec(Call::ModelInfo(ModelInfoParams { model: "hero".into(), bones: Some(true), clip: None, at: None })));
        assert!(r.contains("  LeftArm < LeftShoulder at ") && r.matches("; can reach").count() == 4 && r.contains("cheer (1.5 s)"), "{r}");
        assert!(edit(&mut ws, json!({"model": "hero", "op": "delete", "name": "cheer"})).contains("played by wave"));
        // Its build is said when it has one.
        let build = |ws: &mut Workspace| said(ws.mcp_exec(Call::ModelInfo(ModelInfoParams { model: "hero".into(), bones: None, clip: None, at: None })));
        assert!(!build(&mut ws).contains("its build"));
        ws.build_set("hero", "LeftArm", crate::proportions::Across::Width, 1.2, true).unwrap();
        assert!(build(&mut ws).contains("(upsert_def model `bone_scales`): LeftArm: width x 1.2, depth x 1; RightArm: width x 1.2, depth x 1"));
        ws.build_reset("hero", None, true).unwrap();
        // How the bones are at a moment, of the clip being made and of any other; nudged from there; and every key at once.
        let info = |ws: &mut Workspace, p: serde_json::Value| said(ws.mcp_exec(Call::ModelInfo(serde_json::from_value(p).unwrap())));
        let line = |r: &str, bone: &str| r.lines().find(|l| l.starts_with(&format!("  {bone} < "))).unwrap_or_else(|| panic!("{r}")).to_string();
        let r = info(&mut ws, json!({"model": "hero", "at": 0.5}));
        assert!(r.contains("how it is in cheer at 0.5 s") && line(&r, "RightArm").ends_with("; turn [0, 0, 70] *") && line(&r, "Hips").contains(" move [0, -0.05, 0] *") && line(&r, "LeftHand").contains("; can reach; turn ["), "{r}");
        assert!(line(&info(&mut ws, json!({"model": "hero", "clip": "Walking", "at": 0.3})), "LeftHand").contains(" reach ["));
        assert!(info(&mut ws, json!({"model": "hero", "clip": "Strolling"})).contains("no clip Strolling"));
        let r = key(&mut ws, json!({"model": "hero", "at": 0.5, "bones": [{"bone": "RightArm", "turn_by": [0, 0, 10]}, {"bone": "Hips", "move_by": [0, 0.02, 0]}]}));
        assert!(r.contains("RightArm is turned to 0 0 80\n") && ws.clip_bone("hero", "Hips", 0.5).unwrap().moved[1] == -0.03, "{r}");
        let was = ws.clip_bone("hero", "RightHand", 0.5).unwrap().place.unwrap();
        key(&mut ws, json!({"model": "hero", "at": 0.5, "bones": [{"bone": "RightHand", "reach_by": [-0.05, -0.08, 0.0]}]}));
        let now = ws.clip_bone("hero", "RightHand", 0.5).unwrap().place.unwrap();
        assert!([-0.05, -0.08, 0.0].iter().enumerate().all(|(k, d)| (now[k] - was[k] - d).abs() < 0.004), "{was:?} {now:?}");
        // (Any other bone moves when it is told to, and is listed so.)
        assert!(key(&mut ws, json!({"model": "hero", "at": 0.5, "bones": [{"bone": "Head", "move_by": [0, 0.1, 0]}]})).starts_with("Keyed at 0.5 s: Head"));
        assert_eq!(ws.clip_bone("hero", "Head", 0.5).unwrap().moved, [0.0, 0.1, 0.0]);
        edit(&mut ws, json!({"model": "hero", "op": "undo"}));
        let keys = |ws: &Workspace| ws.made.edits["hero"].rows(ws.assets.models.model("hero").unwrap());
        let (rows, at) = (keys(&ws), steps(&ws).0);
        let r = key(&mut ws, json!({"model": "hero", "at": 0, "whole": true, "bones": [{"bone": "Head", "turn_by": [0, 20, 0]}, {"bone": "Spine", "turn_by": [5, 0, 0]}]}));
        assert!(r.starts_with("Changed through the whole clip: Head, Spine\nHead changed through the whole clip, at ") && keys(&ws) == rows && steps(&ws).0 == at + 1, "{r}");
        for _ in 0..3 {
            edit(&mut ws, json!({"model": "hero", "op": "undo"}));
        }
        let r = edit(&mut ws, json!({"model": "hero"}));
        assert!(r.contains(", saved;"), "{r}");
        // A hand put in a place: its arm is keyed with it. Out of reach is said; what ends no limb is refused.
        let r = key(&mut ws, json!({"model": "hero", "at": 1.1, "bones": [{"bone": "RightHand", "reach": [-0.25, 1.1, 0.15]}]}));
        assert!(r.starts_with("Keyed at 1.1 s: RightHand\nRightHand is at -0.25 1.1 0.15\n") && [("RightArm", 1.1), ("RightForeArm", 1.1)].iter().all(|(b, t)| ws.clip_bone("hero", b, *t).unwrap().key), "{r}");
        assert!(key(&mut ws, json!({"model": "hero", "at": 1.1, "bones": [{"bone": "RightHand", "reach": [-0.2, 3, 0.2]}]})).contains("RightHand can't reach -0.2 3 0.2: it is at "));
        assert!(key(&mut ws, json!({"model": "hero", "at": 1.1, "bones": [{"bone": "Head", "reach": [0, 1, 0]}]})).contains("no end of a limb"));
        for _ in 0..2 {
            edit(&mut ws, json!({"model": "hero", "op": "undo"}));
        }
        assert!(edit(&mut ws, json!({"model": "hero", "op": "discard"})).contains("no longer edited"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
