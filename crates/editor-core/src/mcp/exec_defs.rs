//! Definition, script, language and asset-library tools on the main thread. Definitions travel
//! as JSON in serde's form of the engine types; writes validate the ids and files they refer to
//! before touching `project.db`, then save.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rustpg_content::library::{self, AssetRef};
use rustpg_engine::achievements::AchievementDef;
use rustpg_engine::crafting::RecipeDef;
use rustpg_engine::defs::*;
use rustpg_engine::defs::Def;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Cond, Trigger, TriggerOn, TriggerOwner};
use rustpg_engine::quest::QuestDef;
use rustpg_engine::refactor::RefKind;
use rustpg_engine::skills::SpellDef;
use serde::Serialize;
use serde_json::Value;

use crate::workspace::Workspace;
use crate::{schema, unknownfields};

use super::exec::{page, suggestions, text, Reply};
use super::exec_maps::parse_ref_kind;
use super::tools::*;

/// A definition kind from the agent's word ("items", "Item", "npc", …); maps are no definitions.
fn parse_def_kind(s: &str) -> Result<RefKind, String> {
    RefKind::parse(s).filter(|k| k.is_def()).ok_or_else(|| format!("kind \"{s}\" must be one of {}", RefKind::DEFS.iter().map(|k| k.file().unwrap_or("?")).collect::<Vec<_>>().join(", ")))
}

/// "items", "textures", … (the defs file's name).
fn plural(kind: RefKind) -> &'static str {
    kind.file().unwrap_or("maps")
}

/// One line of key facts about a definition, for `list_defs`.
pub(crate) trait DefFacts: Def {
    fn facts(&self) -> String;
}

macro_rules! def_facts {
    ($t:ty, |$d:ident| $facts:expr) => {
        impl DefFacts for $t {
            fn facts(&self) -> String {
                let $d = self;
                $facts
            }
        }
    };
}

