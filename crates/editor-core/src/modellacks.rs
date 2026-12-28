//! What the game can ask of a figure's 3D model and what the model has of it: its animations, each with the clip that plays it, a clip
//! that would fit, or nothing, and what the game does then; the bones it looks for by name. Shown in the model's tab with a way to
//! close each gap, and in the agents' `model_check`. It is no check: nothing here is a problem of the project.
//!
//! A model is a figure when a character has it, the hero can have it (*Playable*, a race's body), or, with a prop drawn as it by
//! nobody, its skeleton has limbs. Pieces are none.

use std::collections::BTreeMap;

use rustpg_engine::defs::{EquipSlot, ItemAnims, ItemDef, ModelDef, Pose};
use rustpg_engine::model::all_anims;
use rustpg_engine::state::Equipment;

use crate::modelcheck::{guess_for, BASE, EXTRAS};
use crate::refs::Does;
use crate::workspace::Workspace;

/// What a model has for an animation.
#[derive(Clone, Debug, PartialEq)]
pub enum Has {
    /// The clip that plays it.
    Clip(String),
    /// A clip whose name says it is this one; the animation doesn't play it.
    Unused(String),
    /// It is to play this clip, which the model's files don't hold.
    Gone(String),
    Nothing,
}

/// An animation the game can ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub anim: String,
    pub has: Has,
    /// Who or what asks for it in this project ("" = nothing does yet).
    pub by: String,
    /// What the game does without it.
    pub without: &'static str,
}

impl Asked {
    pub fn lacks(&self) -> bool {
        !matches!(self.has, Has::Clip(_))
    }
}

/// A bone the game looks for by its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub what: &'static str,
    /// The one it found.
    pub found: Option<String>,
    /// The names it looks for.
    pub names: &'static str,
    /// What the game does without it.
    pub without: &'static str,
}

/// What the game can ask of a model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lacks {
    /// The animations every figure plays and those something in this project asks this model for.
    pub anims: Vec<Asked>,
    /// The others the game knows: nothing asks this model for them yet.
    pub others: Vec<Asked>,
    pub bones: Vec<Bone>,
    /// Somebody with this model holds things: the bones they hang on count.
    pub holds: bool,
    /// It has no skeleton, nor one fitted to it: nothing of it moves.
    pub still: bool,
}

impl Lacks {
    pub fn missing(&self) -> impl Iterator<Item = &Asked> {
        self.anims.iter().filter(|a| a.lacks())
    }

    pub fn missing_bones(&self) -> impl Iterator<Item = &Bone> {
        self.bones.iter().filter(|b| self.holds && b.found.is_none())
    }

    /// How many gaps there are among what is asked of it.
    pub fn count(&self) -> usize {
        self.missing().count() + self.missing_bones().count()
    }

    /// The gap in one line: `3 of 12 animations`, `nothing`.
    pub fn said(&self) -> String {
        if self.still {
            return "a skeleton".into();
        }
        let (n, bones) = (self.missing().count(), self.missing_bones().count());
        let mut out = Vec::new();
        if n > 0 {
            out.push(format!("{n} of {} animations", self.anims.len()));
        }
        if bones > 0 {
            out.push(crate::words::count_of(bones, "bone"));
        }
        if out.is_empty() { "nothing".into() } else { out.join(" and ") }
    }

    /// The list as text, a line each.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("still lacks: {}", self.said())];
        if self.still {
            out.push("  it has no skeleton, so nothing of it moves: give it a rig template (fit_rig)".into());
            return out;
        }
        let by = |a: &Asked| if a.by.is_empty() { String::new() } else { format!(" (for {})", a.by) };
        for a in self.missing() {
            let what = match &a.has {
                Has::Unused(c) => format!("not mapped, the clip {c} is there"),
                Has::Gone(c) => format!("plays {c}, which its files don't hold"),
                _ => "missing".to_string(),
            };
            out.push(format!("  {}{}: {what}. {}", a.anim, by(a), a.without));
        }
        let has: Vec<String> = self.anims.iter().filter_map(|a| if let Has::Clip(c) = &a.has { Some(format!("{}={c}", a.anim)) } else { None }).collect();
        if !has.is_empty() {
            out.push(format!("  has: {}", has.join(", ")));
        }
        let others: Vec<String> = self.others.iter().filter(|a| a.lacks()).map(|a| if let Has::Unused(c) = &a.has { format!("{} (the clip {c} is there)", a.anim) } else { a.anim.clone() }).collect();
        if !others.is_empty() {
            out.push(format!("  not asked for here, and missing: {}", others.join(", ")));
        }
        for b in &self.bones {
            out.push(match &b.found {
                Some(f) => format!("  bone, {}: {f}", b.what),
                None => format!("  bone, {}: none ({}). {}", b.what, b.names, b.without),
            });
        }
        out
    }
}

/// What the game does when a model has no clip for `anim`.
pub fn without(anim: &str) -> &'static str {
    match anim {
        "walk" => "It glides along in its standing pose.",
        "idle" => "It stands in the first clip its files hold, or as it was built.",
        "attack" => "It strikes without moving; a hero's weapon is drawn swinging beside it.",
        "hurt" => "It keeps standing as it is hit.",
        "die" => "Defeated it vanishes in a flash; knocked out it lies as its standing pose on its side.",
        "sit" => "It sits as its standing pose, lowered and cut off at the seat.",
        "sleep" => "It lies as its standing pose, laid down.",
        "sneak" => "It sneaks with its walk, slowed.",
        "run" => "It runs with its walk.",
        "carry" | "rest_spear" => "It stands as it always does, the thing in its hands.",
        "walk_carry" | "walk_spear" => "It walks as it always does, the thing in its hands.",
        "chop" | "mine" => "At work it only stands there; the hero gathering plays no stroke.",
        "fish" | "farm" | "craft" | "sweep" | "read" | "work" => "At work it only stands there.",
        a if a.starts_with("attack_") => "It strikes with its plain attack.",
        a if a.starts_with("idle_") => "In a fight it stands as it always does.",
        a if a.starts_with("walk_") => "In a fight it walks as it always does.",
        a if a.starts_with("block") => "It stands still as it blocks.",
        _ => "It plays its kind of work instead, or stands.",
    }
}

/// The items of `e` that hang on a bone of the figure: in its hands, on its back.
pub(crate) fn in_hands(e: &Equipment) -> impl Iterator<Item = &str> {
    [EquipSlot::Weapon, EquipSlot::Offhand, EquipSlot::Tool, EquipSlot::Back].into_iter().filter_map(|s| e.item(s))
}

/// The names in `who`, the first two and how many more.
fn few(who: &[String]) -> String {
    match who.len() {
        0..=2 => who.join(" and "),
        n => format!("{}, {} and {} more", who[0], who[1], n - 2),
    }
}

/// Who asks for each animation, in the order they were found.
#[derive(Default)]
struct Asks(BTreeMap<String, Vec<String>>);

impl Asks {
    fn add(&mut self, anim: &str, by: &str) {
        if anim.is_empty() {
            return;
        }
        let who = self.0.entry(anim.to_string()).or_default();
        if !who.iter().any(|w| w == by) {
            who.push(by.to_string());
        }
    }

    fn item(&mut self, d: &ItemDef) {
        let a = ItemAnims::of(d);
        let name = if d.name.is_empty() { &d.id } else { &d.name };
        for anim in [&a.attack, &a.idle, &a.walk, &a.block].into_iter().filter(|a| !a.is_empty()) {
            self.add(anim, name);
        }
        if d.weapon.as_ref().is_some_and(|w| w.long) {
            self.add("rest_spear", name);
            self.add("walk_spear", name);
        }
    }
}