def_facts!(rustpg_engine::ground::MaterialDef, |d| format!("texture {}; {:?} edge, priority {}; {:?}{}", d.texture, d.edge, d.priority, d.walk, if d.step.is_empty() { String::new() } else { format!("; steps {}", d.step) }));
def_facts!(rustpg_engine::decor::ScatterDef, |d| format!("{} props [{}]; density {} per tile, spacing {} px; {:?}", d.props.len(), d.props.iter().map(|(p, w)| format!("{p} x{w}")).collect::<Vec<_>>().join(", "), d.density, d.spacing, d.layer));
def_facts!(rustpg_engine::defs::BuildingStyleDef, |d| format!("uneven {}; {} walls, {} upper walls, {} roofs{}{}", d.uneven, d.walls.len(), d.upper_walls.len(), d.roofs.len(), if d.storey_from > 0.0 { format!("; upper storey from {} px, {} out", d.storey_from, d.storey_out) } else { String::new() }, if d.description.is_empty() { String::new() } else { format!("; {}", d.description) }));
def_facts!(rustpg_engine::fonts::FontDef, |d| {
    let pixel = if d.pixel > 0 { format!("pixel font, {} px grid", d.pixel) } else { "smooth font".to_string() };
    format!("file {}; {pixel}; scale {}{}", d.file, d.scale, if d.license.is_empty() { String::new() } else { format!("; licence {}", d.license) })
});
def_facts!(rustpg_engine::skin::SkinDef, |d| {
    let pics: Vec<String> = d.pictures().iter().map(|(part, p)| format!("{part} {}:{}", p.texture, p.frame)).collect();
    let colors = d.text.normal.iter().chain(&d.text.highlight).count() + d.colors.len();
    format!("{}; {} colours set", if pics.is_empty() { "no pictures".to_string() } else { pics.join(", ") }, colors)
});
def_facts!(rustpg_engine::classes::ClassDef, |d| format!("\"{}\"; d{} hit die; saves [{}]; {} skills of [{}]; subclass at {} ({}); {} features", d.name, d.hit_die, d.saves.join(", "), d.skill_choices, d.skill_options.join(", "), d.subclass_level, d.subclasses.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", "), d.features.len()));
def_facts!(rustpg_engine::worldmaps::WorldMapDef, |d| format!("\"{}\"; {} place(s) [{}]; {} route(s) [{}]{}", d.name, d.places.len(), d.places.iter().map(|p| format!("{} -> {}", p.id, p.map)).collect::<Vec<_>>().join(", "), d.routes.len(), d.routes.iter().map(|r| format!("{}: {}-{}", r.id, r.from, r.to)).collect::<Vec<_>>().join(", "), if d.picture.is_empty() { String::new() } else { format!("; picture {}", d.picture) }));
def_facts!(rustpg_engine::vehicles::VehicleDef, |d| format!(
    "\"{}\"; kind {}; speed x{}; {} seat(s); load {} lb; price {} cp{}{}{}",
    d.name,
    d.kind,
    d.speed,
    if d.seats == 0 { "any".to_string() } else { d.seats.to_string() },
    if d.load == 0.0 { "any".to_string() } else { d.load.to_string() },
    d.price,
    if d.picture.is_empty() { "; no picture".to_string() } else { format!("; picture {}", d.picture) },
    if d.encounters.is_empty() { String::new() } else { format!("; own encounters ({:?}) [{}]", d.table, d.encounters.monsters.iter().map(|m| format!("{} x{}", m.character, m.count)).collect::<Vec<_>>().join(", ")) },
    if d.upkeep.is_empty() { String::new() } else { format!("; upkeep {} cp{} a day{}", d.upkeep.money, d.upkeep.items.iter().map(|s| format!(" + {} {}", s.count, s.item)).collect::<String>(), if d.upkeep.waiting { ", also waiting" } else { "" }) }
));
def_facts!(rustpg_engine::feats::FeatDef, |d| format!(
    "\"{}\"; {}{}{}{}{}; {} effect(s){}",
    d.name,
    d.category.label(),
    if d.prerequisite_text().is_empty() { String::new() } else { format!(" (prerequisite: {})", d.prerequisite_text()) },
    if d.repeatable { "; repeatable" } else { "" },
    if d.ability_increase.points == 0 { String::new() } else { format!("; +{} to {} (max {})", d.ability_increase.points, if d.ability_increase.abilities.is_empty() { "any ability".to_string() } else { d.ability_increase.abilities.iter().map(|a| a.id()).collect::<Vec<_>>().join("/") }, d.ability_increase.max()) },
    if d.proficiencies == 0 { String::new() } else { format!("; {} skill(s) or tool(s)", d.proficiencies) },
    d.effects.len(),
    if d.icon.is_empty() { "; no icon".to_string() } else { format!("; icon {}", d.icon) }
));
def_facts!(rustpg_engine::gods::GodDef, |d| format!(
    "\"{}\"{}; {}{}{}{}",
    d.name,
    if d.title.is_empty() { String::new() } else { format!(", {}", d.title) },
    if d.alignment.is_unaligned() { "unaligned".to_string() } else { d.alignment.id().to_string() },
    if d.domains.is_empty() { String::new() } else { format!("; domains {}", d.domains) },
    if d.pantheon.is_empty() { String::new() } else { format!("; pantheon {}", d.pantheon) },
    if d.icon.is_empty() { "; no holy symbol".to_string() } else { format!("; holy symbol {}", d.icon) }
));
def_facts!(rustpg_engine::diseases::DiseaseDef, |d| format!("\"{}\"; {} DC {}; onset {}{}; {}", d.name, d.save.short(), d.dc, if d.onset.is_empty() { "at once" } else { &d.onset }, if d.onset_days { " days" } else if d.onset.is_empty() { "" } else { " hours" }, d.course.label()));
def_facts!(rustpg_engine::backgrounds::BackgroundDef, |d| format!("\"{}\"; abilities [{}]; feat {}; proficiencies [{}]; {} language(s) to choose; {} starting item(s) or {} gp", d.name, d.ability_scores.iter().map(|a| a.id()).collect::<Vec<_>>().join(", "), if d.feat.is_empty() { "-" } else { d.feat.as_str() }, d.proficiencies.join(", "), d.language_choices, d.equipment.len(), d.gold));
def_facts!(rustpg_engine::common_events::CommonEventDef, |d| {
    let runs = match &d.trigger {
        rustpg_engine::common_events::CommonTrigger::Call => "when called".to_string(),
        rustpg_engine::common_events::CommonTrigger::Parallel { flag } => format!("parallel while flag {flag}"),
        rustpg_engine::common_events::CommonTrigger::Autorun { flag } => format!("autorun while flag {flag}"),
    };
    format!("{} actions; runs {runs}", d.actions.len())
});
def_facts!(rustpg_engine::cutscenes::CutsceneDef, |d| {
    let cues: usize = d.tracks.iter().map(|t| t.cues.len()).sum();
    format!("\"{}\"; {} track(s), {cues} cue(s), {:.1} s{}", d.name, d.tracks.len(), d.length(), if d.map.is_empty() { String::new() } else { format!("; map {}", d.map) })
});
def_facts!(rustpg_engine::animations::AnimationDef, |d| {
    let sheets: Vec<&str> = d.cels.iter().map(|c| c.texture.as_str()).collect();
    format!("\"{}\"; {} cel(s) [{}], {} emitter(s), {} flash(es), {} sound(s)", d.name, d.cels.len(), sheets.join(", "), d.emitters.len(), d.flashes.len(), d.sounds.len())
});
def_facts!(rustpg_engine::visual::VisualScript, |d| {
    let params: Vec<&str> = d.params.iter().map(|p| p.name.as_str()).collect();
    format!("\"{}\"; fn {}({}){}; {} node(s), {} link(s)", d.label(), d.id, params.join(", "), d.returns.map_or(String::new(), |r| format!(" -> {}", r.label())), d.nodes.len(), d.links.len())
});
def_facts!(TextureDef, |d| {
    let scale = if d.scale > 1 { format!(" at {}x", d.scale) } else { String::new() };
    let tags = if d.tags.is_empty() { String::new() } else { format!("; animations [{}]", d.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")) };
    format!("image {}; {}x{} px frames{scale}; {:?}{tags}", d.image, d.frame_w, d.frame_h, d.kind)
});
def_facts!(ItemDef, |d| {
    let mut f = vec![format!("\"{}\"", d.name)];
    if let Some(w) = &d.weapon {
        f.push(format!("weapon {}{}", w.damage_dice(), if w.ranged.is_some() { " ranged" } else { "" }));
    }
    if let Some(a) = &d.armor {
        f.push(format!("armor {:?} AC {}", a.slot, a.base_ac));
    }
    if d.consumable {
        f.push("consumable".into());
    }
    if d.food {
        f.push("food".into());
    }
    if !d.tool.is_empty() {
        f.push(format!("tool {}", d.tool));
    }
    if !d.teaches.is_empty() {
        f.push(format!("teaches {}", d.teaches));
    }
    f.push(format!("value {}, stack {}", d.value, d.max_stack));
    f.join("; ")
});
def_facts!(PropDef, |d| {
    let mut f = vec![format!("\"{}\"", d.name)];
    f.push(if d.solid { "solid".into() } else { "walkable".into() });
    if !d.states.is_empty() {
        f.push(format!("states [{}]", d.state_names().join(", ")));
    }
    if d.container.is_some() {
        f.push("container".into());
    }
    if d.lock.is_some() {
        f.push("lock".into());
    }
    if d.use_spot.is_some() {
        f.push("furniture".into());
    }
    if d.gather.is_some() {
        f.push("gatherable".into());
    }
    if d.plot {
        f.push("farm plot".into());
    }
    if !d.triggers.is_empty() {
        f.push(format!("{} triggers", d.triggers.len()));
    }
    f.join("; ")
});
def_facts!(CharacterDef, |d| format!(
    "\"{}\"; {}; {:?}{}{}{}{}{}",
    d.name,
    if d.combatant { "combatant" } else { "bystander" },
    d.behavior,
    d.stats.as_ref().map_or(String::new(), |s| format!("; stat block {} (AC {}, HP {}, CR {})", if s.template.is_empty() { "by hand" } else { &s.template }, s.ac, s.hp, s.cr)),
    if d.hostile { "; hostile" } else { "" },
    if d.shop.is_some() { "; shop" } else { "" },
    if d.triggers.is_empty() { String::new() } else { format!("; {} triggers", d.triggers.len()) },
    if d.description.is_empty() { String::new() } else { format!("; {}", d.description) }
));
def_facts!(SoundDef, |d| format!("file {}; volume {}", d.file, d.volume));
def_facts!(QuestDef, |d| format!("\"{}\"; {} stages [{}]; xp {}", d.title, d.stages.len(), d.stages.join(" | "), d.xp));
def_facts!(StructureDef, |d| format!("\"{}\"; {}x{} tiles; category {}; {} entities", d.name, d.w, d.h, d.category, d.entities.len()));
def_facts!(SpellDef, |d| format!("\"{}\"; level {}; {} part(s)", d.name, d.level, d.parts.len()));
def_facts!(RecipeDef, |d| format!("makes {} x{} from [{}]{}{}", d.result, d.count, d.ingredients.iter().map(|i| format!("{} x{}", i.item, i.count)).collect::<Vec<_>>().join(", "), if d.station.is_empty() { String::new() } else { format!(" at {}", d.station) }, if d.skill.is_empty() { String::new() } else { format!("; {}{}", d.skill, if d.level > 0 { " (proficiency needed)" } else { "" }) }));
def_facts!(AchievementDef, |d| format!("\"{}\"; {}{} conditions", d.name, if d.hidden { "hidden; " } else { "" }, d.conditions.len()));
def_facts!(rustpg_engine::defs::ModelDef, |d| format!(
    "\"{}\" {}{}; height {} px; clips [{}]; {} colour features{}",
    d.label(),
    d.file,
    if d.clip_files.is_empty() { String::new() } else { format!(" + {} clip file(s)", d.clip_files.len()) },
    d.height,
    d.clips.iter().map(|c| format!("{}={}", c.anim, c.clip)).collect::<Vec<_>>().join(", "),
    d.features.len(),
    if d.playable { "; playable" } else { "" }
));
def_facts!(rustpg_engine::races::RaceDef, |d| format!(
    "\"{}\"{}; bodies [{}] / [{}]; {}walk {} ft, hp {:+}/level; proficiencies [{}]{}",
    d.name,
    if d.playable { "; playable" } else { "" },
    d.bodies_male.join(", "),
    d.bodies_female.join(", "),
    if d.bonus_text().is_empty() { String::new() } else { format!("{}, ", d.bonus_text()) },
    d.walk_feet(),
    d.hp_per_level,
    d.skills.iter().map(|s| s.skill.clone()).collect::<Vec<_>>().join(", "),
    if d.size != 1.0 { format!("; size {}", d.size) } else { String::new() }
));

/// Calls a generic function on the definition list of `kind` (a kind from `parse_def_kind`).
macro_rules! on_defs {
    ($db:expr, $kind:expr, $f:ident ( $($arg:expr),* )) => {
        rustpg_engine::with_def_kind!($kind, |T| $f(T::list_mut($db) $(, $arg)*), else => unreachable!("parse_def_kind returns definition kinds only"))
    };
}

/// [`on_defs`] for any kind: `None` for kinds without definitions.
macro_rules! on_defs_opt {
    ($db:expr, $kind:expr, $f:ident ( $($arg:expr),* )) => {
        rustpg_engine::with_def_kind!($kind, |T| Some($f(T::list_mut($db) $(, $arg)*)), else => None)
    };
}

fn ids<T: DefFacts>(list: &mut [T]) -> Vec<String> {
    list.iter().map(|d| d.id().to_string()).collect()
}

fn lines<T: DefFacts>(list: &mut [T], filter: &str) -> Vec<String> {
    let f = filter.to_lowercase();
    list.iter().filter(|d| f.is_empty() || d.id().to_lowercase().contains(&f) || d.facts().to_lowercase().contains(&f)).map(|d| format!("{}: {}", d.id(), d.facts())).collect()
}

fn get<T: DefFacts>(list: &mut [T], id: &str) -> Option<Value> {
    list.iter().find(|d| d.id() == id).and_then(|d| serde_json::to_value(d).ok())
}

/// Inserts or replaces `def` (merging into the existing one if `merge`); returns (id, replaced).
fn upsert<T: DefFacts>(list: &mut Vec<T>, def: Value, merge: bool) -> Result<(String, bool), String> {
    let id = def.get("id").and_then(|v| v.as_str()).map(str::to_string).ok_or("the definition needs an \"id\" string")?;
    if !crate::rename::valid_name(&id) {
        return Err("ids use letters, digits, '_' and '-'".into());
    }
    let pos = list.iter().position(|d| d.id() == id);
    let value = match (merge, pos) {
        (true, Some(i)) => {
            let mut v = serde_json::to_value(&list[i]).map_err(|e| e.to_string())?;
            super::patch::merge(&mut v, &def);
            v
        }
        (true, None) => return Err(format!("merge: no {id} exists yet; send the whole definition (def_template) without merge")),
        (false, _) => def,
    };
    let value = with_stat_template(value);
    let parsed: T = serde_json::from_value(value).map_err(|e| format!("the definition isn't valid: {e}. def_template shows the shape"))?;
    match pos {
        Some(i) => list[i] = parsed,
        None => list.push(parsed),
    }
    Ok((id, pos.is_some()))
}

/// A character's `stats: {template: "guard", hp: 20}`: the SRD template's block with the given
/// fields over it (so an agent needn't copy the whole stat block).
fn with_stat_template(mut value: Value) -> Value {
    let Some(stats) = value.get_mut("stats").filter(|s| s.is_object()) else { return value };
    let Some(t) = stats.get("template").and_then(|t| t.as_str()).and_then(rustpg_engine::srd::npc_template) else { return value };
    let mut base = serde_json::to_value(t).unwrap_or_default();
    super::patch::merge(&mut base, stats);
    *stats = base;
    value
}

fn remove<T: DefFacts>(list: &mut Vec<T>, id: &str) -> bool {
    let before = list.len();
    list.retain(|d| d.id() != id);
    list.len() != before
}

/// A fresh definition of `kind` with sensible values (the editor's "+ New" defaults).
fn template(kind: RefKind, id: &str, db: &Database) -> (Value, &'static str) {
    let icon = String::new();
    match kind {
        RefKind::Texture => (
            val(&TextureDef::new(id, "textures/<file>.png", 32, 32)),
            "kind: Texture (props, effects, pictures) | Emotions (icons over heads; its tags are the emotions); frame_w/frame_h in image px; scale: image px per world px (1 default; 2 = high-resolution art); tags: named frame ranges [{name, first, last, fps}].",
        ),
        RefKind::Item => (
            val(&ItemDef::fresh(id)),
            "icon: a picture file of the project (PNG, at most 64 x 64; its usual place icons/items/<id>.png, written with write_asset; empty = a plain stand-in); weapon: {dice \"1d8\" (the SRD's damage dice; the wielder's modifier is added), damage_type (Slashing, Piercing, Bludgeoning, Fire… the SRD's 13; null = untyped), category: Simple|Martial, properties: [Ammunition|Finesse|Heavy|Light|Loading|Reach|Thrown|TwoHanded|Versatile], versatile \"1d10\", thrown_ft: [20, 60], mastery: Cleave|Graze|Nick|Push|Sap|Slow|Topple|Vex, ranged: null | {projectile (a picture file of the shot pointing right, drawn at its size in world px: icons/shots/arrow.png), range (tiles of 5 ft), long_range, ammo}, long (spears, staffs, polearms: carried and swung as long ones; only the look), effect: a condition on hit {condition: Poisoned|Prone|… or null, seconds (0 = until removed), level (exhaustion), save: {ability: \"con\", dc: 12} or null, ongoing: {dice: \"1d4\", damage_type: Poison (null = healing)} or null}}; armor: {slot: Clothing|Head|Body|Offhand|Back, category: Clothing|Light|Medium|Heavy|Shield, base_ac (body armor: its AC; a shield: what it adds), dex_max, str_min, stealth_disadvantage, resistances: [\"fire\"]} (Back = a backpack: bag_slots = the extra inventory slots while the player wears it; its model with hold Back sits on the upper back) (worn items count in play; figures' art shows what they wear); held: how figures with hand marks hold it {sprite (none: the icon), grip: [x, y] hold point as fractions of the picture, points: degrees, the picture's direction that lies on the hand's grip axis (icons -45), scale (0.5), hand: Right|Left|Both (none: by its kind)}; consumable + on_use triggers (ItemUse owner: UseItem event) = potions; food; teaches: a skill or spell id; tool: Pickaxe|Axe|Hoe|Rod… name used by props' gather; value in coins; crop: {stages: [{sprite, hours}], harvest: loot}; anims: {attack, idle, walk, block} = the animations 3D characters play holding it (weapons, shields), names models map (attack_1h|attack_2h|attack_thrust|attack_bow|attack_crossbow|attack_cast|attack_unarmed, idle_1h|idle_2h|idle_bow|idle_spear, block_shield|block_weapon|block_2h); empty = estimated from the weapon, a model without the clip plays its plain one.",
        ),
        RefKind::Prop => (
            val(&PropDef::fresh(id)),
            "model: a 3D model id (the prop is drawn as that model; states may name their own); texture: {texture, frame} (or {texture, frame, w, h} for a block of frames): the picture drawn on the map, only for a prop without a model (a prop drawn as a model names none); picture: a picture file of the prop (PNG, at most 256 x 256; icons/props/<id>.png, written with write_asset or rendered from its model by the command assets.render_prop; empty = the editor shows its model): only the editor's cards and the library show it; solid; low: true = while solid it stops walking but not shots and sight (barrels, chairs, fences; solid props that aren't low stop shots: trees, statues, stalls); hitbox [w, h] px at the feet; states: [{name, model, sprite (no model only), solid, light}] switched by SetState / set_state (default_state names the first); triggers (Prop owner: Interact, Enter, UseItem, Custom, Unlock, Lock…); container: {size, items: [{item, count}], conditions, locked_text, open_state}; lock: {key, consume_key, on_unlock: Nothing|Disappear|{ToState:{state}}, locked_text, unlock_text, relock, pick_difficulty}; use_spot: furniture {pose: Sit|Lie|Stand, offset, facing, long_rest (beds; default true: a long rest of 8 hours; false: sleeps until sleep_until), sleep_until}; gather: {tool, hits, loot, then_state}; regrow: {from, to, hours}; plot: a farm plot; building: a house built from measurements, its hitbox the footprint {height (walls, px), roof: Gable|Hip|Shed|Flat|Cone|Dome, pitch, overhang, wall / roof_picture: {texture, frame} (a roof_picture it names it keeps; without one it shows one of its style's roofs), openings: [{side: South|East|North|West, at (px along that wall), size [w, h], sill (0 = a door), picture, angle, depth (a round building's door set that many px into the wall: an opening with the picture flat at its back), arched: true (a door whose picture has a round top: the wall is open in that shape, the door set into it)}], chimneys, walls (false = a roof alone), round: true = a round building (a tower) on the ellipse inside the hitbox, its roof a Cone or a Dome (Gable, Hip, Shed are built as a cone), its openings placed by angle (degrees from the south toward the east: 0 south, 90 east, 180 north, 270 west; side and at are not used), never joined to another, room_wall: with round, a round room instead (no roof: a ring of wall that thick in px, 16 beside 48 px wall blocks; its doors (sill 0) are doorways to walk through, its windows show on the inside; paint its floor under it)}.",
        ),
        RefKind::Character => (val(&crate::defs::default_character(db, id, "New character")), "appearance: {model (a 3D model id; none: the mannequin), colors: {feature: [r,g,b]} (the model's colour features; missing = as made)}; equipment / inventory: the items it wears and carries (count in play; weapon, left hand and tools show in its hands: items' `model` or `held` picture); behavior: Static | {Wander:{radius}} | {Chase:{..}}; combatant: true for whoever fights (hit points, attacks: its stat block's; false = a bystander nothing harms); hostile + loot for enemies; speed: walking speed outside fights in px/s; shop: {title, currency, items: [{item, count, unlimited, price}], sell_rate, open_on_talk}; triggers (Character owner: Interact, Defeat, HpBelow, Custom…) hold its dialogs; portrait: a picture file for dialogs (icons/portraits/<id>.png), moods: {mood: picture file}; light: carried light; stats: its SRD stat block (abilities [str,dex,con,int,wis,cha], ac, hp, hit_dice \"2d8+2\", speed_ft, darkvision_ft, proficiencies [perception, save:dex], languages, cr \"1/8\", xp; template = one of the SRD NPCs: acolyte, bandit, bandit-captain, commoner, guard, knight, mage, noble, orc, goblin, priest, scout, thug, veteran…: {template: \"guard\"} fills in the template's values, fields given beside it change them; attacks: [{name, bonus, dice \"1d6+2\", damage_type, reach_ft, range_ft, long_ft}], multiattack: attacks per Attack action; null = none). Fights use the stat block (a combatant without one fights as the SRD's commoner; its XP is what defeating it is worth); without attacks a character attacks with the weapon in its hand, else unarmed."),
        RefKind::Sound => (val(&SoundDef { id: id.into(), file: "sounds/<file>.ogg".into(), volume: 1.0, caption: String::new(), loop_from: 0.0, loop_to: 0.0 }), "file: WAV or Ogg Vorbis under the project; volume 0..1; loop_from / loop_to: seconds into the file its loop repeats (music, ambience; 0 = start / end; what comes before loop_from plays once); caption: what it sounds like for players with Captions on (\"Door creaks\"; music: the track's name; translated; empty = none). Used by PlaySound / PlayMusic, map music, battle music and the project's built-in sounds."),
        RefKind::Quest => (
            val(&QuestDef {
                id: id.into(),
                title: "New quest".into(),
                description: String::new(),
                // (No steps: the quest designer's *Add a step* adds them, a given quest's done by
                // talking to the giver again; a placeholder step would be one nothing moves on.)
                stages: Vec::new(),
                giver: String::new(),
                offer: rustpg_engine::quest::QuestOffer { lines: vec!["I need your help.".into()], question: "Will you help?".into(), accept: "Yes".into(), decline: "Not now".into(), accepted: vec!["Thank you!".into()], declined: vec![] },
                rewards: rustpg_engine::quest::QuestRewards { items: vec![rustpg_engine::quest::RewardItem { item: "coin".into(), count: 10 }], ..Default::default() },
                ..Default::default()
            }),
            "stages: the journal lines in order (stage 0 is the first after Start); xp on completion; targets (optional, one per stage): {map, name} = where the stage leads (a placed character, prop or zone by name), shown as a quest marker. Triggers drive it: Action Quest{quest, op: Start|Advance|SetStage|Complete|Fail, stage}, Cond Quest{quest, check: NotStarted|Active|Completed|Failed|AtStage|StageAtLeast, stage}. The quest designer: giver = who offers it and takes it back: a placed character's name (just that one) or a character definition (every character placed from it); giver_name: its name in the dialogs (\"\" = its character's name, e.g. \"Tilda\" for a merchant_f) (\"\" = started by triggers / scripts; then offer, requires and Talk steps to the giver do nothing); requires: conditions (as in triggers) for the offer, e.g. [{cond:{Quest:{quest:\"other\", check:\"Completed\", stage:0}}, negate:false}] for a follow-up; offer: {lines, question (\"\" = starts after the lines), accept, decline, accepted, declined}; steps (one per stage, by index): {done: \"Manual\" | {Conditions:[conditions]} | {Talk:{character (a placed name or definition; \"\" = the giver), lines, when: [conditions, e.g. HasItem for a hand-in], speaker (its name in the dialog; \"\" = its character's / the giver's)}} | \"Reach\" (enter the stage's target zone / interact with its target), giver_line (said by the giver while the step is current), first_to: {map, name} (a Talk step whose `when` doesn't hold yet leads there instead of to its character: the cart with the flour, the oven), on_start / on_done: actions (as in triggers, e.g. {RunScript:{function}})}; rewards: {items: [{item, count}], skill_points, actions} given on completion (xp too). objects: [{map, name}] = placed items / props / characters that belong to the quest: hidden until it is started, then shown once while it is active.",
        ),
        RefKind::Structure => (val(&StructureDef { id: id.into(), name: "New structure".into(), w: 2, h: 2, ..Default::default() }), "w, h: size in tiles; materials: material ids, ground: (w*4) x (h*4) cells row by row (0 = keep the map's, 255 = no ground, else a materials slot + 1); decor_defs: prop ids, decor: decorations {def (slot), x, y (feet, pixels from the top-left), flip, state, layer Flat|Sorted|Above}; clear: w*h bytes (1 = placing removes the map's decorations there); collision: w*h bytes (0 keep, 1 solid, 2 walkable, 3 automatic); entities with positions relative to the top-left. Easier: build it on a map and capture_structure."),
        RefKind::Spell => (val(&SpellDef { icon: icon.clone(), ..SpellDef::fresh(id) }), "An SRD spell: level (0 = a cantrip), school, casting, range, area, components, concentration, duration, classes (whose lists it is on); parts = what it does, in order: Attack {ranged} | Save {ability, half} | Damage {by_level: [[slot level, dice]], damage_type} | Heal {by_level} | Condition {condition, on_fail} | Script {function} | …; visual: its projectile, impact effect and sound; story_only: cast only by events and scripts. Items with teaches = this id teach it."),
        RefKind::Recipe => (val(&RecipeDef::new(id, "<item id>", 1, vec![], "")), "result + count from ingredients [{item, count}]; station: a prop id the player must use (empty = anywhere, craftable from the inventory), station_state: the state it must be in (a lit fire); skill + level required; tools: item ids that must be in the inventory; quality: [{level, result}] better results at higher skill."),
        RefKind::Achievement => (val(&AchievementDef { id: id.into(), name: "New achievement".into(), description: String::new(), icon, hidden: false, conditions: vec![] }), "conditions: checked while playing (same shapes as trigger conditions: Quest, Flag, Var, Defeated, Level, HasItem, …); hidden: shown as ??? until unlocked; also unlocked by the UnlockAchievement action / unlock_achievement()."),
        RefKind::Race => (val(&rustpg_engine::races::RaceDef::fresh(id)), "bodies_male / bodies_female: model ids (the creator offers them with a colour row per colour feature, and they get the race's size); walk_ft: walking speed in feet (0 = 30), hp_per_level: extra hit points per level, ability_bonuses: {\"con\": 2} (SRD 5.2.1 species have none: the background raises scores), size_category: Small / Medium / Large, traits: [{id, name, description, effects, choice: \"choice-id:option\" (only with that option picked: a lineage), level: the hero level it starts at}] (FeatureEffects: ArmorClass, Resistance, Speed, Act {act: Breath | Spell {spell, level, ability} …}, InspirationOnLongRest…); skills: [{skill, level: 1}] = proficiencies (SRD skills like perception, tools like smiths-tools, saves like save:con) a hero of the race has; size: 1 = as drawn (trolls 1.5: bigger sprite and hitbox); playable: offered in the creator. Characters name their race in `race`. choices: [{id, label, kind: Ability|Skill|Tool|Language|Ancestry|Cantrip|Feat|Size|Spellcasting, choose, options, grants, names, colors: {option: {feature: [r,g,b]}}}] (colors: picking the option colours the models' features; the creator offers such a choice on page 1 and no rows for those features)."),
        RefKind::Model => (
            val(&rustpg_engine::defs::ModelDef::new(id, "models/<file>.glb")),
            "file: a rigged .glb under models/ (Meshy, Blender…); clip_files: more .glb files with clips of the same rig; shared_clips: clip files of another model with the same bone names, fitted to this one's bones (share_model_clips sets them); height: standing height in world px (40 = a person); clips: [{anim: walk|idle|attack|hurt|sit|sleep|fish|farm|craft|chop|mine|sweep|read|sneak or a weapon animation (attack_1h, attack_2h, attack_thrust, attack_bow, attack_crossbow, attack_cast, attack_unarmed, idle_1h, idle_2h, idle_bow, idle_spear, block_shield, block_weapon, block_2h), clip: the clip's name in the files, fps (12), hit: 0..1 where an attack's blow lands / a block's guard is up (0.42)}]; features: colour features of its texture (as a figure sheet's); playable / female: offered in the character creator. Characters use it with appearance.model.",
        ),
        RefKind::Material => (
            val(&rustpg_engine::ground::MaterialDef::fresh(id)),
            "texture: a seamless PNG under the project (up to 1024 x 1024 px, sizes in steps of 8), repeated over the painted ground; texels: its pixels per world pixel (1 = a 128 px texture over 4 tiles; the new look's painted ground 4); edge: Soft (a wide fade, ragged by edge_noise px) | Straight (along the 8 px cells: floors, carpets); priority 0..255: the higher material is drawn over the lower where they meet; rim: null | {color: [r,g,b], width: px} a fringe outside its edge; walk: Walk | Solid (blocks walking, shots, sight) | Low (blocks walking only: water); step: footstep sound id; scroll: [x, y] px per second (flowing water).",
        ),
        RefKind::Scatter => (
            val(&rustpg_engine::decor::ScatterDef::fresh(id)),
            "props: [[prop id, weight], …] placed at random by the scatter brush / the scatter agent tool (weights: how often each comes); density: decorations per tile (0.05 a sparse wood, 0.5 flowers); spacing: least distance between two in px; flip: mirror half of them; layer: Flat | Sorted | Above.",
        ),
        RefKind::BuildingStyle => (
            val(&rustpg_engine::defs::BuildingStyleDef { storey_from: 50.0, storey_out: 6.0, ..rustpg_engine::defs::BuildingStyleDef::fresh(id) }),
            "How a kind of house is made; a prop's building names it (building.style). uneven: 0 straight .. 1 an old house; lean, batter, bend; walls / upper_walls / roofs: pictures {texture, frame}, each building shows one of each, chosen from its place (empty = the building's own; roofs only for buildings that name no roof_picture); storey_from (px; 0 = none) and storey_out: the upper storey standing out; frame: None | Upper | Whole timbers in the picture timber; stone, foot_stones 0..1, corner_stones, buttresses 0..1; patches: see-through pictures of bare wall; stains 0..1; ivy_picture, ivy 0..1; framed: door and window pictures that get sills, lintels and shutters; shutters: board pictures; window: the picture in dormers, turrets and bays; dormers: one for every so many px of roof (0 = none); turrets, bay_windows, porches 0..1: how many of the buildings have one; chimneys: height of crooked stone chimneys (0 = plain ones); rafters. A building leaves parts of its style out with building.without.",
        ),
        RefKind::Font => (
            val(&rustpg_engine::fonts::FontDef { file: "fonts/<file>.ttf".into(), ..rustpg_engine::fonts::FontDef::fresh(id) }),
            "file: a TTF / OTF under the project (write_asset it into fonts/); pixel: a pixel font's grid size (texts are drawn at whole multiples of it), 0 = a smooth font; scale: size against the built-in font (1 = as big); offset_y: baseline shift as a part of the size (+ = down); license: its licence text file (exported with it); credit. The project's `fonts` (in project.ron: ui, dialog, hud, title, map, number = font ids, fallback = font ids tried per character) chooses what the game draws with; empty = the fonts built into the game (Latin with every accent, Greek, Cyrillic, and the Japanese and Chinese of the game's own texts: a game's own Japanese, Chinese or Korean texts need a font, e.g. the library's noto_serif_cjk_jp / _sc / _tc / _kr as a fallback).",
        ),
        RefKind::Skin => (
            val(&rustpg_engine::skin::SkinDef { frame: Some(rustpg_engine::skin::NineSlice::new("<texture>")), ..rustpg_engine::skin::SkinDef::fresh(id) }),
            "A UI skin; every part is optional (left out = the built-in look). Pictures are nine-slices {texture, frame, corner (corner size in picture px, 4), scale (screen px per picture px, 2), tile (repeat edges / middle instead of stretching)} of a sprite sheet: frame (every window and menu panel), section (a panel inside a window, e.g. the inventory's sides; none = frame), dialog (dialog / choice box; none = frame), name_box (a box for the speaker's name on the dialog box's top edge), hud (the HUD panel; none = frame), button, button_hover (also the open tab), cursor (the selection marker of menus, lists, slots), toast, hp.frame (behind the hearts), mana.frame, xp.frame (around those bars). Colours are \"#rrggbb\" or \"#rrggbbaa\": background, border (panels without a picture), button_fill, button_hover_fill, cursor_fill, toast_fill, toast_text, text {normal, dim, highlight, disabled, title, positive, negative}, hp/mana/xp {fill, back} (hp = the hearts), colors: [[name, colour], …] = colour names for dialog texts ({c:name}). The project's `skin` (set_project_config) picks the one the game uses; empty = built in. High contrast (Options) always shows the built-in look.",
        ),
        RefKind::CommonEvent => (
            val(&rustpg_engine::common_events::CommonEventDef { actions: vec![rustpg_engine::events::Action::Wait { seconds: 1.0 }], ..rustpg_engine::common_events::CommonEventDef::fresh(id) }),
            "A common event: name; trigger: Call (only when an action CallCommon {id} or call_common(\"id\") runs it) | {Parallel: {flag}} (its actions again and again while the flag is set, beside play, in a queue of its own; clearing the flag stops it at once) | {Autorun: {flag}} (queued into the main event queue whenever it is idle while the flag is set: the player waits; clear the flag in its actions to end it); actions: the same actions as triggers (see the actions resource).",
        ),
        RefKind::Class => (
            val(&rustpg_engine::classes::ClassDef::fresh(id)),
            "A class (SRD 5.2.1; the twelve come from the starter library): hit_die (6-12), saves [str, con], proficiencies (armor / weapon / tool ids), skill_choices + skill_options, equipment [{item, count}], subclass_level + subclass_title, levels (20: {features: [ids], numbers: {rage_count: 2}}), subclasses [{id, name, levels: [[3, [feature ids]]]}], features [{id, name, level, text, effects: [FeatureEffect…], choice}]. Library_add the SRD's rather than writing one.",
        ),
        RefKind::Disease => (
            val(&rustpg_engine::diseases::DiseaseDef { exhaustion: 1, course: rustpg_engine::diseases::Course::Exhaustion, ..rustpg_engine::diseases::DiseaseDef::fresh(id) }),
            "A magical contagion (SRD 5.2.1; Cackle Fever, Sewer Plague, Sight Rot and a diseased rat's Rat-Bite Fever come from the starter library): name, description; save (Con) + dc: the save against catching it and of its course (0 = none); onset: dice of hours (onset_days: of days) until the symptoms show (\"\" = at once); exhaustion: levels at the onset, keeps_exhaustion: rests don't lower it; no_natural_healing (only magic heals), no_rest_healing, half_hit_dice; max_hp_loss: dice every 24 hours (at 0 the hero dies); condition: one while sick, ends_with_condition: magic that ends the condition ends the contagion; when_hurt: {damage, damage_type, condition, seconds, exhausted} a fit when hurt (by other damage than its own; exhausted: only with exhaustion) unless a save succeeds; course after each long rest (at_dawn: each dawn instead): None | Exhaustion (a failed save adds a level, a success takes one away, it ends at none) | {Successes: {count}} (it ends after that many successful saves); immunity_days: days it can't be caught again. Monsters give it with a rider's disease (stat block attacks' on_hit), events with ExposeDisease, scripts with infect(id).",
        ),
        RefKind::Background => (
            val(&rustpg_engine::backgrounds::BackgroundDef {
                ability_scores: vec![rustpg_engine::srd::Ability::Int, rustpg_engine::srd::Ability::Wis, rustpg_engine::srd::Ability::Cha],
                feat: "magic-initiate".into(),
                feat_picks: vec!["list:cleric".into()],
                proficiencies: vec!["insight".into(), "religion".into(), "calligraphers-supplies".into()],
                gold: 50,
                ..rustpg_engine::backgrounds::BackgroundDef::fresh(id)
            }),
            "A background the character creator offers (SRD 5.2.1): name, description; ability_scores: the three abilities whose scores it raises (the player places +2 / +1 or +1 on each, never above 20); feat: the Origin feat it gives (a feat id); feat_picks: what is chosen with it already (\"list:cleric\" = Magic Initiate's spell list); proficiencies: its two skills and its tool (insight, thieves-tools); language_choices: languages the hero picks beyond every hero's (rare ones too); equipment: [{item, count}] starting items, or gold: the gold pieces the player may take instead (0 = no choice).",
        ),
        RefKind::Cutscene => (
            val(&rustpg_engine::cutscenes::CutsceneDef {
                tracks: vec![rustpg_engine::cutscenes::CutsceneTrack {
                    kind: rustpg_engine::cutscenes::TrackKind::Actor,
                    target: "player".into(),
                    cues: vec![rustpg_engine::cutscenes::Cue { at: 0.5, wait: true, action: rustpg_engine::events::Action::WalkTo { target: "player".into(), x: 5, y: 5 } }],
                }],
                ..rustpg_engine::cutscenes::CutsceneDef::fresh(id)
            }),
            "A cut-scene as a timeline: name; map (the map it is made for: the editor previews it there); tracks [{kind: Actor | Camera | Dialog | Sound | Screen, target (an Actor track's character: \"player\" or a name), cues: [{at: seconds from the start, wait: true = the scene waits until it is done (a dialog closed, a walk arrived; the cues after it come that much later) / false = it runs alongside, action: any action (WalkTo, Face, Emote, Camera, Dialog, PlaySound, ShowPicture, …)}]}]. PlayCutscene {function: id} (or cutscene(\"id\") in scripts) plays it; a script function of that name otherwise.",
        ),
        RefKind::Animation => (
            val(&rustpg_engine::animations::AnimationDef {
                cels: vec![rustpg_engine::animations::Cel { texture: "fx_fire-bolt".into(), additive: true, light: 3.0, ..Default::default() }],
                flashes: vec![rustpg_engine::animations::AnimFlash { at: 0.1, color: [255, 160, 60, 200], seconds: 0.3, screen: false }],
                sounds: vec![rustpg_engine::animations::AnimSound { at: 0.0, sound: "fireball".into() }],
                ..rustpg_engine::animations::AnimationDef::fresh(id)
            }),
            "An animation played at a point (spells' impact, Play effect {sprite: {texture: id}}, effect(\"id\", x, y)) or on a character (Weapon.hit_anim and a stat block attack's anim on whoever a hit lands on, ItemDef.use_anim on who uses it, a class Act's anim). Times in seconds from its start, places in pixels from the point (the middle of the target's body; +y down). cels [{at, sheet, first, last (both 0 = all frames), fps, loops, offset [x, y], scale, rotation (degrees), opacity, additive, light (tiles), glow [r,g,b], end: {offset, scale, rotation, opacity} = where it moves to over its time}], emitters [{at, duration (0 = a burst), count, offset, area (radius), direction (degrees: 0 right, -90 up), spread, speed, speed_var, lifetime, size, size_end, color [r,g,b,a], color_end, gravity (+ = down), additive}], flashes [{at, screen: false = the target's figure / true = the screen, color [r,g,b,a], seconds}], sounds [{at, sound}].",
        ),
        RefKind::VisualScript => (
            val(&{
                use rustpg_engine::visual::{Link, Node, NodeKind, Value as V};
                let mut s = rustpg_engine::visual::VisualScript::fresh(id);
                // (Beside the Start node with room between them: the canvas draws a node 230 wide.)
                let mut give = Node { id: 2, kind: NodeKind::Call { function: "give_item".into(), arity: 0 }, pos: [340.0, 80.0], values: Default::default() };
                give.values.insert("item".into(), V::Text("potion".into()));
                give.values.insert("count".into(), V::Num(1.0));
                s.nodes.push(give);
                s.links.push(Link { from: 1, out: "out".into(), to: 2, input: "in".into() });
                s
            }),
            "A script function made of nodes (the editor's Nodes tab; saved definitions write every visual script's Rhai into scripts/visual_scripts.rhai, so triggers, hooks and other scripts call it by its id). id = the function's name (small letters, digits, _); params [{name, kind: Num|Bool|Text|List|Map|Any}]; returns: a kind or null; nodes [{id, kind, pos [x, y], values {input name: {Num: 3} | {Bool: true} | {Text: \"potion\"}} (inputs nothing is linked to)}]; links [{from: node id, out: output pin, to: node id, input: input pin}]. Node kinds: Start (outputs: flow \"out\" and one per parameter), Return (input \"value\" when it returns), {Call: {function: an API function, another visual script or a text script function (then arity: its parameter count)}} (inputs: the parameters by name; a function without a result and one that acts (check, roll, give_item…) has flow \"in\"/\"out\", its result is output \"result\"; a query (has_item, flag) is a value node with output \"result\" only), If (flow in, condition; flow then / else), {Sequence: {steps: n}} (flow outputs \"1\"..\"n\"), Repeat (in, count; body, done, index), ForEach (in, list; body, done, item, index), {Value: {kind}} (output value: its values.value), {Math: {op: Add|Sub|Mul|Div|Rem|Min|Max}} (a, b; result), {Compare: {op: Eq|Ne|Lt|Le|Gt|Ge}}, {Logic: {op: And|Or}}, Not (value; result), Join (a, b; result text), {SetLocal: {name}} (in, value; out), {GetLocal: {name}} (value), {Comment: {text}}. Flow outputs lead to one node; value outputs to any number; problems (missing functions, wrong types, results used before their step) make the function do nothing and show in Problems.",
        ),
        RefKind::WorldMap => (
            val(&{
                use rustpg_engine::worldmaps::{Place, Point, Route, WorldMapDef};
                let place = |id: &str, x: f32, y: f32, known: bool| Place { id: id.into(), name: id.into(), x, y, map: id.into(), spawn: "start".into(), known, ..Default::default() };
                WorldMapDef {
                    places: vec![place("village", 300.0, 400.0, true), place("harbour", 800.0, 300.0, false)],
                    routes: vec![Route { id: "coast_road".into(), from: "village".into(), to: "harbour".into(), points: vec![Point { x: 550.0, y: 420.0 }], time: 6.0, ..Default::default() }],
                    ..WorldMapDef::fresh(id)
                }
            }),
            "A world map (the travel screen): name; picture: a PNG of the project (write_asset it, e.g. textures/world.png) stretched over width x height points (give the picture's size to measure points in its pixels; empty = plain parchment); music: a sound's id played while its travel screen is open and on the journey (empty: what played goes on); places [{id, name, description, x, y (points from the top-left), map + spawn (where arriving leads; spawn \"\" = the map's first), known (false: shown once discovered: its map entered, a World exit or Open world map naming it, know_place)}]; routes [{id, from, to (place ids; travelled both ways), points [{x, y}] (where the line bends, from `from` toward `to`), time + unit Hours|Days (Days: 8 hours on the road and a night's camp each), terrain (\"road\"), needs {flag, item, text (what players read while it is closed)}, encounters {monsters [{character, count}], difficulty Fixed|Low|Moderate|High, chance (percent a stretch), every (hours a stretch: 24 = per day)} (none: its terrain's), events [{id, when {\"Share\": {\"share\": 0.5}} | {\"After\": {\"hours\": 2}} | {\"Chance\": {\"chance\": 30, \"every\": 24}}, common (a common event), function (a script function: journey_delay, journey_turn_back, journey_detour change the journey), conditions, once}]}]; terrains [{terrain (\"\" = every other), battle_map (a small map: a spawn point for the party, a Spawn zone \"foes\" for the monsters, a WorldExit zone with world \"\" as the way on or back), spawn, foes, encounters}]. A zone {\"WorldExit\": {\"world\": id, \"place\": place id}} opens it; so do the action OpenWorldMap {world, place, travel_to, by (a vehicle id: the journey with it, its fare paid, since 0.41)} and open_world_map(world, place) / travel_to(world, place) / travel_by(world, place, vehicle).",
        ),
        RefKind::Vehicle => (
            val(&rustpg_engine::vehicles::VehicleDef { speed: 2.0, seats: 2, price: 7500, ..rustpg_engine::vehicles::VehicleDef::fresh(id) }),
            "A mount or vehicle for journeys on world maps (never ridden on ordinary maps or in fights): name, description; kind: land (a horse, a cart), river (a boat), sea (a ship) or a kind of your own: a route's vehicles [kinds] say who can travel it (empty = foot and land: a road; \"foot\" = walking); speed: a route's time is divided by it; seats: the party it carries (0 = any); load: the pounds the hero may carry along (0 = any); price in cp (a shop's ware {vehicle: id} without a price of its own); picture: its mark on the travel screen; encounters {monsters [{character, count}], difficulty, chance, every}: its own table on its journeys (battle maps are the world map's terrains'), table: Beside | Instead (of the route's); upkeep {money: cp a day, items [{item, count}] a day, waiting: also each day it waits} when the project's rules.upkeep is on. Owned vehicles lie where the party left them: GiveVehicle {vehicle, world, place} / TakeVehicle {vehicle}, give_vehicle(id) / take_vehicle(id); a world map's place sells passage [{vehicle, fare: cp per hour of the route, routes: [ids] (empty = all its kind can travel), hire}].",
        ),
        RefKind::Feat => (
            val(&rustpg_engine::feats::FeatDef {
                category: rustpg_engine::feats::FeatCategory::General,
                description: "You gain the following benefits.".into(),
                prerequisite: rustpg_engine::feats::Prerequisite { level: 4, ..Default::default() },
                ability_increase: rustpg_engine::feats::AbilityIncrease { points: 1, abilities: vec![rustpg_engine::srd::Ability::Str, rustpg_engine::srd::Ability::Dex], max: 20 },
                effects: vec![rustpg_engine::classes::FeatureEffect::GrappleAdvantage],
                ..rustpg_engine::feats::FeatDef::fresh(id)
            }),
            "A feat (SRD 5.2.1; the starter library has the document's 17): name, description (what players read when choosing); category Origin | General | FightingStyle | EpicBoon: a class feature whose choice is {\"Feat\": {category, any}} offers the feats of its category the character qualifies for (Ability Score Improvement: General with any = also the others it qualifies for; Fighting Style; Epic Boon at 19); prerequisite {level, abilities [Str…] + score (one of them at least), feature None | FightingStyle | Spellcasting}; repeatable; ability_increase {points (+1s the player places), abilities (empty = any), max (0 = 20; epic boons 30)}; proficiencies: skills or tools of the player's choice (Skilled 3); effects: the class features' FeatureEffects (FightingStyle {style}, InitiativeProficiency, SavageAttacker, GrappleAdvantage, IgnoreResistance {types}, SlotChance {max_level, die}, HitOnMiss, Sense {sense, feet}, Bonus…); icon icons/feats/<id>.png. The pick is kept as feat:<id> in a class's choices; give_feat(id) / the action GiveFeat {feat} give one outright; has_feat(id) and the condition HasFeat {feat} test it.",
        ),
        RefKind::God => (
            val(&rustpg_engine::gods::GodDef {
                name: "Hestra".into(),
                title: "the Hearthmother".into(),
                description: "She keeps the fire that keeps the house.".into(),
                alignment: rustpg_engine::alignment::Alignment::LawfulGood,
                domains: "Hearth, Light".into(),
                pantheon: "The Kindled".into(),
                ..rustpg_engine::gods::GodDef::fresh(id)
            }),
            "A god heroes may worship (the engine's own: the SRD 5.2.1 has none; a project's own, not a library asset): name, title (\"the Hearthmother\"), description (what players read when choosing in the creator); alignment Unaligned | LawfulGood | NeutralGood | ChaoticGood | LawfulNeutral | Neutral | ChaoticNeutral | LawfulEvil | NeutralEvil | ChaoticEvil; domains: the words it stands for (text, no rules); pantheon: a name grouping gods (several pantheons a project; \"\" = none); icon: its holy symbol icons/gods/<id>.png (64 x 64 at most, write_asset it). The creator asks for a god when the project has gods: the classes of project.creation.god_classes (default [\"cleric\"]) must choose one, others may choose none; a must-class taken later asks in the level-up window. No rule effect: content tests it with the condition Worships {god} (\"\" = any god), sets it with the action SetGod {god}, scripts god() / worships(id) / set_god(id) / god_alignment(id).",
        ),
        RefKind::Map => (Value::Null, "maps are not definitions"),
        RefKind::Skill => (Value::Null, "skills are the SRD's (perception, stealth, ...): no definitions since 0.28"),
    }
}

fn val<T: Serialize>(t: &T) -> Value {
    serde_json::to_value(t).unwrap_or(Value::Null)
}

fn json_str(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

impl Workspace {
    fn def_ids(&mut self, kind: RefKind) -> Vec<String> {
        let db = &mut self.project.db;
        on_defs!(db, kind, ids())
    }

    pub(crate) fn mcp_list_defs(&mut self, p: ListDefsParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let kind = parse_def_kind(&p.kind)?;
        let filter = p.filter.clone().unwrap_or_default();
        let db = &mut self.project.db;
        let rows = on_defs!(db, kind, lines(&filter));
        let total = rows.len();
        text(format!("{} {}{}:\n{}", total, plural(kind), if filter.is_empty() { String::new() } else { format!(" matching \"{filter}\"") }, page(rows, p.offset.unwrap_or(0))))
    }

    pub(crate) fn mcp_get_def(&mut self, p: DefParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let kind = parse_def_kind(&p.kind)?;
        let db = &mut self.project.db;
        match on_defs!(db, kind, get(&p.id)) {
            Some(v) => text(json_str(&v)),
            None => Err(format!("no {} \"{}\".{}", kind.name(), p.id, suggestions(&p.id, self.def_ids(kind).iter().map(String::as_str)))),
        }
    }

    /// `edit_frames`: frame operations on a texture's image (see `frame_ops`).
    pub(crate) fn mcp_edit_frames(&mut self, p: EditFramesParams) -> Result<Reply, String> {
        use crate::frame_ops::Frames;
        self.mcp_need_project()?;
        let d = self.project.db.texture(&p.texture).ok_or_else(|| format!("\"{}\" is not a texture.{}", p.texture, suggestions(&p.texture, self.project.db.textures.iter().map(|t| t.id.as_str()))))?.clone();
        let path = self.project.root.join(&d.image);
        let mut img = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| rustpg_engine::imageio::Rgba::decode(&b).map_err(|e| format!("{e:#}")))?;
        let mut f = Frames { img: &mut img, frame: (d.frame_w.max(1), d.frame_h.max(1)) };
        let (cols, rows) = (f.cols(), f.rows());
        let need = |v: Option<u32>, what: &str, max: u32| v.filter(|v| *v < max).ok_or(format!("{what} (below {max}) is needed for {}", p.op));
        let msg = match p.op.as_str() {
            "copy_row" => {
                let (from, to) = (need(p.row, "row", rows)?, need(p.to_row, "to_row", rows)?);
                let frames = f.row(from);
                f.put_row(to, &frames);
                format!("Row {from} copied to row {to}")
            }
            "clear_row" => {
                let r = need(p.row, "row", rows)?;
                f.clear_row(r);
                format!("Row {r} cleared")
            }
            "duplicate" => {
                let k = need(p.frame, "frame", cols * rows)?;
                if !f.duplicate(k) {
                    return Err(format!("frame {k} is in the last column"));
                }
                format!("Frame {k} copied into frame {}", k + 1)
            }
            "nudge" => {
                let k = need(p.frame, "frame", cols * rows)?;
                f.nudge(k, p.dx.unwrap_or(0), p.dy.unwrap_or(0));
                format!("Frame {k} moved by {},{}", p.dx.unwrap_or(0), p.dy.unwrap_or(0))
            }
            "replace_color" => {
                let (from, to) = (p.from.ok_or("from: [r, g, b] is needed")?, p.to.ok_or("to: [r, g, b] is needed")?);
                let frames: Option<Vec<u32>> = match p.scope.as_deref().unwrap_or("texture") {
                    "frame" => Some(vec![need(p.frame, "frame", cols * rows)?]),
                    "row" => {
                        let r = need(p.row, "row", rows)?;
                        Some((r * cols..(r + 1) * cols).collect())
                    }
                    _ => None,
                };
                format!("Replaced {} pixel(s)", f.replace_color(from, [to[0], to[1], to[2], 255], frames.as_deref()))
            }
            other => return Err(format!("unknown op \"{other}\": copy_row, clear_row, duplicate, nudge or replace_color")),
        };
        crate::files::write_file(&path, img.encode().map_err(|e| format!("{e:#}"))?).map_err(|e| e.to_string())?;
        rustpg_engine::sys::file_changed(&path);
        self.reload_assets();
        text(format!("{msg} in {} ({}); the art was reloaded.", d.id, d.image))
    }

    /// `texture_colors`: a texture's exact colours with counts, rows and features.
    pub(crate) fn mcp_import_model(&mut self, p: ImportModelParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let path = std::path::PathBuf::from(&p.path);
        if !path.is_file() {
            return Err(format!("no file {}", p.path));
        }
        if let Some(id) = &p.clips_for {
            if self.project.db.model(id).is_none() {
                return Err(format!("no model \"{id}\"{}", suggestions(id, self.project.db.models.iter().map(|m| m.id.as_str()))));
            }
        }
        let rel = crate::files::import_asset(&self.project.root, &path, "models").map_err(|e| format!("{e:#}"))?;
        let msg = self.use_model_file(p.clips_for.as_deref().unwrap_or(""), p.clips_for.is_some(), &rel);
        if msg.contains("can't be used") {
            return Err(msg);
        }
        text(msg)
    }

    /// `model_sheet`: the model as the game draws it.
    pub(crate) fn mcp_model_sheet(&mut self, p: ModelSheetParams) -> Result<Reply, String> {
        use rustpg_engine::entity::Facing;
        self.mcp_need_project()?;
        let db = &self.project.db;
        let d = db.model(&p.model).ok_or_else(|| format!("no model \"{}\"{}", p.model, suggestions(&p.model, db.models.iter().map(|m| m.id.as_str()))))?;
        if p.clip.is_none() && (p.at.is_some() || p.views.is_some()) {
            return Err("at and views are for one clip: name it with clip (animations take moments and facings)".into());
        }
        let mut look = rustpg_engine::defs::Appearance::default();
        // A piece: on the first figure it fits, in its own slot.
        match &d.part {
            Some(part) => {
                look.model = part.fits.iter().find(|b| db.model(b).is_some()).cloned().ok_or("the piece lists no figure of this project under the figures it fits: nothing to show it on")?;
                look.parts.insert(part.slot.clone(), d.id.clone());
            }
            None => look.model = d.id.clone(),
        }
        look.parts.extend(p.parts.clone().unwrap_or_default());
        for (name, hex) in p.colors.clone().unwrap_or_default() {
            let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).map_err(|_| format!("colour \"{hex}\": RRGGBB expected"))?;
            look.colors.insert(name, [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        for item in p.worn.iter().flatten().chain(&p.weapon).chain(&p.offhand).chain(&p.back) {
            if db.item(item).is_none() {
                return Err(format!("no item \"{item}\"{}", suggestions(item, db.items.iter().map(|i| i.id.as_str()))));
            }
        }
        let gear = rustpg_engine::render::model::Gear { weapon: p.weapon.clone(), offhand: p.offhand.clone(), back: p.back.clone(), worn: p.worn.clone().unwrap_or_default(), ready: true, ..Default::default() };
        if let Some(clip) = &p.clip {
            return self.clip_sheet(&look, &gear, clip, p.at.as_deref(), p.views.as_deref(), p.zoom.unwrap_or(2).clamp(1, 4));
        }
        let anims = p.anims.clone().unwrap_or_else(|| vec!["idle".into(), "walk".into(), "attack".into()]);
        let facings: Vec<Facing> = match &p.facings {
            None => vec![Facing::Down, Facing::Left, Facing::Right, Facing::Up],
            Some(f) => f
                .iter()
                .map(|f| match f.as_str() {
                    "down" => Ok(Facing::Down),
                    "left" => Ok(Facing::Left),
                    "right" => Ok(Facing::Right),
                    "up" => Ok(Facing::Up),
                    other => Err(format!("facing \"{other}\": down, left, right or up")),
                })
                .collect::<Result<_, _>>()?,
        };
        let moments = p.moments.unwrap_or(4).clamp(1, 8) as usize;
        let zoom = p.zoom.unwrap_or(2).clamp(1, 4);
        let ground = gfx::color::Color::from_rgba(74, 112, 62, 255);
        let (img, cell) = self.assets.models.sheet(db, &look, &gear, &anims, &facings, moments, ground).ok_or_else(|| {
            let err = self.assets.models.error_of(&look.model);
            err.unwrap_or_else(|| format!("{} isn't loaded, or the sheet would be larger than 8192 pixels (fewer animations or moments)", look.model))
        })?;
        let (w, h) = (img.width() as u32, img.height() as u32);
        let mut out = rustpg_engine::imageio::Rgba::new(w * zoom, h * zoom);
        for y in 0..h * zoom {
            for x in 0..w * zoom {
                let i = ((y / zoom * w + x / zoom) * 4) as usize;
                let o = ((y * w * zoom + x) * 4) as usize;
                out.px[o..o + 4].copy_from_slice(&img.bytes[i..i + 4]);
            }
        }
        let png = out.encode().map_err(|e| format!("{e:#}"))?;
        let parts = rustpg_engine::render::model::parts_of(db, &look.model, &look, &gear);
        let note = format!(
            "{} as the game draws it, enlarged {zoom}x: rows {} (top to bottom), columns {} with {moments} moments each; cells of {}x{} px. Pieces shown: {}.",
            look.model,
            anims.join(", "),
            facings.iter().map(|f| format!("{f:?}").to_lowercase()).collect::<Vec<_>>().join(", "),
            cell.0 * zoom,
            cell.1 * zoom,
            if parts.is_empty() { "none".to_string() } else { parts.join(", ") }
        );
        Ok(Reply::TextImages(note, vec![png]))
    }

    /// `model_check`: what is wrong with a model, its measures, and what a figure's still lacks of all the game can ask of it.
    pub(crate) fn mcp_model_check(&mut self, p: ModelCheckParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let db = &self.project.db;
        let d = db.model(&p.model).ok_or_else(|| format!("no model \"{}\"{}", p.model, suggestions(&p.model, db.models.iter().map(|m| m.id.as_str()))))?;
        let Some(lines) = self.assets.models.check(db, &d.id, self.is_figure(&d.id).unwrap_or(true)) else {
            let err = self.assets.models.error_of(&d.id);
            return Err(err.unwrap_or_else(|| format!("{} isn't loaded (its file {})", d.id, d.file)));
        };
        let problems = lines.iter().filter(|l| l.starts_with('!')).count();
        let size = std::fs::metadata(self.project.root.join(&d.file)).map(|m| m.len() / 1024).unwrap_or(0);
        text(format!("{} ({}), {} ({size} KB): {}\n{}", d.label(), d.id, d.file, if problems == 0 { "no problems".to_string() } else { format!("{problems} problem(s), marked !") }, lines.into_iter().chain(self.model_lacks(&p.model).into_iter().flat_map(|l| l.lines())).collect::<Vec<_>>().join("\n")))
    }

    /// `model_info`: a model's bones, clips, animations, fits, build and colours, and what was changed by hand on one of the figure kit's.
    pub(crate) fn mcp_model_info(&mut self, p: ModelInfoParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let d = self.project.db.model(&p.model).ok_or_else(|| format!("no model \"{}\"{}", p.model, suggestions(&p.model, self.project.db.models.iter().map(|m| m.id.as_str()))))?.clone();
        let Some(i) = self.assets.models.info(&d.id) else {
            let err = self.assets.models.error_of(&d.id);
            return Err(err.unwrap_or_else(|| format!("{} isn't loaded (its file {})", d.id, d.file)));
        };
        let mut out = vec![
            format!(
                "{} ({}): {} triangles, {} bones{}, height {} px, file {}{}{}",
                d.label(),
                d.id,
                i.triangles,
                i.bones.len(),
                if i.hands { ", hands" } else { ", no hand bones" },
                d.height,
                d.file,
                if d.clip_files.is_empty() { String::new() } else { format!(" + {}", d.clip_files.join(", ")) },
                if d.shared_clips.is_empty() { String::new() } else { format!(", shared clips (share_model_clips): {}", d.shared_clips.join(", ")) }
            ),
            format!("clips: {}", i.clips.iter().map(|(n, s)| format!("{n} ({s:.1} s)")).collect::<Vec<_>>().join(", ")),
            format!("animations: {}", rustpg_engine::model::ANIMS.iter().map(|a| format!("{a}={}", d.clip_of(a).map_or("-", |c| c.clip.as_str()))).collect::<Vec<_>>().join(", ")),
        ];
        let more: Vec<String> = rustpg_engine::model::all_anims()
            .skip(rustpg_engine::model::ANIMS.len())
            .filter_map(|a| d.clip_of(a).map(|c| format!("{a}={}{}", c.clip, if rustpg_engine::model::has_hit(a) { format!(" (hit {:.2})", c.hit_point()) } else { String::new() })))
            .collect();
        if !more.is_empty() {
            out.push(format!("sneaking and weapon animations: {}", more.join(", ")));
        }
        out.extend(self.clip_lines(&d.id));
        out.extend(self.kit_line(&d.id));
        out.extend(d.part.iter().flat_map(|p| &p.fitted).map(|f| format!("{} (upsert_def model `part.fitted`)", f.said())));
        let built = self.build_changed(&d.id);
        if !built.is_empty() {
            out.push(format!("its build, bones made wider or narrower across, 1 = as built (upsert_def model `bone_scales`): {}", built.iter().map(crate::proportions::said).collect::<Vec<_>>().join("; ")));
        }
        let at = (p.clip.is_some() || p.at.is_some()).then(|| (p.clip.as_deref(), p.at.unwrap_or(0.0)));
        if p.bones.unwrap_or(false) || at.is_some() {
            out.extend(self.bone_lines(&d.id, at)?);
        }
        match &d.rig {
            Some(r) => out.push(format!("rig template: {} (turned {} deg, {} joint(s) moved: fit_rig)", r.template, r.turn, r.joints.len())),
            None if !i.rigged => out.push("no skeleton of its own: give it a rig template with fit_rig (rig_quadruped, rig_bird, rig_flyer, rig_blob, rig_floating)".into()),
            None => {}
        }
        if let Some((w, h)) = i.emissive {
            out.push(format!("glows: an emissive texture of {w} x {h} px (its colours are added after the light: they keep in the dark and in shade)"));
        }
        if let Some(t) = self.assets.models.texture_image(&d.id) {
            let mut n: BTreeMap<[u8; 3], u32> = BTreeMap::new();
            for px in t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0) {
                *n.entry([px[0], px[1], px[2]]).or_default() += 1;
            }
            let mut list: Vec<_> = n.into_iter().collect();
            list.sort_by_key(|x| std::cmp::Reverse(x.1));
            out.push(format!("texture colours ({}), most used first, with where they are on the model (0 = feet, 1 = top):", list.len()));
            let at = self.assets.models.texture_heights(&d.id);
            for (c, k) in list {
                let feature = d.features.iter().find(|f| f.shades.contains(&c)).map_or(String::new(), |f| format!("  feature {}", f.name));
                let place = at.get(&c).map_or(String::new(), |(h, _)| format!("  at {h:.2}"));
                out.push(format!("[{}, {}, {}] #{:02x}{:02x}{:02x}  {k} px{place}{feature}", c[0], c[1], c[2], c[0], c[1], c[2]));
            }
        }
        text(out.join("\n"))
    }

    pub(crate) fn mcp_fit_rig(&mut self, p: FitRigParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let joints = p.joints.map(|j| j.into_iter().map(|j| rustpg_engine::defs::JointNudge { joint: j.joint, offset: j.offset }).collect());
        let msg = self.fit_rig(&p.model, p.template.as_deref(), p.turn, joints)?;
        self.watch_resnapshot();
        text(msg)
    }

    pub(crate) fn mcp_share_clips(&mut self, p: ShareClipsParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let msg = self.share_clips(&p.model, &p.from, &p.anims, p.replace)?;
        self.watch_resnapshot();
        text(msg)
    }

    pub(crate) fn mcp_compact_models(&mut self, p: CompactModelsParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        self.mcp_writable()?;
        let msg = self.compact_model_files(p.files.as_deref())?;
        self.watch_resnapshot();
        text(msg)
    }

    pub(crate) fn mcp_texture_colors(&mut self, p: TextureColorsParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let d = self.project.db.texture(&p.texture).ok_or_else(|| format!("\"{}\" is not a texture.{}", p.texture, suggestions(&p.texture, self.project.db.textures.iter().map(|t| t.id.as_str()))))?.clone();
        let image = self.assets.sheets.get(&d.id).and_then(|s| s.image.as_ref()).ok_or("its image isn't loaded")?;
        let mut info: BTreeMap<[u8; 3], u32> = BTreeMap::new();
        for px in image.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0) {
            *info.entry([px[0], px[1], px[2]]).or_default() += 1;
        }
        let mut list: Vec<_> = info.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut out = vec![format!("{} colours in {} ({:?}); most used first.", list.len(), d.image, d.kind)];
        for (c, n) in list.iter().take(160) {
            out.push(format!("[{}, {}, {}] #{:02x}{:02x}{:02x}  {n} px", c[0], c[1], c[2], c[0], c[1], c[2]));
        }
        if list.len() > 160 {
            out.push(format!("… and {} rarer colours", list.len() - 160));
        }
        text(out.join("\n"))
    }

    pub(crate) fn mcp_def_template(&mut self, p: DefTemplateParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let kind = parse_def_kind(&p.kind)?;
        let id = p.id.unwrap_or_else(|| format!("new_{}", kind.name()));
        let (v, notes) = template(kind, &id, &self.project.db);
        // (What each field is: the editor's field schema, as its forms show it; then how the
        // fields work together.)
        let fields = crate::schema::of_kind(kind).map(|n| crate::schema::describe(n, 2)).unwrap_or_default();
        text(format!("{} template (upsert_def takes this shape; fields you leave out keep these defaults only where the engine has defaults, so send the whole object):\n{}\n\nFields (the field schema; the fields tool tells more of one):\n{fields}\nHow they work together: {notes}", kind.name(), json_str(&v)))
    }

    /// The `fields` tool: the fields of a kind of definition, a placed entity, a zone, a map's
    /// settings, a trigger or the game's settings, from the field schema (the forms' labels,
    /// what each holds with its unit, the ids it names, its help, its default); with `pointer`
    /// those inside one field.
    pub(crate) fn mcp_fields(&mut self, p: FieldsParams) -> Result<Reply, String> {
        let (what, node) = match p.of.trim().to_lowercase().as_str() {
            "entity" | "entities" | "placed" => ("a placed entity".to_string(), crate::schema::entity()),
            "zone" | "zones" => ("a zone".to_string(), crate::schema::zone()),
            "settings" | "project" | "config" => ("the game's settings".to_string(), crate::schema::project()),
            "map" | "map_settings" => ("a map's settings".to_string(), crate::schema::map_settings()),
            "trigger" | "triggers" => ("a trigger".to_string(), crate::schema::trigger()),
            other => {
                let kind = parse_def_kind(other).map_err(|e| format!("{e}; or entity, zone, settings, map_settings, trigger"))?;
                (crate::schema::a_word(kind.name()), crate::schema::of_kind(kind).ok_or_else(|| format!("{} has no field schema", kind.name()))?)
            }
        };
        let pointer = p.pointer.unwrap_or_default();
        let at = if pointer.is_empty() { node } else { node.at(&pointer).ok_or_else(|| format!("{what} has no field {pointer}"))? };
        let depth = p.depth.unwrap_or(2).clamp(1, 4);
        let listed = crate::schema::describe(at, depth);
        let listed = if listed.is_empty() { format!("- {}", crate::schema::holds(at, "", pointer.rsplit('/').next().unwrap_or(""))) } else { listed };
        let place = if pointer.is_empty() { String::new() } else { format!(" at {pointer}") };
        text(format!("The fields of {what}{place} (key (label): what it holds; what it is for; its default):\n{listed}"))
    }

    /// Ids a definition refers to that don't exist, and files it needs that are missing.
    fn validate_def(&self, db: &Database, kind: RefKind, id: &str) -> Result<Vec<String>, String> {
        let mut warnings = Vec::new();
        if library::KINDS.contains(&kind) {
            let rk = kind;
            for dep in library::deps(db, &(rk, id.to_string())) {
                if !library::exists(db, &dep) {
                    return Err(format!("it refers to {} \"{}\", which doesn't exist.{}", library::kind_label(dep.0), dep.1, suggestions(&dep.1, self.mcp_ids_of(dep.0).iter().map(String::as_str))));
                }
            }
        }
        let file = match kind {
            RefKind::Material => db.material(id).map(|d| d.texture.clone()),
            RefKind::Texture => db.texture(id).map(|d| d.image.clone()),
            RefKind::Sound => db.sound(id).map(|d| d.file.clone()),
            _ => None,
        };
        // (A material's second texture, detail picture and chasm wall picture too.)
        let extras = db.material(id).filter(|_| kind == RefKind::Material).map(|m| [m.second_texture.clone(), m.detail.clone(), m.wall_texture.clone()]).unwrap_or_default();
        if let Some(f) = extras.into_iter().find(|f| !f.is_empty() && !self.project.root.join(f).is_file()) {
            return Err(format!("the file {f} doesn't exist under the project; put the image there first (write_asset)"));
        }
        if let Some(f) = file {
            if !self.project.root.join(&f).is_file() {
                return Err(format!("the file {f} doesn't exist under the project; put the image / sound there first (or pick one from the library: library_list)"));
            }
        }
        let (owner, triggers): (TriggerOwner, Vec<Trigger>) = match kind {
            RefKind::Item => (TriggerOwner::ItemUse, db.item(id).map(|d| d.on_use.clone()).unwrap_or_default()),
            RefKind::Prop => (TriggerOwner::Prop, db.prop(id).map(|d| d.triggers.clone()).unwrap_or_default()),
            RefKind::Character => (TriggerOwner::Character, db.character(id).map(|d| d.triggers.clone()).unwrap_or_default()),
            RefKind::Achievement => (TriggerOwner::Map, db.achievement(id).map(|d| vec![Trigger { on: TriggerOn::MapEnter, conditions: d.conditions.clone(), actions: vec![], once: false }]).unwrap_or_default()),
            _ => (TriggerOwner::Map, vec![]),
        };
        warnings.extend(self.mcp_check_triggers(owner, &triggers)?);
        match kind {
            RefKind::Quest => {
                if db.quest(id).is_some_and(|q| q.stages.is_empty()) {
                    warnings.push("the quest has no stages: the journal shows nothing while it is active".into());
                }
            }
            RefKind::Recipe => {
                if let Some(r) = db.recipe(id) {
                    if db.item(&r.result).is_none() {
                        return Err(format!("result \"{}\" is not an item", r.result));
                    }
                    if !r.station.is_empty() && db.prop(&r.station).is_none() {
                        return Err(format!("station \"{}\" is not a prop", r.station));
                    }
                }
            }
            _ => {}
        }
        Ok(warnings)
    }

    pub(crate) fn mcp_upsert_def(&mut self, p: UpsertDefParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let kind = parse_def_kind(&p.kind)?;
        let unknown = schema::of_kind(kind).map(|n| unknownfields::warnings(n, &p.def)).unwrap_or_default();
        let mut copy = self.project.db.clone();
        let db = &mut copy;
        let (id, replaced) = on_defs!(db, kind, upsert(p.def, p.merge.unwrap_or(false)))?;
        let warnings = self.validate_def(db, kind, &id)?;
        self.project.db = copy;
        self.project.db.reindex();
        self.defs_dirty = true;
        self.def_changed(kind, &id, true);
        let mut msg = format!("{} {} \"{id}\".", if replaced { "Replaced" } else { "Created" }, kind.name());
        for w in warnings {
            msg += &format!("\nWarning: {w}");
        }
        self.mcp_after_write(msg + unknown.as_str())
    }

    /// `edit_world_map`: the world map document's changes (`worldedit.rs`), in order, each a step.
    pub(crate) fn mcp_edit_world_map(&mut self, p: EditWorldMapParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let w = p.world.as_str();
        self.world_def(w)?;
        let mut said = Vec::new();
        for (k, c) in p.changes.into_iter().enumerate() {
            let mut unknown = String::new();
            let need = |v: Option<String>, what: &str| v.filter(|s| !s.is_empty()).ok_or_else(|| format!("change {}: {} needs `{what}`", k + 1, c.what));
            let xy = || c.x.zip(c.y).ok_or_else(|| format!("change {}: {} needs `x` and `y`", k + 1, c.what));
            let point = || c.point.and_then(|n| n.checked_sub(1)).ok_or_else(|| format!("change {}: {} needs `point` (counted from 1)", k + 1, c.what));
            let done = match c.what.as_str() {
                "place_add" => xy().and_then(|(x, y)| self.world_place_add(w, x, y, c.name.as_deref().unwrap_or(""))),
                "place_move" => need(c.place.clone(), "place").and_then(|pl| xy().and_then(|(x, y)| self.world_place_move(w, &pl, x, y))),
                "place_remove" => need(c.place.clone(), "place").and_then(|pl| self.world_place_remove(w, &pl)),
                "place_rename" => need(c.place.clone(), "place").and_then(|pl| need(c.new_id.clone(), "new_id").and_then(|n| self.world_place_rename(w, &pl, &n))),
                "route_add" => need(c.from.clone(), "from").and_then(|f| {
                    let points: Vec<rustpg_engine::worldmaps::Point> = c.points.clone().unwrap_or_default().into_iter().map(|[x, y]| rustpg_engine::worldmaps::Point { x, y }).collect();
                    need(c.to.clone(), "to").and_then(|t| self.world_route_add(w, &f, &t, &points))
                }),
                "route_remove" => need(c.route.clone(), "route").and_then(|r| self.world_route_remove(w, &r)),
                "route_rename" => need(c.route.clone(), "route").and_then(|r| need(c.new_id.clone(), "new_id").and_then(|n| self.world_route_rename(w, &r, &n))),
                "point_add" => need(c.route.clone(), "route").and_then(|r| xy().and_then(|(x, y)| self.world_point_add(w, &r, x, y, c.point.and_then(|n| n.checked_sub(1))))),
                "point_move" => need(c.route.clone(), "route").and_then(|r| point().and_then(|n| xy().and_then(|(x, y)| self.world_point_move(w, &r, n, x, y)))),
                "point_remove" => need(c.route.clone(), "route").and_then(|r| point().and_then(|n| self.world_point_remove(w, &r, n))),
                "set" => {
                    let thing = match (&c.place, &c.route) {
                        (Some(pl), _) => format!("place:{pl}"),
                        (None, Some(r)) => format!("route:{r}"),
                        _ => return Err(format!("change {}: set needs `place` or `route`", k + 1)),
                    };
                    let pointer = need(c.pointer.clone(), "pointer")?;
                    let value = c.value.clone().unwrap_or(Value::Null);
                    if let Some(n) = schema::of_kind(RefKind::WorldMap) {
                        let list = if c.place.is_some() { "places" } else { "routes" };
                        unknown = unknownfields::warnings(n, &unknownfields::at_pointer(&format!("/{list}/0{pointer}"), value.clone()));
                    }
                    crate::worldedit::set(self, &[w.to_string(), thing, pointer, value.to_string()])
                }
                other => Err(format!("change {}: no change \"{other}\" (place_add, place_move, place_remove, place_rename, route_add, route_remove, route_rename, point_add, point_move, point_remove, set)", k + 1)),
            };
            self.history_frame(None);
            match done {
                Ok(s) => said.push(s + unknown.as_str()),
                Err(e) => {
                    said.push(format!("Stopped at change {}: {e}{unknown}", k + 1));
                    break;
                }
            }
        }
        self.mcp_after_write(said.join("\n"))
    }

    /// A definition was replaced: what is built from it follows. `art`: pictures and sounds are
    /// read again at once for the kinds that name files (a form typing a path waits for
    /// *Reload art* instead).
    pub fn def_changed(&mut self, kind: RefKind, id: &str, art: bool) {
        if self.gpu == crate::Gpu::No {
            return;
        }
        if art && matches!(kind, RefKind::Material | RefKind::Texture | RefKind::Sound) {
            self.reload_assets();
        }
        // A building: its model is built again.
        if kind == RefKind::Prop {
            if let Some(d) = self.project.db.prop(id).cloned() {
                self.assets.rebuild_building(&d, &self.project.db);
            }
        }
        // A model: the loaded one takes the new definition; a new model or other files are read.
        if kind == RefKind::Model {
            let Some(d) = self.project.db.model(id).cloned() else { return };
            let cloth = self.other_cloth(&d);
            if !self.assets.models.set_def(&d) && (art || cloth) {
                self.reload_assets();
            }
        }
    }

    /// A definition as JSON (how forms and agents see it).
    pub fn def_value(&self, kind: RefKind, id: &str) -> Option<Value> {
        use rustpg_engine::defs::Def;
        let db = &self.project.db;
        rustpg_engine::with_def_kind!(kind, |T| T::list(db).iter().find(|d| d.id() == id).and_then(|d| serde_json::to_value(d).ok()), else => None)
    }

    /// Replaces definition `id` with `value` (its JSON form; the id itself changes only by a
    /// rename). Nothing changes when the value isn't a valid definition: the error says why.
    pub fn set_def_value(&mut self, kind: RefKind, id: &str, value: Value) -> Result<(), String> {
        if value.get("id").and_then(|v| v.as_str()) != Some(id) {
            return Err("the id changes with Rename, which follows it through the project".into());
        }
        let db = &mut self.project.db;
        on_defs_opt!(db, kind, upsert(value, false)).ok_or_else(|| format!("{} has no definitions", kind.name()))??;
        self.project.db.reindex();
        self.def_changed(kind, id, false);
        Ok(())
    }

    /// The name of a step that changes definition `id`: its name (else its id) and `what` was
    /// done to it ("Ridge": *Small red-roofed cottage: Ridge*; "Openings, an entry added").
    pub fn def_step_name(&self, kind: RefKind, id: &str, what: Option<&str>) -> String {
        let value = self.def_value(kind, id);
        // (Quests have a title instead.)
        let name = ["name", "title"].iter().find_map(|k| value.as_ref().and_then(|v| v.get(*k)).and_then(Value::as_str).filter(|n| !n.trim().is_empty())).unwrap_or(id);
        match what {
            Some(what) => format!("{name}: {what}"),
            None => format!("{name} changed"),
        }
    }

    /// The project's settings as data (the settings pages' forms).
    pub fn config_value(&self) -> Value {
        serde_json::to_value(&self.project.config).unwrap_or(Value::Null)
    }

    /// Replaces the project's settings with `value` (their JSON form). Nothing changes when it
    /// isn't valid settings: the error says why.
    pub fn set_config_value(&mut self, value: Value) -> Result<(), String> {
        let config: rustpg_engine::project::ProjectConfig = serde_json::from_value(value).map_err(|e| format!("the settings aren't valid: {e}"))?;
        if config != self.project.config {
            self.begin_unnamed("Change the game's settings");
            self.project.config = config;
            self.defs_dirty = true;
            self.stale = true;
        }
        Ok(())
    }

    /// Adds a fresh definition (the values a new one starts with): the project has a change to save, and the
    /// step the history finds next is named after it unless what called this gave it a name (a command's).
    pub fn new_def(&mut self, kind: RefKind, id: &str) -> Result<(), String> {
        if !crate::rename::valid_name(id) {
            return Err("ids use letters, digits, '_' and '-'".into());
        }
        if self.project.db.has(kind, id) {
            return Err(format!("{} \"{id}\" exists", kind.name()));
        }
        if !RefKind::DEFS.contains(&kind) {
            return Err(format!("a {} isn't a definition", kind.name()));
        }
        let (value, _) = template(kind, id, &self.project.db);
        let db = &mut self.project.db;
        on_defs_opt!(db, kind, upsert(value, false)).ok_or_else(|| format!("{} has no definitions", kind.name()))??;
        self.project.db.reindex();
        self.def_changed(kind, id, true);
        self.defs_step(&format!("New {} \"{id}\"", kind.label().to_lowercase()));
        Ok(())
    }

    /// The definitions were changed by a direct call: there is something to save, the pages look again, and the step the
    /// history finds next is `label` unless what called gave it a name (a command's).
    fn defs_step(&mut self, label: &str) {
        self.begin_unnamed(label);
        self.defs_dirty = true;
        self.stale = true;
        self.search_stale = true;
        self.problems.stale = true;
    }

    /// Adds a copy of definition `id` as `new_id`: a change to save and one step, as [`Workspace::new_def`].
    pub fn duplicate_def(&mut self, kind: RefKind, id: &str, new_id: &str) -> Result<(), String> {
        if !crate::rename::valid_name(new_id) {
            return Err("ids use letters, digits, '_' and '-'".into());
        }
        if self.project.db.has(kind, new_id) {
            return Err(format!("{} \"{new_id}\" exists", kind.name()));
        }
        let mut value = self.def_value(kind, id).ok_or_else(|| format!("there is no {} \"{id}\"", kind.name()))?;
        value["id"] = Value::String(new_id.to_string());
        let db = &mut self.project.db;
        on_defs_opt!(db, kind, upsert(value, false)).ok_or_else(|| format!("{} has no definitions", kind.name()))??;
        self.project.db.reindex();
        self.def_changed(kind, new_id, true);
        self.meta_copied(kind, id, new_id);
        self.defs_step(&format!("New {} \"{new_id}\" from \"{id}\"", kind.label().to_lowercase()));
        Ok(())
    }

    /// Removes definition `id`: a change to save and one step, as [`Workspace::new_def`]. Refused while something uses it,
    /// unless `force`.
    pub fn delete_def(&mut self, kind: RefKind, id: &str, force: bool) -> Result<(), String> {
        if !self.project.db.has(kind, id) {
            return Err(format!("there is no {} \"{id}\"", kind.name()));
        }
        let users = self.users_of(kind, id);
        if !users.is_empty() && !force {
            return Err(format!("{} \"{id}\" is used by {}: its Delete… button lists where and deletes it anyway (for scripts and agents: the word force)", kind.name(), users.join(", ")));
        }
        // (The step says which one it was: its name is asked for while it is there.)
        let step = self.def_step_name(kind, id, Some("deleted"));
        let db = &mut self.project.db;
        on_defs_opt!(db, kind, remove(id));
        self.project.db.reindex();
        self.gone.push((kind, id.to_string(), None));
        self.defs_step(&step);
        Ok(())
    }

    /// What a kind's fields are, a line each, as agents get them with a fresh definition: from
    /// the field schema (`schema::describe`).
    pub fn def_notes(&self, kind: RefKind) -> String {
        crate::schema::of_kind(kind).map(|n| crate::schema::describe(n, 2)).unwrap_or_default()
    }

    /// Everything that still uses a definition: other definitions, maps, scripts.
    fn users_of(&self, kind: RefKind, id: &str) -> Vec<String> {
        let mut users = Vec::new();
        if library::KINDS.contains(&kind) {
            let rk = kind;
            for (k, dep) in library::dependents(&self.project.db, &(rk, id.to_string())) {
                users.push(format!("{} {dep}", library::kind_label(k)));
            }
        }
        for m in &self.maps {
            let Ok(map) = self.mcp_load_map(m) else { continue };
            let mut n = 0;
            match kind {
                RefKind::Item | RefKind::Prop | RefKind::Character => {
                    let ek = match kind {
                        RefKind::Item => EntityKind::Item,
                        RefKind::Prop => EntityKind::Prop,
                        _ => EntityKind::Character,
                    };
                    n += map.entities.iter().filter(|e| e.kind == ek && e.def == id).count();
                    if kind == RefKind::Prop {
                        // (Decorations of it count too.)
                        n += map.decor.iter().filter(|d| map.decor_defs.get(d.def as usize).is_some_and(|p| p == id)).count();
                    }
                    if kind == RefKind::Character {
                        n += map.zones.iter().filter(|z| matches!(&z.kind, rustpg_engine::map::ZoneKind::Spawner { character, .. } if character == id)).count();
                        n += map.zones.iter().filter(|z| matches!(&z.kind, rustpg_engine::map::ZoneKind::Encounter { monsters, .. } if monsters.iter().any(|m| m.character == id))).count();
                    }
                }
                RefKind::Material => n += map.materials.iter().filter(|t| *t == id).count(),
                RefKind::Sound => n += (map.music == id) as usize,
                _ => {}
            }
            // Triggers naming the id (quests, items given, sounds played, ...).
            let needle = format!("\"{id}\"");
            let trig = serde_json::to_string(&(&map.triggers, map.zones.iter().map(|z| &z.triggers).collect::<Vec<_>>(), map.entities.iter().map(|e| &e.triggers).collect::<Vec<_>>())).unwrap_or_default();
            n += trig.matches(&needle).count();
            if n > 0 {
                users.push(format!("map {m} ({n} places)"));
            }
        }
        let id_kind = match kind {
            RefKind::Item => Some(rustpg_engine::script_refs::IdKind::Item),
            RefKind::Sound => Some(rustpg_engine::script_refs::IdKind::Sound),
            RefKind::Quest => Some(rustpg_engine::script_refs::IdKind::Quest),
            RefKind::Skill => Some(rustpg_engine::script_refs::IdKind::Skill),
            RefKind::Spell => Some(rustpg_engine::script_refs::IdKind::Spell),
            RefKind::Texture => Some(rustpg_engine::script_refs::IdKind::Texture),
            RefKind::Character => Some(rustpg_engine::script_refs::IdKind::Character),
            RefKind::Recipe => Some(rustpg_engine::script_refs::IdKind::Recipe),
            RefKind::Achievement => Some(rustpg_engine::script_refs::IdKind::Achievement),
            RefKind::Prop => Some(rustpg_engine::script_refs::IdKind::Prop),
            RefKind::CommonEvent => Some(rustpg_engine::script_refs::IdKind::CommonEvent),
            RefKind::Class => Some(rustpg_engine::script_refs::IdKind::Class),
            RefKind::Disease => Some(rustpg_engine::script_refs::IdKind::Disease),
            RefKind::WorldMap => Some(rustpg_engine::script_refs::IdKind::WorldMap),
            RefKind::Vehicle => Some(rustpg_engine::script_refs::IdKind::Vehicle),
            RefKind::Feat => Some(rustpg_engine::script_refs::IdKind::Feat),
            RefKind::God => Some(rustpg_engine::script_refs::IdKind::God),
            _ => None,
        };
        if let Some(ik) = id_kind {
            for f in self.mcp_script_files() {
                let Ok(src) = std::fs::read_to_string(&f) else { continue };
                let lines: Vec<String> = rustpg_engine::script_refs::id_refs(&src).into_iter().filter(|(a, k)| *k == ik && a.value == id).map(|(a, _)| a.line.to_string()).collect();
                if !lines.is_empty() {
                    users.push(format!("script {}:{}", f.file_name().unwrap_or_default().to_string_lossy(), lines.join(",")));
                }
            }
        }
        if kind == RefKind::Character && self.project.config.player == id {
            users.push("the project's player character".into());
        }
        users
    }

    pub(crate) fn mcp_find_usages(&mut self, p: DefParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let kind = if matches!(p.kind.as_str(), "map" | "maps") { RefKind::Map } else { parse_def_kind(&p.kind)? };
        let known = if kind == RefKind::Map { self.maps.clone() } else { self.def_ids(kind) };
        if !known.contains(&p.id) {
            return Err(format!("no {} \"{}\".{}", kind.name(), p.id, suggestions(&p.id, known.iter().map(String::as_str))));
        }
        let list = self.find_usages(kind, &p.id);
        if list.is_empty() {
            return text(format!("{} \"{}\" isn't used anywhere.", kind.name(), p.id));
        }
        let lines: Vec<String> = list.iter().map(|e| format!("- {} {}: {} [{}]", e.what.name(), e.label, e.detail, e.target.describe())).collect();
        text(format!("{} usage(s) of {} \"{}\":\n{}", list.len(), kind.name(), p.id, lines.join("\n")))
    }

    pub(crate) fn mcp_delete_def(&mut self, p: DeleteDefParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let kind = parse_def_kind(&p.kind)?;
        if !self.def_ids(kind).contains(&p.id) {
            return Err(format!("no {} \"{}\".{}", kind.name(), p.id, suggestions(&p.id, self.def_ids(kind).iter().map(String::as_str))));
        }
        let users = self.users_of(kind, &p.id);
        if !users.is_empty() && !p.force.unwrap_or(false) {
            return Err(format!("{} \"{}\" is still used by: {}. Change those first, or delete with force: true.", kind.name(), p.id, users.join("; ")));
        }
        let db = &mut self.project.db;
        on_defs!(db, kind, remove(&p.id));
        self.project.db.reindex();
        self.defs_dirty = true;
        if matches!(kind, RefKind::Material | RefKind::Texture | RefKind::Sound) {
            self.reload_assets();
        }
        self.mcp_after_write(format!("Deleted {} \"{}\"{}. Its image / sound files were kept.", kind.name(), p.id, if users.is_empty() { String::new() } else { format!(" although it was used by: {}", users.join("; ")) }))
    }

    pub(crate) fn mcp_events_reference(&mut self, p: EventsRefParams) -> Result<Reply, String> {
        let what = p.what.unwrap_or_default().to_lowercase();
        let all = what.is_empty();
        let mut out = String::from("Triggers are {\"on\": EVENT, \"conditions\": [{\"cond\": COND, \"negate\": false}], \"actions\": [ACTION], \"once\": false}. Texts may use {player}, {sir|madam} and {var}.\n");
        if all || what.starts_with("event") {
            out += "\nEVENTS per owner (set_triggers owner -> allowed \"on\" values):\n";
            for (name, owner) in [("map", TriggerOwner::Map), ("zone", TriggerOwner::Zone), ("character (entity or def)", TriggerOwner::Character), ("prop (entity or def)", TriggerOwner::Prop), ("item pickup (entity)", TriggerOwner::Pickup), ("item def (on use)", TriggerOwner::ItemUse)] {
                let ts: Vec<String> = owner.templates().iter().map(|t| format!("{} = {}", t.label(), serde_json::to_string(t).unwrap_or_default())).collect();
                out += &format!("  {name}: {}\n", ts.join("; "));
            }
        }
        if all || what.starts_with("cond") {
            out += "\nCONDITIONS (label = JSON with example values):\n";
            for c in Cond::templates() {
                out += &format!("  {} = {}\n", c.label(), serde_json::to_string(&c).unwrap_or_default());
            }
        }
        if all || what.starts_with("action") {
            out += "\nACTIONS (label = JSON with example values; ops: Quest op Start|Advance|SetStage|Complete|Fail; VarOp Set|Add):\n";
            for a in Action::templates() {
                out += &format!("  {} = {}\n", a.label(), serde_json::to_string(&a).unwrap_or_default());
            }
        }
        text(out)
    }

    // ------------------------------------------------------------ scripts

    fn script_path(&self, file: &str) -> Result<PathBuf, String> {
        let f = file.trim();
        let f = if f.ends_with(".rhai") { f.to_string() } else { format!("{f}.rhai") };
        if f.is_empty() || f.contains(['/', '\\']) || f.starts_with('.') {
            return Err("file must be a plain name like main.rhai (in scripts/)".into());
        }
        Ok(self.project.scripts_dir().join(f))
    }

    pub(crate) fn mcp_list_scripts(&mut self) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let mut out = Vec::new();
        for f in self.mcp_script_files() {
            let src = std::fs::read_to_string(&f).unwrap_or_default();
            let fns: Vec<String> = rustpg_engine::script_refs::functions(&src).iter().map(|f| format!("{}({})", f.name, f.params.join(", "))).collect();
            out.push(format!("{} ({} lines): {}", f.file_name().unwrap_or_default().to_string_lossy(), src.lines().count(), if fns.is_empty() { "no functions".to_string() } else { fns.join(", ") }));
        }
        if out.is_empty() {
            out.push("no scripts yet (write_script creates scripts/<name>.rhai; functions are called by RunScript actions, Script conditions, cutscenes, spells)".into());
        }
        text(out.join("\n"))
    }

    pub(crate) fn mcp_read_script(&mut self, p: ReadScriptParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let path = self.script_path(&p.file)?;
        let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let lines: Vec<&str> = src.lines().collect();
        let from = p.from_line.unwrap_or(1).max(1);
        let to = p.to_line.unwrap_or(lines.len()).min(lines.len());
        if from > to {
            return Err(format!("the file has {} lines", lines.len()));
        }
        let body: Vec<String> = lines[from - 1..to].iter().enumerate().map(|(i, l)| format!("{:>4} {l}", from + i)).collect();
        text(format!("{} lines {from}-{to} of {}:\n{}", path.file_name().unwrap_or_default().to_string_lossy(), lines.len(), body.join("\n")))
    }

    /// Checks one script file (`None`: all): unknown ids, calls of functions that are nowhere, compile errors, duplicate functions.
    fn check_scripts_text(&self, only: Option<&PathBuf>) -> String {
        let mut out = Vec::new();
        let files = self.mcp_script_files();
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        let known = self.known_functions();
        for f in &files {
            let Ok(src) = std::fs::read_to_string(f) else { continue };
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            for func in rustpg_engine::script_refs::functions(&src) {
                if let Some(other) = seen.insert(func.name.clone(), name.clone()) {
                    if other != name || only.is_none_or(|o| o == f) {
                        out.push(format!("{name}: function {} is also defined in {other}", func.name));
                    }
                }
            }
            if only.is_some_and(|o| o != f) {
                continue;
            }
            for issue in rustpg_engine::script_refs::check_script(&src, &self.project.db, &self.refs.maps, &self.refs.spawns).into_iter().chain(rustpg_engine::script_refs::unknown_calls(&src, &known)) {
                out.push(format!("{name}:{}: {}{}", issue.line, if issue.warning { "warning: " } else { "" }, issue.message));
            }
        }
        let mut host = rustpg_engine::script::ScriptHost::new();
        host.load_dir(&self.project.scripts_dir());
        for e in &host.errors {
            out.push(format!("compile: {e}"));
        }
        if out.is_empty() {
            format!("Scripts OK: {} file(s), {} functions.", files.len(), host.function_names().len())
        } else {
            format!("Script problems:\n{}", out.join("\n"))
        }
    }

    pub(crate) fn mcp_write_script(&mut self, p: WriteScriptParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let path = self.script_path(&p.file)?;
        let open = self.db.script_file.as_ref() == Some(&path);
        if open && self.db.script_dirty && !p.force.unwrap_or(false) {
            return Err(format!("{} is open in the editor with unsaved edits; ask the person to save, or write with force: true to overwrite them", p.file));
        }
        std::fs::create_dir_all(self.project.scripts_dir()).map_err(|e| e.to_string())?;
        let existed = path.exists();
        crate::files::write_file(&path, &p.text).map_err(|e| format!("writing {}: {e}", path.display()))?;
        if open {
            self.db.script_text = p.text.clone();
            self.db.script_saved = p.text.clone();
            self.db.script_dirty = false;
        }
        self.refresh_refs();
        self.problems.stale = true;
        self.watch_resnapshot();
        let check = self.check_scripts_text(Some(&path));
        text(format!("{} {} ({} lines).\n{check}", if existed { "Wrote" } else { "Created" }, path.file_name().unwrap_or_default().to_string_lossy(), p.text.lines().count()))
    }

    pub(crate) fn mcp_problems(&mut self, p: ProblemsParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let severity = match p.severity.as_deref() {
            Some(s) => Some(crate::problems::Severity::parse(s).ok_or_else(|| format!("unknown severity \"{s}\": use \"error\" or \"warning\""))?),
            None => None,
        };
        let area = match p.area.as_deref() {
            Some(a) => Some(crate::problems::Area::parse(a).ok_or_else(|| format!("unknown area \"{a}\": use project, definitions, maps, scripts or translations"))?),
            None => None,
        };
        self.refresh_problems();
        let models = if p.models == Some(true) { format!("\n\n{}", self.check_models()) } else { String::new() };
        let list: Vec<String> = self.problems.list.iter().filter(|x| severity.is_none_or(|s| s == x.severity) && area.is_none_or(|a| a == x.area)).map(|x| format!("- {} [{}]", x.line(), x.target.describe())).collect();
        let (errors, warnings) = self.problems.counts();
        if list.is_empty() {
            return text(format!("No problems found{} ({errors} error(s), {warnings} warning(s) in the whole project).{models}", if severity.is_some() || area.is_some() { " with these filters" } else { "" }));
        }
        text(format!("{} problem(s) ({errors} error(s), {warnings} warning(s) in the whole project):\n{}{models}", list.len(), list.join("\n")))
    }

    pub(crate) fn mcp_check_script(&mut self, p: CheckScriptParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let only = match &p.file {
            Some(f) => Some(self.script_path(f)?),
            None => None,
        };
        text(self.check_scripts_text(only.as_ref()))
    }

    pub(crate) fn mcp_scripting_api(&mut self, p: FilterParams) -> Result<Reply, String> {
        let f = p.filter.unwrap_or_default().to_lowercase();
        let mut out = Vec::new();
        for api in rustpg_engine::script_api::API {
            let mark = match (api.deprecated, api.since) {
                (Some(instead), _) => format!(" [DEPRECATED: use {instead}]"),
                (None, "") => String::new(),
                (None, v) => format!(" [since {v}]"),
            };
            let line = format!("{}({}){mark} — {}", api.name, api.params.iter().map(|(n, k)| format!("{n}: {k:?}")).collect::<Vec<_>>().join(", "), api.doc);
            if f.is_empty() || line.to_lowercase().contains(&f) {
                out.push(line);
            }
        }
        let mut s = format!("Script API {} — engine functions ({}; parameter kinds say what the string is: Item, Map, Spawn, Sound, Quest, Target = \"self\" | \"player\" | an entity name):\n{}", rustpg_engine::script_api::API_VERSION, out.len(), out.join("\n"));
        if self.project_open {
            let own: Vec<&String> = self.refs.functions.iter().filter(|n| f.is_empty() || n.to_lowercase().contains(&f)).collect();
            if !own.is_empty() {
                s += &format!("\n\nThe project's own functions: {}", own.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "));
            }
        }
        s += "\nFull reference with examples: resource rustpg://docs/scripting.";
        text(s)
    }

    // ------------------------------------------------------------ languages

    pub(crate) fn mcp_translation_template(&mut self, p: LangParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let msg = self.export_translation(&p.code)?;
        self.watch_resnapshot();
        text(format!("{msg} (read_translation / write_translation work on it)"))
    }

    pub(crate) fn mcp_read_translation(&mut self, p: ReadTranslationParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let code = p.code.trim().to_lowercase();
        let Some(file) = rustpg_engine::lang::load_file(&self.project.root, &code) else { return Err(format!("no lang/{code}.ron (translation_template creates it)")) };
        let missing_only = p.missing_only.unwrap_or(false);
        let rows: Vec<String> = file.texts.iter().filter(|(_, v)| !missing_only || v.is_empty()).map(|(k, v)| format!("{} => {}", serde_json::to_string(k).unwrap_or_default(), serde_json::to_string(v).unwrap_or_default())).collect();
        let open = file.texts.values().filter(|v| v.is_empty()).count();
        text(format!("lang/{code}.ron \"{}\": {} texts, {open} untranslated, {} runtime texts\n{}", file.name, file.texts.len(), file.ui.len(), page(rows, p.offset.unwrap_or(0))))
    }

    pub(crate) fn mcp_write_translation(&mut self, p: WriteTranslationParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let code = p.code.trim().to_lowercase();
        if code.len() < 2 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(format!("\"{code}\" is not a language code (like de, fr, pt-br)"));
        }
        if code == self.project.config.language {
            return Err(format!("{code} is the game's own language"));
        }
        // The template over the current project (saved first): texts written since the file was
        // made become keys, existing translations are kept.
        self.save_all()?;
        let existing = rustpg_engine::lang::load_file(&self.project.root, &code);
        let (mut file, _) = rustpg_engine::lang::template(&self.project, &code, existing);
        let mut unknown = Vec::new();
        for (k, v) in &p.texts {
            if file.texts.contains_key(k) {
                file.texts.insert(k.clone(), v.clone());
            } else {
                unknown.push(k.clone());
            }
        }
        if let Some(ui) = &p.ui {
            for (k, v) in ui {
                file.ui.insert(k.clone(), v.clone());
            }
        }
        if let Some(n) = &p.name {
            file.name = n.clone();
        }
        if !self.project.config.languages.contains(&code) {
            self.project.config.languages.push(code.clone());
            self.defs_dirty = true;
        }
        let path = self.project.root.join("lang").join(format!("{code}.ron"));
        rustpg_engine::project::write_ron(&path, &file).map_err(|e| format!("{e:#}"))?;
        let open = file.texts.values().filter(|v| v.is_empty()).count();
        let mut msg = format!("lang/{code}.ron written: {} texts, {open} still untranslated.", file.texts.len());
        if !unknown.is_empty() {
            msg += &format!("\nWarning: {} key(s) are not texts of the game and were skipped (keys must be the original texts exactly; read_translation lists them): {}", unknown.len(), unknown.iter().take(5).map(|k| serde_json::to_string(k).unwrap_or_default()).collect::<Vec<_>>().join(", "));
        }
        self.mcp_after_write(msg)
    }

    // ------------------------------------------------------------ asset library

    fn lib_name(db: &Database, a: &AssetRef) -> String {
        match a.0 {
            RefKind::Item => db.item(&a.1).map(|d| d.name.clone()),
            RefKind::Prop => db.prop(&a.1).map(|d| d.name.clone()),
            RefKind::Character => db.character(&a.1).map(|d| d.name.clone()),
            RefKind::Structure => db.structure(&a.1).map(|d| d.name.clone()),
            RefKind::Skill => Some(rustpg_engine::srd::abilities::proficiency_name(&a.1)),
            RefKind::Spell => db.spell(&a.1).map(|d| d.name.clone()),
            _ => None,
        }
        .unwrap_or_default()
    }

    pub(crate) fn mcp_library_list(&mut self, p: LibraryListParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        self.lib.ensure_loaded();
        if self.lib.lib.is_none() {
            return Err(self.lib.error.clone().unwrap_or_else(|| "the asset library is not available".into()));
        }
        let kind = match &p.kind {
            Some(k) => Some(parse_ref_kind(k)?),
            None => None,
        };
        let f = p.filter.clone().unwrap_or_default().to_lowercase();
        let (list, q) = self.mcp_library_query(kind, p.filter.as_deref(), p.filters.as_ref(), p.only_new.unwrap_or(false))?;
        let Some(lib) = &self.lib.lib else { return Err("the asset library is not available".into()) };
        // (The kind's own filters first, with the values its assets have.)
        let mut head = String::new();
        if let Some(k) = kind {
            for o in crate::libfilter::offers(&list, k) {
                let values: Vec<String> = o.values.iter().map(|v| if v.label.eq_ignore_ascii_case(&v.raw) { format!("{} ({})", v.raw, v.count) } else { format!("{} = {} ({})", v.raw, v.label, v.count) }).collect();
                head += &format!("filter {} ({}): {}\n", o.key, o.label, values.join(", "));
            }
        }
        let mut rows = Vec::new();
        for la in q.rows(&list, &self.project.db) {
            let a: AssetRef = (la.kind, la.id.clone());
            let name = Self::lib_name(&lib.db, &a);
            let mut deps: Vec<String> = library::deps(&lib.db, &a).iter().map(|d| format!("{} {}", library::kind_label(d.0), d.1)).collect();
            deps.sort();
            deps.dedup();
            rows.push(format!(
                "{} {}{}{}{}",
                library::kind_label(a.0),
                a.1,
                if name.is_empty() { String::new() } else { format!(" \"{name}\"") },
                if deps.is_empty() { String::new() } else { format!(" needs [{}]", deps.join(", ")) },
                if library::exists(&self.project.db, &a) { " (in the project)" } else { "" }
            ));
        }
        let total = rows.len();
        let filtered = if q.facets.is_empty() { String::new() } else { format!(" with {}", q.facets_said()) };
        text(format!("{head}{total} library assets{}{filtered}:\n{}", if f.is_empty() { String::new() } else { format!(" matching \"{f}\"") }, page(rows, p.offset.unwrap_or(0))))
    }

    /// The library's assets and what of them is picked by a kind, words and the kind's own
    /// filters (`libfilter`), as the Library tab picks them.
    fn mcp_library_query(&mut self, kind: Option<RefKind>, search: Option<&str>, filters: Option<&std::collections::BTreeMap<String, String>>, only_new: bool) -> Result<(Vec<crate::library::LibAsset>, crate::libfilter::LibQuery), String> {
        let list = self.library_assets();
        let mut q = crate::libfilter::LibQuery { search: search.unwrap_or_default().to_string(), only_new, ..Default::default() };
        q.set_kind(kind);
        for (key, value) in filters.into_iter().flatten() {
            q.set_facet(&list, key, value)?;
        }
        Ok((list, q))
    }

    pub(crate) fn mcp_library_info(&mut self, p: DefParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        self.lib.ensure_loaded();
        let Some(lib) = &self.lib.lib else { return Err(self.lib.error.clone().unwrap_or_else(|| "the asset library is not available".into())) };
        let rk = parse_ref_kind(&p.kind)?;
        let a: AssetRef = (rk, p.id.clone());
        if !library::exists(&lib.db, &a) {
            let ids: Vec<String> = library::all_assets(&lib.db).into_iter().filter(|x| x.0 == rk).map(|x| x.1).collect();
            return Err(format!("the library has no {} \"{}\".{}", library::kind_label(rk), p.id, suggestions(&p.id, ids.iter().map(String::as_str))));
        }
        let kind = parse_def_kind(&p.kind)?;
        let mut copy = lib.db.clone();
        let db = &mut copy;
        let v = on_defs!(db, kind, get(&p.id)).unwrap_or(Value::Null);
        let deps: Vec<String> = library::deps(&lib.db, &a).iter().map(|d| format!("{} {}", library::kind_label(d.0), d.1)).collect();
        text(format!("library {} \"{}\" needs [{}]; in the project: {}\n{}", library::kind_label(rk), p.id, deps.join(", "), library::exists(&self.project.db, &a), json_str(&v)))
    }

    pub(crate) fn mcp_library_add(&mut self, p: LibraryAddParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        self.lib.ensure_loaded();
        let Some(lib) = &self.lib.lib else { return Err(self.lib.error.clone().unwrap_or_else(|| "the asset library is not available".into())) };
        let mut assets = Vec::new();
        for a in &p.assets {
            let rk = parse_ref_kind(&a.kind)?;
            let r: AssetRef = (rk, a.id.clone());
            if !library::exists(&lib.db, &r) {
                return Err(format!("the library has no {} \"{}\" (library_list)", library::kind_label(rk), a.id));
            }
            assets.push(r);
        }
        // (Or everything of a kind its filters pick.)
        if assets.is_empty() && (p.filters.as_ref().is_some_and(|f| !f.is_empty()) || p.filter.as_ref().is_some_and(|f| !f.trim().is_empty())) {
            let kind = parse_ref_kind(p.kind.as_deref().ok_or("filters need a kind: {\"kind\": \"spell\", \"filters\": {\"level\": \"3\"}}")?)?;
            let (list, q) = self.mcp_library_query(Some(kind), p.filter.as_deref(), p.filters.as_ref(), true)?;
            assets = q.rows(&list, &self.project.db).into_iter().map(|a| (a.kind, a.id.clone())).collect();
            if assets.is_empty() {
                return Err(format!("nothing of the library fits that the project hasn't yet (library_list {{\"kind\": \"{}\", ...}} shows what fits)", kind.name()));
            }
        }
        if assets.is_empty() {
            return Err("give at least one asset, or a kind with filters".into());
        }
        let msg = self.library_add_many(&assets)?;
        self.mcp_after_write(msg.replace(" Save the definitions to keep them.", ""))
    }

    pub(crate) fn mcp_library_send(&mut self, p: LibrarySendParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let mut assets = Vec::new();
        for a in &p.assets {
            let rk = parse_ref_kind(&a.kind)?;
            let r: AssetRef = (rk, a.id.clone());
            if !library::exists(&self.project.db, &r) {
                return Err(format!("the project has no {} \"{}\".{}", library::kind_label(rk), a.id, suggestions(&a.id, self.mcp_ids_of(rk).iter().map(String::as_str))));
            }
            assets.push(r);
        }
        if assets.is_empty() {
            return Err("give at least one asset".into());
        }
        // Unsaved definitions would be sent as they are in memory, files from disk: save first.
        self.save_all()?;
        let msg = self.project_to_library(&assets, p.replace.unwrap_or(false), p.drop_script_triggers.unwrap_or(false), p.replace_dependencies.unwrap_or(false)).map_err(|e| format!("{e:#}"))?;
        text(msg)
    }

    pub(crate) fn mcp_rename_file(&mut self, p: RenameFileParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let done = self.rename_file(&p.path, &p.to, p.force.unwrap_or(false))?;
        self.mcp_after_write(done)
    }

    pub(crate) fn mcp_delete_file(&mut self, p: DeleteFileParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let done = self.delete_file(&p.path, p.force.unwrap_or(false))?;
        self.mcp_after_write(done)
    }

    pub(crate) fn mcp_write_asset(&mut self, p: WriteAssetParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let rel = p.path.trim().replace('\\', "/");
        let lower = rel.to_lowercase();
        let image = lower.ends_with(".png");
        let font = rel.starts_with("fonts/") && (lower.ends_with(".ttf") || lower.ends_with(".otf"));
        let licence = rel.starts_with("fonts/") && lower.ends_with(".txt");
        let media = ["textures/", "sounds/", "materials/"].iter().any(|f| rel.starts_with(f)) && (image || lower.ends_with(".wav") || lower.ends_with(".ogg"));
        let model = rel.starts_with("models/") && lower.ends_with(".glb");
        let icon = rel.starts_with("icons/") && image;
        if !(media || font || licence || model || icon) || rel.split('/').any(|c| c.is_empty() || c == "." || c == "..") {
            return Err(format!("\"{rel}\": give a path under textures/, materials/ or sounds/ ending in .png, .wav or .ogg, under icons/ ending in .png (an icon: at most 64 x 64; a prop's picture under icons/props/: 256 x 256), under models/ ending in .glb, or under fonts/ ending in .ttf, .otf or .txt (a font's licence)"));
        }
        let bytes = match (&p.base64, &p.source) {
            (Some(b), None) => rustpg_engine::hash::base64_decode(b).ok_or("base64 is not valid Base64")?,
            (None, Some(src)) => std::fs::read(src).map_err(|e| format!("reading {src}: {e}"))?,
            _ => return Err("give either base64 or source".into()),
        };
        let what = if model {
            let clips = rustpg_engine::model::clip_names(&bytes).map_err(|e| format!("not a glTF binary (.glb): {e:#}"))?;
            format!("3D model file, {} clips", clips.len())
        } else if font {
            let n = rustpg_engine::fonts::Coverage::of(&bytes).ok_or("not a TTF / OTF font")?.len();
            format!("font, {n} characters")
        } else if licence {
            String::from_utf8(bytes.clone()).map_err(|_| "a licence text must be UTF-8 text")?;
            "text".to_string()
        } else if image {
            let img = rustpg_engine::imageio::Rgba::decode(&bytes).map_err(|e| format!("not a PNG image: {e:#}"))?;
            // (A prop's picture, under icons/props/, may be larger.)
            let prop = rel.starts_with(&format!("{}/{}/", rustpg_engine::icons::DIR, rustpg_engine::icons::folder(rustpg_engine::refactor::RefKind::Prop).unwrap_or("props")));
            let most = if prop { rustpg_engine::icons::PROP_MAX_SIDE } else { rustpg_engine::icons::MAX_SIDE };
            if icon && img.w.max(img.h) > most {
                return Err(format!("\"{rel}\" is {} x {} px: {} is at most {most} x {most}", img.w, img.h, if prop { "a prop's picture" } else { "an icon" }));
            }
            format!("{}x{} px image", img.w, img.h)
        } else {
            let pcm = rustpg_engine::audio::decode(&bytes).map_err(|e| format!("not a WAV / Ogg Vorbis sound: {e}"))?;
            format!("sound, {:.1} s", pcm.samples.len() as f32 / (pcm.rate.max(1) as f32 * pcm.channels.max(1) as f32))
        };
        let path = self.project.root.join(&rel);
        let existed = path.exists();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        }
        crate::files::write_file(&path, &bytes).map_err(|e| format!("writing {}: {e}", path.display()))?;
        rustpg_engine::sys::file_changed(&path);
        let db = &self.project.db;
        let users: Vec<String> = db
            .materials
            .iter()
            .filter(|d| d.files().contains(&&rel))
            .map(|d| format!("material {}", d.id))
            .chain(db.models.iter().filter(|d| d.files().any(|f| *f == rel)).map(|d| format!("model {}", d.id)))
            .chain(db.items.iter().filter(|d| d.model.as_ref().is_some_and(|m| m.file == rel)).map(|d| format!("item {}", d.id)))
            .chain(db.textures.iter().filter(|d| d.image == rel).map(|d| format!("texture {}", d.id)))
            .chain(db.sounds.iter().filter(|d| d.file == rel).map(|d| format!("sound {}", d.id)))
            .chain(db.fonts.iter().filter(|d| d.file == rel || d.license == rel).map(|d| format!("font {}", d.id)))
            .chain(rustpg_engine::icons::named(db).into_iter().filter(|(f, ..)| *f == rel).map(|(_, k, id)| format!("{} {id}", k.label().to_lowercase())))
            .collect();
        if icon {
            self.icons_written();
        }
        // A model file nothing uses yet is read when its definition arrives.
        if !(model && users.is_empty()) {
            self.reload_assets();
        }
        text(format!(
            "{} {rel} ({what}). {}",
            if existed { "Replaced" } else { "Wrote" },
            if users.is_empty() { "No definition uses it yet: add one with upsert_def (materials / sheets / sounds / fonts / models), or name it as an item's, spell's or achievement's icon, a character's portrait.".to_string() } else { format!("Used by {}; the art was reloaded.", users.join(", ")) }
        ))
    }
}