impl Workspace {
    /// Whether the hero can have the body `id`: chosen in the character creator, or a race's.
    fn is_heros(&self, d: &ModelDef) -> bool {
        d.playable || self.project.db.races.iter().any(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| *b == d.id))
    }

    /// Whether model `id` is a figure, which the game asks for animations (the module's words): not a piece, a prop's model, a tree. None:
    /// it would have to be loaded to say so, and isn't.
    pub fn is_figure(&self, id: &str) -> Option<bool> {
        let db = &self.project.db;
        let Some(def) = db.model(id).filter(|d| d.part.is_none()) else { return Some(false) };
        if self.is_heros(def) || db.characters.iter().any(|c| c.appearance.model == id) {
            return Some(true);
        }
        if db.props.iter().any(|p| p.model == id || p.states.iter().any(|s| s.model == id)) {
            return Some(false);
        }
        self.assets.models.model(id).map(|m| !crate::limbs::limbs(m).is_empty())
    }

    /// What the game can ask of model `id` and what it has of it. None: it isn't loaded, or is no figure ([`Workspace::is_figure`]).
    pub fn model_lacks(&self, id: &str) -> Option<Lacks> {
        if !self.is_figure(id)? {
            return None;
        }
        let db = &self.project.db;
        let def = db.model(id)?;
        let m = self.assets.models.model(id)?;
        let who: Vec<&rustpg_engine::defs::CharacterDef> = db.characters.iter().filter(|c| c.appearance.model == id).collect();
        let hero = self.is_heros(def);
        if m.joints.len() < 2 {
            return Some(Lacks { still: true, ..Default::default() });
        }
        let mut asks = Asks::default();
        for c in &who {
            in_hands(&c.equipment).filter_map(|i| db.item(i)).for_each(|i| asks.item(i));
        }
        if hero {
            // (The hero can take any weapon and shield in hand.)
            db.items.iter().filter(|i| i.weapon.is_some() || i.is_shield()).for_each(|i| asks.item(i));
            for (anim, by) in [("attack_unarmed", "the hero's bare hands"), ("sneak", "the hero sneaking"), ("run", "the hero running")] {
                asks.add(anim, by);
            }
            for p in &db.props {
                if let Some(clip) = p.gather.as_ref().and_then(|g| rustpg_engine::runtime::stroke_clip(&g.tool)) {
                    asks.add(clip, &p.name);
                }
                if let Some(u) = &p.use_spot {
                    asks.seat(u.pose, &p.name);
                }
            }
        }
        let mut holds = hero || who.iter().any(|c| in_hands(&c.equipment).next().is_some());
        for (what, by) in self.refs.works.iter().filter(|(c, _)| who.iter().any(|w| w.id == *c)).map(|(c, w)| (w, c)) {
            let name = db.character(by).map_or(by.as_str(), |c| c.name.as_str());
            match what {
                Does::Anim(a) => asks.add(a, name),
                Does::Holds(i) => {
                    holds = true;
                    db.item(i).into_iter().for_each(|i| asks.item(i));
                }
                Does::Uses(prop) => {
                    if let Some(u) = db.prop(prop).and_then(|p| p.use_spot.as_ref()) {
                        asks.seat(u.pose, name);
                    }
                }
            }
        }
        let clips: Vec<(String, f32)> = m.clips.iter().map(|c| (c.name.clone(), c.duration)).collect();
        let has = |anim: &str| match def.clip_of(anim) {
            Some(c) if clips.iter().any(|k| k.0 == c.clip) => Has::Clip(c.clip.clone()),
            mapped => match clips.iter().find(|k| k.0.eq_ignore_ascii_case(anim)).map(|k| k.0.clone()).or_else(|| guess_for(anim, &clips).map(|g| g.clip)) {
                Some(c) => Has::Unused(c),
                None => mapped.map_or(Has::Nothing, |c| Has::Gone(c.clip.clone())),
            },
        };
        let every: Vec<&str> = BASE.into_iter().chain(["die"]).collect();
        let asked = |anim: &str, by: &[String]| Asked { anim: anim.to_string(), has: has(anim), by: few(by), without: without(anim) };
        let mut anims: Vec<Asked> = every.iter().map(|a| asked(a, &[])).collect();
        // (In the order the editor lists them everywhere, names of the project's own last.)
        let mut known: Vec<&str> = Vec::new();
        for a in EXTRAS.into_iter().chain(all_anims()).chain(["run"]) {
            if !every.contains(&a) && !known.contains(&a) {
                known.push(a);
            }
        }
        anims.extend(known.iter().filter_map(|a| asks.0.get(*a).map(|by| asked(a, by))));
        anims.extend(asks.0.iter().filter(|(a, _)| !every.contains(&a.as_str()) && !known.contains(&a.as_str())).map(|(a, by)| asked(a, by)));
        let others = known.iter().filter(|a| !asks.0.contains_key(**a)).map(|a| asked(a, &[])).collect();
        let b = self.assets.models.bones_used(id)?;
        let bones = vec![
            Bone { what: "right hand", found: b.right_hand, names: "a bone named …RightHand…", without: "What it holds there isn't shown." },
            Bone { what: "left hand", found: b.left_hand, names: "a bone named …LeftHand…", without: "What it holds there isn't shown." },
            Bone { what: "back", found: b.back, names: "a bone named …Spine… or …Chest…", without: "No backpack is shown, and a two-handed weapon stays in its hands." },
            Bone { what: "hips", found: b.hips, names: "a bone named …Hips… or …Pelvis…", without: "A weapon put away stays in its hand." },
            Bone { what: "head", found: b.head, names: "a bone named …Head…", without: "Its portrait looks at a place below its top instead. (Headwear is a piece: it goes by the names of all its bones.)" },
        ];
        Some(Lacks { anims, others, bones, holds, still: false })
    }
}

impl Asks {
    fn seat(&mut self, pose: Pose, by: &str) {
        match pose {
            Pose::Sit => self.add("sit", by),
            Pose::Lie => self.add("sleep", by),
            Pose::Stand => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipedit::tests::{hero, wolf};
    use rustpg_engine::defs::{CharacterDef, PropDef};

    fn state<'a>(l: &'a Lacks, anim: &str) -> &'a Has {
        &l.anims.iter().find(|a| a.anim == anim).unwrap_or_else(|| panic!("{anim} isn't asked for: {l:?}")).has
    }

    /// A model of an empty project: what every figure plays is asked of it; a clip made for a gap plays it from its first save on, one step
    /// of the history; what it holds and is seen doing asks for more.
    #[test]
    fn a_missing_animation_is_listed_until_a_clip_for_it_is_saved() {
        let (mut ws, dir) = hero("lacks");
        let l = ws.model_lacks("hero").expect("limbs, and no prop is drawn as it");
        assert_eq!(l.anims.iter().map(|a| a.anim.as_str()).collect::<Vec<_>>(), ["walk", "idle", "attack", "hurt", "die"]);
        assert_eq!((state(&l, "idle"), state(&l, "die")), (&Has::Clip("Idle_3".into()), &Has::Unused("Dead".into())));
        assert!(l.count() == 4 && !l.holds && l.missing_bones().count() == 0 && l.bones.iter().all(|b| b.found.is_some()), "{l:?}");
        let (name, said) = ws.clip_make("hero", "Die").unwrap();
        assert!(name == "die" && said.contains("once it is saved"));
        assert!(ws.model_lacks("hero").unwrap().count() == 4 && ws.clip_make("hero", "hurt").unwrap_err().contains("isn't saved"));
        assert!(ws.clip_save("hero").unwrap().ends_with(": die plays it"));
        ws.history_frame(None);
        let l = ws.model_lacks("hero").unwrap();
        assert!(l.count() == 3 && *state(&l, "die") == Has::Clip("die".into()) && ws.project.db.model("hero").unwrap().clip_of("die").unwrap().as_made);
        ws.undo().unwrap();
        assert!(ws.model_lacks("hero").unwrap().count() == 4 && ws.made_clips("hero").is_empty());
        // (The clip that was saved goes with its file: made anew.)
        ws.clip_make("hero", "die").unwrap();
        ws.clip_save("hero").unwrap();
        ws.history_frame(None);
        // Saved again it changes nothing the creator mapped since; the next one of that name gets a number.
        ws.model_play("hero", "die", Some("Dead")).unwrap();
        ws.clip_length("hero", 2.0).unwrap();
        assert!(ws.clip_save("hero").unwrap().ends_with(".glb"));
        assert_eq!(ws.project.db.model("hero").unwrap().clip_of("die").unwrap().clip, "Dead");
        assert_eq!(ws.clip_make("hero", "die").unwrap().0, "die_2");
        // A clip its files don't hold is none.
        ws.model_play("hero", "sweep", Some("Broom")).unwrap();
        ws.refs.works = vec![("maid".into(), Does::Anim("sweep".into())), ("maid".into(), Does::Uses("chair".into()))];
        ws.project.db.props.push(PropDef { use_spot: Some(Default::default()), ..PropDef::fresh("chair") });
        let mut maid = CharacterDef::fresh("maid");
        (maid.name, maid.appearance.model) = ("Ida".into(), "hero".into());
        ws.project.db.characters.push(maid);
        ws.project.db.reindex();
        let l = ws.model_lacks("hero").unwrap();
        assert!(matches!(state(&l, "sweep"), Has::Gone(_) | Has::Unused(_)), "{l:?}");
        assert_eq!((l.anims.iter().find(|a| a.anim == "sit").unwrap().by.as_str(), l.holds), ("Ida", false));
        assert!(l.others.iter().all(|a| a.anim != "sit") && l.others.iter().any(|a| a.anim == "sleep"));
        let lines = l.lines();
        assert!(lines[0].starts_with("still lacks: ") && lines.iter().any(|l| l.starts_with("  sit (for Ida): ")), "{lines:?}");
        // A prop drawn as a model nobody has makes it no figure; a piece never is one.
        ws.project.db.characters.clear();
        ws.project.db.props[0].model = "hero".into();
        ws.project.db.reindex();
        assert_eq!(ws.model_lacks("hero"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An animal without hands: its missing bones are said and count only when somebody with it holds something.
    #[test]
    fn bones_count_only_for_who_holds_things() {
        let (mut ws, dir) = wolf("lacks-wolf");
        let l = ws.model_lacks("wolf").unwrap();
        println!("{}", l.lines().join("\n"));
        assert!(l.bones.iter().any(|b| b.what == "right hand" && b.found.is_none()) && l.missing_bones().count() == 0);
        assert!(l.lines().iter().any(|l| l.starts_with("  bone, right hand: none (")));
        ws.project.db.characters.push(CharacterDef { appearance: rustpg_engine::defs::Appearance { model: "wolf".into(), ..Default::default() }, ..CharacterDef::fresh("wolf") });
        ws.refs.works = vec![("wolf".into(), Does::Holds("bone".into()))];
        ws.project.db.reindex();
        let with = ws.model_lacks("wolf").unwrap();
        assert!(with.holds && with.count() == l.count() + 2, "{with:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
