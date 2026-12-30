//! Renaming ids: updates every reference in definitions, project config and maps.
//!
//! Strings inside Rhai scripts are not rewritten.

use crate::defs::Database;
use crate::entity::EntityKind;
use crate::events::{Action, Cond, Condition, Trigger, TriggerOn};
use crate::map::{Map, ZoneKind};
use crate::project::ProjectConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum RefKind {
    /// Texture (`defs::TextureDef`): a picture file the engine draws; with several frames a sprite sheet.
    Texture,
    Item,
    Prop,
    Character,
    Sound,
    Map,
    /// Multi-tile asset (`defs::StructureDef`).
    Structure,
    Skill,
    Spell,
    /// Crafting recipe (`crafting::RecipeDef`).
    Recipe,
    Quest,
    Achievement,
    /// Race (`races::RaceDef`).
    Race,
    /// 3D character model (`defs::ModelDef`).
    Model,
    /// Ground material (`ground::MaterialDef`).
    Material,
    /// Scatter set (`decor::ScatterDef`).
    Scatter,
    /// Font (`fonts::FontDef`).
    Font,
    /// UI skin (`skin::SkinDef`).
    Skin,
    /// Common event (`common_events::CommonEventDef`).
    CommonEvent,
    /// Background (`backgrounds::BackgroundDef`).
    Background,
    /// Class (`classes::ClassDef`).
    Class,
    /// Disease (`diseases::DiseaseDef`).
    Disease,
    /// Cut-scene asset (`cutscenes::CutsceneDef`).
    Cutscene,
    /// Animation (`animations::AnimationDef`).
    Animation,
    /// Visual script (`visual::VisualScript`): a script function made of nodes.
    VisualScript,
    /// World map (`worldmaps::WorldMapDef`): places and the routes between them.
    WorldMap,
    /// Mount or vehicle (`vehicles::VehicleDef`): what carries the party on journeys.
    Vehicle,
    /// Feat (`feats::FeatDef`): a talent a character takes (SRD 5.2.1).
    Feat,
    /// God (`gods::GodDef`): a deity heroes may worship (0.42).
    God,
    /// Style of buildings (`defs::BuildingStyleDef`): how a kind of house is made (0.46).
    BuildingStyle,
}

impl RefKind {
    /// Every kind: the definition lists in `defs/` file order ([`crate::project::DEFS`]), with
    /// `Skill` (a proficiency id, no definition) where `skills.ron` was until 0.27, then `Map`.
    pub const ALL: [RefKind; 30] = [
        RefKind::Texture,
        RefKind::Item,
        RefKind::Prop,
        RefKind::Character,
        RefKind::Sound,
        RefKind::Quest,
        RefKind::Structure,
        RefKind::Skill,
        RefKind::Spell,
        RefKind::Recipe,
        RefKind::Achievement,
        RefKind::Race,
        RefKind::Model,
        RefKind::Material,
        RefKind::Scatter,
        RefKind::Font,
        RefKind::Skin,
        RefKind::CommonEvent,
        RefKind::Background,
        RefKind::Class,
        RefKind::Disease,
        RefKind::Cutscene,
        RefKind::Animation,
        RefKind::VisualScript,
        RefKind::WorldMap,
        RefKind::Vehicle,
        RefKind::Feat,
        RefKind::God,
        RefKind::BuildingStyle,
        RefKind::Map,
    ];
    /// The definition kinds in `defs/` file order.
    pub const DEFS: [RefKind; 28] = [
        RefKind::Texture,
        RefKind::Item,
        RefKind::Prop,
        RefKind::Character,
        RefKind::Sound,
        RefKind::Quest,
        RefKind::Structure,
        RefKind::Spell,
        RefKind::Recipe,
        RefKind::Achievement,
        RefKind::Race,
        RefKind::Model,
        RefKind::Material,
        RefKind::Scatter,
        RefKind::Font,
        RefKind::Skin,
        RefKind::CommonEvent,
        RefKind::Background,
        RefKind::Class,
        RefKind::Disease,
        RefKind::Cutscene,
        RefKind::Animation,
        RefKind::VisualScript,
        RefKind::WorldMap,
        RefKind::Vehicle,
        RefKind::Feat,
        RefKind::God,
        RefKind::BuildingStyle,
    ];

    /// The kind's word in messages and commands: "texture", "item", …, "map".
    pub fn name(self) -> &'static str {
        match self {
            RefKind::Texture => "texture",
            RefKind::Item => "item",
            RefKind::Prop => "prop",
            RefKind::Character => "character",
            RefKind::Sound => "sound",
            RefKind::Map => "map",
            RefKind::Structure => "structure",
            RefKind::Skill => "skill",
            RefKind::Spell => "spell",
            RefKind::Recipe => "recipe",
            RefKind::Quest => "quest",
            RefKind::Achievement => "achievement",
            RefKind::Race => "race",
            RefKind::Model => "model",
            RefKind::Material => "material",
            RefKind::Scatter => "scatter",
            RefKind::Font => "font",
            RefKind::Skin => "skin",
            RefKind::CommonEvent => "common_event",
            RefKind::Background => "background",
            RefKind::Class => "class",
            RefKind::Disease => "disease",
            RefKind::Cutscene => "cutscene",
            RefKind::Animation => "animation",
            RefKind::VisualScript => "visual_script",
            RefKind::WorldMap => "world_map",
            RefKind::Vehicle => "vehicle",
            RefKind::Feat => "feat",
            RefKind::God => "god",
            RefKind::BuildingStyle => "building_style",
        }
    }

    /// The `defs/<file>.ron` of a definition kind (`None` for maps).
    pub fn file(self) -> Option<&'static str> {
        Some(match self {
            RefKind::Texture => "textures",
            RefKind::Item => "items",
            RefKind::Prop => "props",
            RefKind::Character => "characters",
            RefKind::Sound => "sounds",
            RefKind::Quest => "quests",
            RefKind::Structure => "structures",
            RefKind::Skill => return None,
            RefKind::Spell => "spells",
            RefKind::Recipe => "recipes",
            RefKind::Achievement => "achievements",
            RefKind::Race => "races",
            RefKind::Model => "models",
            RefKind::Material => "materials",
            RefKind::Scatter => "scatter",
            RefKind::Font => "fonts",
            RefKind::Skin => "skins",
            RefKind::CommonEvent => "common_events",
            RefKind::Background => "backgrounds",
            RefKind::Class => "classes",
            RefKind::Disease => "diseases",
            RefKind::Cutscene => "cutscenes",
            RefKind::Animation => "animations",
            RefKind::VisualScript => "visual_scripts",
            RefKind::WorldMap => "world_maps",
            RefKind::Vehicle => "vehicles",
            RefKind::Feat => "feats",
            RefKind::God => "gods",
            RefKind::BuildingStyle => "building_styles",
            RefKind::Map => return None,
        })
    }

    /// The kind as shown to users: "Texture", "Prop", …
    pub fn label(self) -> &'static str {
        match self {
            RefKind::Texture => "Texture",
            RefKind::Sound => "Sound",
            RefKind::Item => "Item",
            RefKind::Prop => "Prop",
            RefKind::Character => "Character",
            RefKind::Map => "Map",
            RefKind::Structure => "Structure",
            RefKind::Skill => "Skill or proficiency",
            RefKind::Spell => "Spell",
            RefKind::Recipe => "Recipe",
            RefKind::Quest => "Quest",
            RefKind::Achievement => "Achievement",
            RefKind::Race => "Race",
            RefKind::Model => "3D model",
            RefKind::Material => "Material",
            RefKind::Scatter => "Scatter set",
            RefKind::Font => "Font",
            RefKind::Skin => "UI skin",
            RefKind::CommonEvent => "Common event",
            RefKind::Background => "Background",
            RefKind::Class => "Class",
            RefKind::Disease => "Contagion",
            RefKind::Cutscene => "Cut-scene",
            RefKind::Animation => "Animation",
            RefKind::VisualScript => "Visual script",
            RefKind::WorldMap => "World map",
            RefKind::Vehicle => "Vehicle",
            RefKind::Feat => "Feat",
            RefKind::God => "God",
            RefKind::BuildingStyle => "Building style",
        }
    }

    /// "item", "Items", "texture", "sprite sheet", "npc", "maps", … to the kind; `None` for other words.
    pub fn parse(s: &str) -> Option<RefKind> {
        let k = s.trim().to_lowercase();
        Some(match k.trim_end_matches('s') {
            "texture" | "spritesheet" | "sprite_sheet" | "sprite sheet" => RefKind::Texture,
            "item" => RefKind::Item,
            "prop" => RefKind::Prop,
            "character" | "npc" => RefKind::Character,
            "sound" => RefKind::Sound,
            "map" => RefKind::Map,
            "structure" => RefKind::Structure,
            "skill" => RefKind::Skill,
            "spell" => RefKind::Spell,
            "recipe" => RefKind::Recipe,
            "quest" => RefKind::Quest,
            "achievement" => RefKind::Achievement,
            "race" => RefKind::Race,
            "model" | "3d model" => RefKind::Model,
            "material" | "ground" => RefKind::Material,
            "scatter" | "scatter set" | "scatter_set" => RefKind::Scatter,
            "font" => RefKind::Font,
            "skin" | "ui skin" | "ui_skin" => RefKind::Skin,
            "common_event" | "common event" | "commonevent" => RefKind::CommonEvent,
            "background" => RefKind::Background,
            // (Plurals lose their s: "class" and "classes" end up as "cla" and "classe".)
            "cla" | "classe" => RefKind::Class,
            "disease" | "contagion" => RefKind::Disease,
            "cutscene" | "cut-scene" | "cut scene" => RefKind::Cutscene,
            "animation" | "anim" => RefKind::Animation,
            "visual_script" | "visual script" | "visualscript" | "node" | "nodes" => RefKind::VisualScript,
            "world_map" | "world map" | "worldmap" | "world" => RefKind::WorldMap,
            "vehicle" | "vehicles" | "mount" | "ship" | "boat" => RefKind::Vehicle,
            "feat" => RefKind::Feat,
            "god" | "deity" | "deitie" => RefKind::God,
            "building_style" | "building style" | "buildingstyle" => RefKind::BuildingStyle,
            _ => return None,
        })
    }

    /// A definition list (everything but `Map` and `Skill`: skills and tools are the SRD's,
    /// referred to by their proficiency ids).
    pub fn is_def(self) -> bool {
        !matches!(self, RefKind::Map | RefKind::Skill)
    }
}

/// `base`, or `base_2`, `base_3`, …: the first id `taken` says is free (new maps, zones,
/// imported sheets, library copies).
pub fn unique_id(base: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}_{n}"))).find(|c| !taken(c)).unwrap_or_else(|| base.to_string())
}

struct Renamer<'a> {
    kind: RefKind,
    old: &'a str,
    new: &'a str,
    count: usize,
    /// Collecting mode: records every non-empty reference instead of renaming.
    found: Option<Vec<(RefKind, String)>>,
}

impl Renamer<'_> {
    /// A placed entity (on a map or inside a structure).
    /// A magic item: the spells cast from it, who may attune
    /// (renamed with the class or race; not a dependency).
    fn magic(&mut self, m: &mut Option<crate::srd::magic_items::MagicItem>) {
        let Some(m) = m else { return };
        for sp in &mut m.spells {
            self.fix(RefKind::Spell, &mut sp.spell);
            // (Hat of Many Spells: the class whose list it casts from, the check's skill.)
            self.follow(RefKind::Class, &mut sp.list);
            self.follow(RefKind::Skill, &mut sp.check);
        }
        // (What its mishaps cast and give travel with it.)
        for x in &mut m.mishaps {
            self.fix(RefKind::Spell, &mut x.spell);
            self.fix(RefKind::Item, &mut x.item);
        }
        if self.found.is_none() {
            for w in &mut m.attune_by {
                self.fix(RefKind::Class, w);
                self.fix(RefKind::Race, w);
            }
        }
        self.features(&mut m.effects);
    }

    fn crop(&mut self, c: &mut Option<crate::defs::Crop>) {
        if let Some(c) = c {
            for s in &mut c.stages {
                self.fix(RefKind::Texture, &mut s.texture.texture);
            }
            self.loot(&mut c.harvest);
        }
    }

    fn entity(&mut self, e: &mut crate::entity::EntityInstance) {
        let k = match e.kind {
            EntityKind::Prop => RefKind::Prop,
            EntityKind::Character => RefKind::Character,
            EntityKind::Item => RefKind::Item,
        };
        self.fix(k, &mut e.def);
        self.triggers(&mut e.triggers);
        self.container(&mut e.container);
        self.lock(&mut e.lock);
        self.shop(&mut e.shop);
        if let Some(l) = &mut e.loot {
            self.loot(l);
        }
        if let Some(a) = &mut e.appearance {
            self.look(a);
        }
        if let Some(eq) = &mut e.equipment {
            self.gear(eq, &mut []);
        }
        if let Some(inv) = &mut e.inventory {
            self.gear(&mut Default::default(), inv);
        }
        self.stat_spells(&mut e.stats);
        self.stat_diseases(&mut e.stats);
        for s in &mut e.schedule {
            self.follow(RefKind::Map, &mut s.map);
        }
        self.follow(RefKind::Prop, &mut e.carrying);
    }

    /// The diseases a stat block's attacks give (a diseased rat's bite): renamed with the disease,
    /// and a dependency (the library carries it with the monster).
    fn stat_diseases(&mut self, s: &mut Option<crate::srd::StatBlock>) {
        for a in s.iter_mut().flat_map(|s| s.attacks.iter_mut()) {
            for r in &mut a.on_hit {
                self.fix(RefKind::Disease, &mut r.disease);
            }
            self.fix(RefKind::Animation, &mut a.anim);
        }
    }

    /// A stat block's spells (renamed with the spell; not a dependency: a monster casts only the
    /// spells the project has). The spell an action casts (a vampire's Charm) is one: without it the action does nothing.
    fn stat_spells(&mut self, s: &mut Option<crate::srd::StatBlock>) {
        for a in s.iter_mut().flat_map(|s| s.actions.iter_mut().chain(s.auras.iter_mut().map(|a| &mut a.does))) {
            self.fix(RefKind::Spell, &mut a.spell);
        }
        if self.found.is_some() {
            return;
        }
        if let Some(c) = s.as_mut().and_then(|s| s.spellcasting.as_mut()) {
            for sp in &mut c.spells {
                self.fix(RefKind::Spell, &mut sp.spell);
            }
        }
        // (Those its Multiattack may cast.)
        for id in s.iter_mut().flat_map(|s| &mut s.multiattack_of).flat_map(|p| &mut p.spells) {
            self.fix(RefKind::Spell, id);
        }
    }

    /// The model of a look.
    fn look(&mut self, a: &mut crate::defs::Appearance) {
        self.fix(RefKind::Model, &mut a.model);
        // Its chosen pieces (model ids; a style name or "-" is no reference).
        for p in a.parts.values_mut().filter(|p| p.as_str() != crate::defs::NO_PART) {
            self.fix(RefKind::Model, p);
        }
    }

    /// Items worn and carried.
    fn gear(&mut self, eq: &mut crate::state::Equipment, carried: &mut [crate::inventory::ItemStack]) {
        for slot in crate::defs::EquipSlot::ALL {
            if let Some(s) = eq.slot_mut(slot) {
                self.fix(RefKind::Item, &mut s.item);
            }
        }
        for s in carried {
            self.fix(RefKind::Item, &mut s.item);
        }
    }

    fn spell(&mut self, d: &mut crate::skills::SpellDef) {
        // The look: its projectile, impact sheet and sound; the classes whose list has it.
        if let Some(p) = &mut d.visual.projectile {
            self.fix(RefKind::Texture, &mut p.texture);
        }
        self.texture_or_animation(&mut d.visual.impact);
        self.fix(RefKind::Sound, &mut d.visual.sound);
        // (Its costly component's items too.)
        if let Some(c) = &mut d.costly {
            self.fix(RefKind::Item, &mut c.item);
        }
        // (The creatures it summons travel with it.)
        for p in &mut d.parts {
            match p {
                crate::skills::SpellPart::Summon { creature, .. } => self.fix(RefKind::Character, creature),
                // (A spell-made object's prop travels with it.)
                crate::skills::SpellPart::Lasting { effect } => self.fix(RefKind::Prop, &mut effect.prop),
                crate::skills::SpellPart::Repeat { skill, .. } => self.follow(RefKind::Skill, skill),
                crate::skills::SpellPart::Buff { buff, .. } | crate::skills::SpellPart::Mark { buff } => self.buff(buff),
                // (Its places' maps are renamed with them; a spell travels without its maps.)
                crate::skills::SpellPart::Travel { places, .. } => {
                    for pl in places {
                        self.follow(RefKind::Map, &mut pl.map);
                    }
                }
                _ => {}
            }
        }
        // (Renamed with their class; not a dependency: a spell travels without the classes.)
        if self.found.is_none() {
            for c in &mut d.classes {
                self.fix(RefKind::Class, c);
            }
        }
    }

    /// An id renamed with what it names, but not collected as a dependency (a library asset
    /// travels without it; the project's check doesn't list it as missing): the quests and
    /// achievements events start, the spells features and conditions name, a buff's skill, a
    /// subrace's race, a schedule's map.
    fn follow(&mut self, kind: RefKind, s: &mut String) {
        if self.found.is_none() {
            self.fix(kind, s);
        }
    }

    /// A boon or bane: the skill it helps.
    fn buff(&mut self, b: &mut crate::srd::conditions::Buff) {
        if let crate::srd::conditions::Buff::SkillBonus { skill, .. } | crate::srd::conditions::Buff::SkillAdvantage { skill } = b {
            self.follow(RefKind::Skill, skill);
        }
    }

    /// A condition given (a weapon's, a touch's, a trap's, *Apply effect*): its buff.
    fn effect(&mut self, e: &mut Option<crate::srd::ConditionSpec>) {
        if let Some(b) = e.as_mut().and_then(|e| e.buff.as_mut()) {
            self.buff(b);
        }
    }

    /// What class features, racial traits and magic items do: the spells and skills they name.
    fn features(&mut self, effects: &mut [crate::classes::FeatureEffect]) {
        use crate::classes::{ActEffect, FeatureEffect};
        for e in effects {
            match e {
                FeatureEffect::CheckAdvantage { skill } => self.follow(RefKind::Skill, skill),
                FeatureEffect::CheckBonus { skill, .. } => self.follow(RefKind::Skill, skill),
                FeatureEffect::AlwaysPrepared { spells } => spells.iter_mut().for_each(|s| self.follow(RefKind::Spell, s)),
                FeatureEffect::SpellDamageBonus { spell, .. } => self.follow(RefKind::Spell, spell),
                FeatureEffect::Act { effect: ActEffect::Spell { spell, .. }, .. } => self.follow(RefKind::Spell, spell),
                FeatureEffect::Act { effect: ActEffect::Boon { buff, .. }, .. } => self.buff(buff),
                _ => {}
            }
        }
    }

    /// Furniture: the cover texture (a bed's blanket) and the conditions.
    fn use_spot(&mut self, s: &mut Option<crate::defs::UseSpot>) {
        if let Some(s) = s {
            self.fix(RefKind::Texture, &mut s.cover.texture);
            self.conditions(&mut s.conditions);
        }
    }

    fn race(&mut self, d: &mut crate::races::RaceDef) {
        // The models the creator offers (named like the figures they replaced).
        for s in d.bodies_male.iter_mut().chain(&mut d.bodies_female) {
            self.fix(RefKind::Model, s);
        }
        for s in &mut d.skills {
            self.fix(RefKind::Skill, &mut s.skill);
        }
        self.follow(RefKind::Race, &mut d.parent);
        for t in &mut d.traits {
            self.features(&mut t.effects);
        }
    }

    fn recipe(&mut self, d: &mut crate::crafting::RecipeDef) {
        self.fix(RefKind::Item, &mut d.result);
        for s in &mut d.ingredients {
            self.fix(RefKind::Item, &mut s.item);
        }
        self.fix(RefKind::Skill, &mut d.skill);
        for q in &mut d.quality {
            self.fix(RefKind::Item, &mut q.result);
        }
    }

    fn structure(&mut self, d: &mut crate::defs::StructureDef) {
        for m in &mut d.materials {
            self.fix(RefKind::Material, m);
        }
        for p in &mut d.decor_defs {
            self.fix(RefKind::Prop, p);
        }
        for e in &mut d.entities {
            self.entity(e);
        }
    }

    fn lock(&mut self, l: &mut Option<crate::defs::LockSpec>) {
        if let Some(l) = l {
            self.fix(RefKind::Item, &mut l.key);
        }
    }

    fn container(&mut self, c: &mut Option<crate::defs::ContainerSpec>) {
        if let Some(c) = c {
            for s in &mut c.items {
                self.fix(RefKind::Item, &mut s.item);
            }
            self.conditions(&mut c.conditions);
        }
    }

    fn shop(&mut self, s: &mut Option<crate::defs::ShopSpec>) {
        if let Some(s) = s {
            self.fix(RefKind::Item, &mut s.currency);
            for e in &mut s.items {
                self.fix(RefKind::Item, &mut e.item);
                self.fix(RefKind::Vehicle, &mut e.vehicle);
            }
        }
    }

    fn loot(&mut self, loot: &mut [crate::defs::LootEntry]) {
        for e in loot {
            self.fix(RefKind::Item, &mut e.item);
        }
    }

    fn weapon(&mut self, w: &mut Option<crate::defs::Weapon>) {
        if let Some(r) = w.as_mut().and_then(|w| w.ranged.as_mut()) {
            self.fix(RefKind::Item, &mut r.ammo);
        }
        if let Some(w) = w {
            self.fix(RefKind::Animation, &mut w.hit_anim);
            self.effect(&mut w.effect);
        }
    }

    /// A field that names a texture or an animation (*Play effect*, a spell's impact): both
    /// are renamed and carried along (the one that exists).
    fn texture_or_animation(&mut self, s: &mut String) {
        self.fix(RefKind::Texture, s);
        self.fix(RefKind::Animation, s);
    }

    /// The animations of a class's actions.
    fn class_anims(&mut self, d: &mut crate::classes::ClassDef) {
        for f in &mut d.features {
            for e in &mut f.effects {
                if let crate::classes::FeatureEffect::Act { anim, .. } = e {
                    self.fix(RefKind::Animation, anim);
                }
            }
        }
    }

    /// A feature's choices: a feat taken there (`feat:<id>`).
    fn feat_picks(&mut self, picks: &mut std::collections::BTreeMap<String, Vec<String>>) {
        for v in picks.values_mut() {
            for p in v.iter_mut() {
                if let Some(id) = p.strip_prefix(crate::feats::PICK) {
                    let mut id = id.to_string();
                    self.fix(RefKind::Feat, &mut id);
                    *p = format!("{}{id}", crate::feats::PICK);
                }
            }
        }
    }

    /// The spells a class's choices name (`cantrips`, `spells`: a character definition's spells to start with).
    fn spell_picks(&mut self, picks: &mut std::collections::BTreeMap<String, Vec<String>>) {
        for (k, v) in picks.iter_mut() {
            if k == "cantrips" || k == "spells" {
                for id in v.iter_mut() {
                    self.fix(RefKind::Spell, id);
                }
            }
        }
    }

    /// A feat's effects: their animations and what they name.
    fn feat(&mut self, d: &mut crate::feats::FeatDef) {
        for e in &mut d.effects {
            if let crate::classes::FeatureEffect::Act { anim, .. } = e {
                self.fix(RefKind::Animation, anim);
            }
        }
        self.features(&mut d.effects);
    }

    fn fix(&mut self, kind: RefKind, s: &mut String) {
        if let Some(found) = &mut self.found {
            if !s.is_empty() {
                found.push((kind, s.clone()));
            }
            return;
        }
        if kind == self.kind && s == self.old {
            *s = self.new.to_string();
            self.count += 1;
        }
    }

    fn triggers(&mut self, ts: &mut [Trigger]) {
        for t in ts {
            if let TriggerOn::UseItem { item } = &mut t.on {
                self.fix(RefKind::Item, item);
            }
            self.conditions(&mut t.conditions);
            self.actions(&mut t.actions);
        }
    }

    /// A quest's markers and what the quest editor describes: giver, conditions, steps, rewards.
    fn quest(&mut self, q: &mut crate::quest::QuestDef) {
        for t in q.targets.iter_mut().chain(q.objects.iter_mut()) {
            self.fix(RefKind::Map, &mut t.map);
        }
        // (Givers and talk characters may be placed names, not definitions: renamed with a
        // definition, but not listed as its dependencies.)
        let collecting = self.found.is_some();
        if !collecting {
            self.fix(RefKind::Character, &mut q.giver);
        }
        self.conditions(&mut q.requires);
        for s in &mut q.steps {
            match &mut s.done {
                crate::quest::StepGoal::Conditions(c) => self.conditions(c),
                crate::quest::StepGoal::Talk { character, when, .. } => {
                    if !collecting {
                        self.fix(RefKind::Character, character);
                    }
                    self.conditions(when);
                }
                _ => {}
            }
            self.actions(&mut s.on_start);
            self.actions(&mut s.on_done);
            self.fix(RefKind::Map, &mut s.first_to.map);
        }
        for i in &mut q.rewards.items {
            self.fix(RefKind::Item, &mut i.item);
        }
        self.actions(&mut q.rewards.actions);
    }

    fn conditions(&mut self, cs: &mut [Condition]) {
        for c in cs {
            match &mut c.cond {
                Cond::Skill { skill, .. } => self.fix(RefKind::Skill, skill),
                Cond::HasItem { item, .. } | Cond::Attuned { item } => self.fix(RefKind::Item, item),
                Cond::HasDisease { disease } => self.fix(RefKind::Disease, disease),
                Cond::HasFeat { feat } => self.fix(RefKind::Feat, feat),
                Cond::Worships { god } => self.follow(RefKind::God, god),
                // (A definition id there follows its renames; a name stays.)
                Cond::KnockedOut { name } => self.fix(RefKind::Character, name),
                Cond::Defeated { character, .. } => self.fix(RefKind::Character, character),
                Cond::PlayerRace { race } => self.fix(RefKind::Race, race),
                Cond::Class { class, .. } => self.fix(RefKind::Class, class),
                Cond::KnowsSpell { spell } => self.follow(RefKind::Spell, spell),
                Cond::Quest { quest, .. } => self.follow(RefKind::Quest, quest),
                _ => {}
            }
        }
    }

    fn actions(&mut self, acts: &mut [Action]) {
        crate::events::walk_actions_mut(acts, &mut |a| match a {
            Action::GiveItem { item, .. } | Action::TakeItem { item, .. } => self.fix(RefKind::Item, item),
            Action::Equip { item, .. } | Action::GiveItemTo { item, .. } | Action::TakeItemFrom { item, .. } | Action::ShopStock { item, .. } | Action::Poison { item, .. } => self.fix(RefKind::Item, item),
            Action::Teleport { map, .. } | Action::SendHome { map, .. } | Action::SetSpawners { map, .. } | Action::SetWeather { map, .. } | Action::SetWind { map, .. } => self.fix(RefKind::Map, map),
            Action::PlaySound { sound, .. } | Action::PlayMusic { sound, .. } | Action::PlayMusicEffect { sound, .. } => self.fix(RefKind::Sound, sound),
            Action::CallCommon { id } => self.fix(RefKind::CommonEvent, id),
            Action::OpenWorldMap { world, by, .. } => {
                self.fix(RefKind::WorldMap, world);
                self.fix(RefKind::Vehicle, by);
            }
            Action::GiveVehicle { vehicle, world, .. } => {
                self.fix(RefKind::Vehicle, vehicle);
                self.fix(RefKind::WorldMap, world);
            }
            Action::TakeVehicle { vehicle } => self.fix(RefKind::Vehicle, vehicle),
            Action::GiveFeat { feat } => self.fix(RefKind::Feat, feat),
            Action::SetGod { god } => self.follow(RefKind::God, god),
            // (Renamed with a cut-scene asset's id; not collected as a reference: it may as well
            // name a script function.)
            Action::Cutscene { function } if self.found.is_none() => self.fix(RefKind::Cutscene, function),
            Action::ExposeDisease { disease, .. } | Action::CureDisease { disease } => self.fix(RefKind::Disease, disease),
            Action::SetClass { class, .. } => self.fix(RefKind::Class, class),
            // (A dependency: a lycanthrope's library entry carries its animal.)
            Action::ChangeShape { form, .. } => self.fix(RefKind::Character, form),
            Action::Fly { sprite, .. } => self.fix(RefKind::Texture, &mut sprite.texture),
            Action::Effect { sprite, .. } => self.texture_or_animation(&mut sprite.texture),
            Action::ShowImage { texture, .. } | Action::ShowPicture { texture, .. } => self.fix(RefKind::Texture, texture),
            Action::TeachSpell { spell, .. } | Action::CastSpell { spell, .. } => self.fix(RefKind::Spell, spell),
            Action::If { conditions, .. } => self.conditions(conditions),
            Action::Choice { shown_if, .. } => shown_if.iter_mut().for_each(|c| self.conditions(c)),
            Action::SetSkill { skill, .. } => self.fix(RefKind::Skill, skill),
            Action::LearnSpell { spell } => self.follow(RefKind::Spell, spell),
            Action::Quest { quest, .. } => self.follow(RefKind::Quest, quest),
            Action::UnlockAchievement { id } => self.follow(RefKind::Achievement, id),
            Action::Carry { prop, .. } => self.follow(RefKind::Prop, prop),
            Action::ApplyEffect { effect, .. } => {
                if let Some(b) = &mut effect.buff {
                    self.buff(b);
                }
            }
            Action::MoveRoute { steps, .. } => {
                for st in steps {
                    if let crate::routes::RouteStep::Sound { sound } = st {
                        self.follow(RefKind::Sound, sound);
                    }
                }
            }
            _ => {}
        });
    }
}

/// Updates references inside definitions and the project config. Returns the number changed.
/// (The definition's own `id` must be renamed by the caller.)
pub fn rename_in_db(db: &mut Database, config: &mut ProjectConfig, kind: RefKind, old: &str, new: &str) -> usize {
    db_pass(db, config, kind, old, new)
}

/// The sheets the definitions and the project's settings name, anywhere (`db` and `config` are
/// only read: the renaming pass in its collecting mode). Maps and scripts are not looked at.
pub fn textures_named(db: &mut Database, config: &mut ProjectConfig) -> std::collections::HashSet<String> {
    let mut r = collector();
    db_walk(&mut r, db, config);
    r.found.unwrap_or_default().into_iter().filter(|(k, _)| *k == RefKind::Texture).map(|(_, s)| s).collect()
}

fn db_pass(db: &mut Database, config: &mut ProjectConfig, kind: RefKind, old: &str, new: &str) -> usize {
    let mut r = Renamer { kind, old, new, count: 0, found: None };
    // A renamed map keeps its title.
    if kind == RefKind::Map {
        if let Some(t) = config.map_titles.remove(old) {
            config.map_titles.insert(new.to_string(), t);
            r.count += 1;
        }
    }
    db_walk(&mut r, db, config);
    r.count
}

/// Every reference of the definitions and the project's settings through `r`.
fn db_walk(r: &mut Renamer, db: &mut Database, config: &mut ProjectConfig) {
    for d in &mut db.items {
        r.fix(RefKind::Spell, &mut d.teaches);
        r.fix(RefKind::Prop, &mut d.furniture);
        r.triggers(&mut d.on_use);
        r.weapon(&mut d.weapon);
        r.crop(&mut d.crop);
        r.magic(&mut d.magic);
        r.fix(RefKind::Animation, &mut d.use_anim);
    }
    for d in &mut db.props {
        r.fix(RefKind::Texture, &mut d.texture.texture);
        for st in &mut d.states {
            r.fix(RefKind::Texture, &mut st.texture.texture);
            if !st.model.is_empty() {
                r.fix(RefKind::Model, &mut st.model);
            }
        }
        for t in d.building.iter_mut().flat_map(|b| b.pictures_mut()).filter(|t| !t.is_empty()) {
            r.fix(RefKind::Texture, &mut t.texture);
        }
        for b in d.building.iter_mut().filter(|b| !b.style.is_empty()) {
            r.fix(RefKind::BuildingStyle, &mut b.style);
        }
        for j in d.building.iter_mut().flat_map(|b| b.joins.iter_mut()) {
            r.fix(RefKind::Prop, &mut j.prop);
        }
        if !d.model.is_empty() {
            r.fix(RefKind::Model, &mut d.model);
        }
        if let Some(w) = d.walk_on.as_mut().filter(|w| !w.step.is_empty()) {
            r.fix(RefKind::Sound, &mut w.step);
        }
        r.triggers(&mut d.triggers);
        r.container(&mut d.container);
        r.lock(&mut d.lock);
        r.use_spot(&mut d.use_spot);
        if let Some(g) = &mut d.gather {
            r.loot(&mut g.loot);
        }
        if let Some(t) = &mut d.trap {
            r.effect(&mut t.condition);
        }
    }
    for d in &mut db.characters {
        r.fix(RefKind::Race, &mut d.race);
        r.triggers(&mut d.triggers);
        r.shop(&mut d.shop);
        r.loot(&mut d.loot);
        r.look(&mut d.appearance);
        r.gear(&mut d.equipment, &mut d.inventory);
        r.stat_spells(&mut d.stats);
        r.stat_diseases(&mut d.stats);
    }
    for d in &mut db.structures {
        r.structure(d);
    }
    for d in &mut db.spells {
        r.spell(d);
    }
    for d in &mut db.recipes {
        r.recipe(d);
    }
    for d in &mut db.achievements {
        r.conditions(&mut d.conditions);
    }
    for d in &mut db.races {
        r.race(d);
    }
    for q in &mut db.quests {
        r.quest(q);
    }
    for d in &mut db.models {
        if let Some(rig) = &mut d.rig {
            r.fix(RefKind::Model, &mut rig.template);
        }
        for p in &mut d.parts {
            r.fix(RefKind::Model, p);
        }
        for f in d.part.iter_mut().flat_map(|p| &mut p.fits) {
            r.fix(RefKind::Model, f);
        }
        for f in d.part.iter_mut().flat_map(|p| &mut p.fitted) {
            r.fix(RefKind::Model, &mut f.body);
        }
    }
    for d in &mut db.materials {
        r.fix(RefKind::Sound, &mut d.step);
        if let Some(w) = &mut d.water {
            r.fix(RefKind::Material, &mut w.bed);
        }
    }
    for d in &mut db.building_styles {
        for t in d.pictures_mut().into_iter().filter(|t| !t.is_empty()) {
            r.fix(RefKind::Texture, &mut t.texture);
        }
    }
    for d in &mut db.scatter {
        for (p, _) in &mut d.props {
            r.fix(RefKind::Prop, p);
        }
    }
    r.fix(RefKind::Character, &mut config.player);
    r.fix(RefKind::Character, &mut config.creation.store);
    for c in &mut config.party_building.ready_made {
        r.fix(RefKind::Character, c);
    }
    let cc = &mut config.creation;
    for s in [&mut cc.body_male, &mut cc.body_female] {
        r.fix(RefKind::Model, s);
    }
    for c in &mut cc.god_classes {
        r.fix(RefKind::Class, c);
    }
    r.fix(RefKind::Map, &mut config.start_map);
    r.follow(RefKind::Item, &mut config.rules.camp_item);
    for (_, s) in config.sfx.fields_mut() {
        r.fix(RefKind::Sound, s);
    }
    r.fix(RefKind::Sound, &mut config.battle_music);
    let f = &mut config.fonts;
    for s in [&mut f.ui, &mut f.dialog, &mut f.hud, &mut f.title, &mut f.map, &mut f.number].into_iter().chain(f.fallback.iter_mut()) {
        r.fix(RefKind::Font, s);
    }
    r.fix(RefKind::Skin, &mut config.skin);
    for d in &mut db.common_events {
        r.actions(&mut d.actions);
    }
    for d in &mut db.cutscenes {
        cutscene_refs(r, d);
    }
    for d in &mut db.backgrounds {
        for s in &mut d.equipment {
            r.fix(RefKind::Item, &mut s.item);
        }
        r.fix(RefKind::Feat, &mut d.feat);
    }
    for d in &mut db.classes {
        for s in &mut d.equipment {
            r.fix(RefKind::Item, &mut s.item);
        }
        r.class_anims(d);
        for f in &mut d.features {
            r.features(&mut f.effects);
        }
    }
    for d in &mut db.animations {
        animation_refs(r, d);
    }
    for d in &mut db.visual_scripts {
        visual_refs(r, d);
    }
    for d in &mut db.world_maps {
        world_map_refs(r, d);
    }
    for d in &mut db.vehicles {
        vehicle_refs(r, d);
    }
    for d in &mut db.feats {
        r.feat(d);
    }
    for c in &mut db.characters {
        if let Some(hc) = &mut c.class {
            r.fix(RefKind::Class, &mut hc.class);
            r.feat_picks(&mut hc.picks);
            r.spell_picks(&mut hc.picks);
        }
    }
    // The title screen's map, pictures and music.
    let t = &mut config.title;
    match &mut t.background {
        crate::menus::TitleBackground::Map { map, .. } => r.fix(RefKind::Map, map),
        crate::menus::TitleBackground::Picture { texture: sheet } => r.fix(RefKind::Texture, sheet),
    }
    if let Some(l) = &mut t.logo {
        r.fix(RefKind::Texture, &mut l.texture);
    }
    r.fix(RefKind::Sound, &mut t.music);
    for d in &mut db.skins {
        for p in d.pictures_mut() {
            r.fix(RefKind::Texture, &mut p.texture);
        }
        r.fix(RefKind::Texture, &mut d.map.paper.texture);
        r.fix(RefKind::Texture, &mut d.map.symbols.texture);
    }
}

/// Updates references inside a map. Returns the number changed.
pub fn rename_in_map(map: &mut Map, kind: RefKind, old: &str, new: &str) -> usize {
    map_pass(map, kind, old, new)
}

fn map_pass(map: &mut Map, kind: RefKind, old: &str, new: &str) -> usize {
    let mut r = Renamer { kind, old, new, count: 0, found: None };
    for m in &mut map.materials {
        r.fix(RefKind::Material, m);
    }
    for d in &mut map.decor_defs {
        r.fix(RefKind::Prop, d);
    }
    r.fix(RefKind::Sound, &mut map.music);
    if let Some(m) = &mut map.battle_music {
        r.fix(RefKind::Sound, m);
    }
    for l in &mut map.parallax {
        r.fix(RefKind::Texture, &mut l.texture);
    }
    r.triggers(&mut map.triggers);
    for e in &mut map.entities {
        r.entity(e);
    }
    for z in &mut map.zones {
        match &mut z.kind {
            ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. } | ZoneKind::Drop { target_map, .. } => r.fix(RefKind::Map, target_map),
            ZoneKind::Spawner { character, .. } => r.fix(RefKind::Character, character),
            ZoneKind::Encounter { monsters, .. } => monsters.iter_mut().for_each(|m| r.fix(RefKind::Character, &mut m.character)),
            ZoneKind::FishingSpot { rod } => r.fix(RefKind::Item, rod),
            ZoneKind::Ambience { sound, .. } => r.fix(RefKind::Sound, sound),
            ZoneKind::WorldExit { world, .. } => r.fix(RefKind::WorldMap, world),
            _ => {}
        }
        r.triggers(&mut z.triggers);
        if let Some(l) = &mut z.loot {
            r.loot(l);
        }
    }
    for l in [&mut map.edges.north, &mut map.edges.south, &mut map.edges.east, &mut map.edges.west].into_iter().flatten() {
        r.fix(RefKind::Map, &mut l.target_map);
    }
    if kind == RefKind::Map && map.name == old {
        map.name = new.to_string();
        r.count += 1;
    }
    r.count
}

/// The ids typed into a visual script's node inputs (by the script API's argument kinds: items,
/// sounds, maps…) and the visual scripts its call nodes call.
fn visual_refs(r: &mut Renamer, d: &mut crate::visual::VisualScript) {
    let before = d.clone();
    let cat = crate::visual::Catalog::new(&[]);
    for n in &mut d.nodes {
        let Some(node) = before.node(n.id) else { continue };
        for p in cat.pins(&before, node).inputs {
            let kind = p.arg.and_then(|a| a.id_kind()).and_then(|k| k.ref_kind());
            if let (Some(k), Some(crate::visual::Value::Text(t))) = (kind, n.values.get_mut(&p.name)) {
                r.fix(k, t);
            }
        }
        if let crate::visual::NodeKind::Call { function, .. } = &mut n.kind {
            if !crate::script_api::API.iter().any(|f| f.name == function.as_str()) {
                r.fix(RefKind::VisualScript, function);
            }
        }
    }
}

/// What a visual script needs: the ids in its inputs and the visual scripts it calls.
pub fn refs_of_visual_script(d: &crate::visual::VisualScript) -> Vec<(RefKind, String)> {
    let mut r = collector();
    visual_refs(&mut r, &mut d.clone());
    r.found.unwrap_or_default()
}

/// The maps a world map's places lead to, the items its routes need, the monsters of their
/// encounter tables and what their events run; its terrains' battle maps and monsters.
fn world_map_refs(r: &mut Renamer, d: &mut crate::worldmaps::WorldMapDef) {
    r.fix(RefKind::Sound, &mut d.music);
    for p in &mut d.places {
        r.fix(RefKind::Map, &mut p.map);
        for s in &mut p.passage {
            r.fix(RefKind::Vehicle, &mut s.vehicle);
        }
    }
    for route in &mut d.routes {
        r.fix(RefKind::Item, &mut route.needs.item);
        r.fix(RefKind::Map, &mut route.from_arrival.map);
        r.fix(RefKind::Map, &mut route.to_arrival.map);
        for m in &mut route.encounters.monsters {
            r.fix(RefKind::Character, &mut m.character);
        }
        for e in &mut route.events {
            r.fix(RefKind::CommonEvent, &mut e.common);
            r.conditions(&mut e.conditions);
        }
    }
    for t in &mut d.terrains {
        r.fix(RefKind::Map, &mut t.battle_map);
        for m in &mut t.encounters.monsters {
            r.fix(RefKind::Character, &mut m.character);
        }
    }
}

/// What a world map needs: the maps its places lead to and its battle maps, the items its routes
/// need, the monsters it can meet, the common events its routes run, the vehicles its places sell
/// passage on.
pub fn refs_of_world_map(d: &crate::worldmaps::WorldMapDef) -> Vec<(RefKind, String)> {
    let mut r = collector();
    world_map_refs(&mut r, &mut d.clone());
    r.found.unwrap_or_default()
}

/// A vehicle's picture, the monsters of its encounter table, the items of its upkeep.
fn vehicle_refs(r: &mut Renamer, d: &mut crate::vehicles::VehicleDef) {
    for m in &mut d.encounters.monsters {
        r.fix(RefKind::Character, &mut m.character);
    }
    for s in &mut d.upkeep.items {
        r.fix(RefKind::Item, &mut s.item);
    }
}

/// What a vehicle needs: its picture's sheet, its monsters, its upkeep's items.
pub fn refs_of_vehicle(d: &crate::vehicles::VehicleDef) -> Vec<(RefKind, String)> {
    let mut r = collector();
    vehicle_refs(&mut r, &mut d.clone());
    r.found.unwrap_or_default()
}

/// The animations and spells a feat's effects name.
pub fn refs_of_feat(d: &crate::feats::FeatDef) -> Vec<(RefKind, String)> {
    let mut r = collector();
    r.feat(&mut d.clone());
    r.found.unwrap_or_default()
}

fn collector() -> Renamer<'static> {
    Renamer { kind: RefKind::Map, old: "", new: "", count: 0, found: Some(Vec::new()) }
}

/// The items a background starts the hero with and its feat.
pub fn refs_of_background(d: &crate::backgrounds::BackgroundDef) -> Vec<(RefKind, String)> {
    let mut v: Vec<(RefKind, String)> = d.equipment.iter().filter(|s| !s.item.is_empty()).map(|s| (RefKind::Item, s.item.clone())).collect();
    if !d.feat.is_empty() {
        v.push((RefKind::Feat, d.feat.clone()));
    }
    v
}

/// The items a class starts with and its actions' animations.
pub fn refs_of_class(d: &crate::classes::ClassDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    for s in &mut d.equipment {
        r.fix(RefKind::Item, &mut s.item);
    }
    r.class_anims(&mut d);
    r.found.unwrap_or_default()
}

/// The textures and sounds of an animation.
fn animation_refs(r: &mut Renamer, d: &mut crate::animations::AnimationDef) {
    for c in &mut d.cels {
        r.fix(RefKind::Texture, &mut c.texture);
    }
    for s in &mut d.sounds {
        r.fix(RefKind::Sound, &mut s.sound);
    }
}

pub fn refs_of_animation(d: &crate::animations::AnimationDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    animation_refs(&mut r, &mut d);
    r.found.unwrap_or_default()
}

/// A cut-scene's map and what its cues use.
fn cutscene_refs(r: &mut Renamer, d: &mut crate::cutscenes::CutsceneDef) {
    r.fix(RefKind::Map, &mut d.map);
    for t in &mut d.tracks {
        for c in &mut t.cues {
            r.actions(std::slice::from_mut(&mut c.action));
        }
    }
}

/// What a cut-scene uses: its map, and the sounds, pictures, items… of its cues.
pub fn refs_of_cutscene(d: &crate::cutscenes::CutsceneDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    cutscene_refs(&mut r, &mut d);
    r.found.unwrap_or_default()
}

/// What a common event's actions use (items, sounds, other common events, ...).
pub fn refs_of_common_event(d: &crate::common_events::CommonEventDef) -> Vec<(RefKind, String)> {
    let mut acts = d.actions.clone();
    let mut r = collector();
    r.actions(&mut acts);
    r.found.unwrap_or_default()
}

/// Everything an item definition refers to (icon / projectile sheets, ammo, items and sounds used
/// by its triggers, ...).
/// A model's rig template.
pub fn refs_of_skin(d: &crate::skin::SkinDef) -> Vec<(RefKind, String)> {
    let mut out: Vec<(RefKind, String)> = d.pictures().into_iter().map(|(_, p)| (RefKind::Texture, p.texture.clone())).filter(|(_, s)| !s.is_empty()).collect();
    out.extend([&d.map.paper.texture, &d.map.symbols.texture].into_iter().filter(|s| !s.is_empty()).map(|s| (RefKind::Texture, s.clone())));
    out.dedup();
    out
}

pub fn refs_of_building_style(d: &crate::defs::BuildingStyleDef) -> Vec<(RefKind, String)> {
    d.pictures().into_iter().filter(|t| !t.is_empty()).map(|t| (RefKind::Texture, t.texture.clone())).collect()
}

pub fn refs_of_scatter(d: &crate::decor::ScatterDef) -> Vec<(RefKind, String)> {
    d.props.iter().map(|(p, _)| (RefKind::Prop, p.clone())).collect()
}

pub fn refs_of_material(d: &crate::ground::MaterialDef) -> Vec<(RefKind, String)> {
    let mut out = if d.step.is_empty() { vec![] } else { vec![(RefKind::Sound, d.step.clone())] };
    // (Water's bed: the ground seen through its shallows.)
    out.extend(d.water.iter().filter(|w| !w.bed.is_empty()).map(|w| (RefKind::Material, w.bed.clone())));
    out
}

/// A model needs its rig template and, a body, its own pieces. (A piece doesn't need the bodies
/// it fits.)
pub fn refs_of_model(d: &crate::defs::ModelDef) -> Vec<(RefKind, String)> {
    d.rig.iter().filter(|r| !r.template.is_empty()).map(|r| r.template.clone()).chain(d.parts.iter().cloned()).map(|id| (RefKind::Model, id)).collect()
}

pub fn refs_of_item(d: &crate::defs::ItemDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.triggers(&mut d.on_use);
    r.weapon(&mut d.weapon);
    r.fix(RefKind::Spell, &mut d.teaches);
    r.fix(RefKind::Prop, &mut d.furniture);
    r.crop(&mut d.crop);
    r.magic(&mut d.magic);
    r.fix(RefKind::Animation, &mut d.use_anim);
    r.found.unwrap_or_default()
}

pub fn refs_of_spell(d: &crate::skills::SpellDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.spell(&mut d);
    r.found.unwrap_or_default()
}

/// The result and ingredient items and the skill of a recipe.
pub fn refs_of_recipe(d: &crate::crafting::RecipeDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.recipe(&mut d);
    r.found.unwrap_or_default()
}

pub fn refs_of_prop(d: &crate::defs::PropDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.fix(RefKind::Texture, &mut d.texture.texture);
    for st in &mut d.states {
        r.fix(RefKind::Texture, &mut st.texture.texture);
        if !st.model.is_empty() {
            r.fix(RefKind::Model, &mut st.model);
        }
    }
    for t in d.building.iter_mut().flat_map(|b| b.pictures_mut()).filter(|t| !t.is_empty()) {
        r.fix(RefKind::Texture, &mut t.texture);
    }
    for b in d.building.iter_mut().filter(|b| !b.style.is_empty()) {
        r.fix(RefKind::BuildingStyle, &mut b.style);
    }
    for j in d.building.iter_mut().flat_map(|b| b.joins.iter_mut()) {
        r.fix(RefKind::Prop, &mut j.prop);
    }
    if !d.model.is_empty() {
        r.fix(RefKind::Model, &mut d.model);
    }
    if let Some(w) = d.walk_on.as_mut().filter(|w| !w.step.is_empty()) {
        r.fix(RefKind::Sound, &mut w.step);
    }
    r.triggers(&mut d.triggers);
    r.container(&mut d.container);
    r.lock(&mut d.lock);
    r.use_spot(&mut d.use_spot);
    if let Some(g) = &mut d.gather {
        r.loot(&mut g.loot);
    }
    r.found.unwrap_or_default()
}

/// Everything a structure refers to (materials, decorations' props, and the definitions of its
/// entities with what those need).
pub fn refs_of_structure(d: &crate::defs::StructureDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.structure(&mut d);
    r.found.unwrap_or_default()
}

/// What a quest refers to: its giver and talk characters, reward items, the maps of its
/// markers, and the ids inside its conditions and actions.
pub fn refs_of_quest(d: &crate::quest::QuestDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.quest(&mut d);
    r.found.unwrap_or_default()
}

/// Every id a trigger list refers to (items, maps, sounds, characters, spells, …).
pub fn refs_of_triggers(ts: &[Trigger]) -> Vec<(RefKind, String)> {
    let mut ts = ts.to_vec();
    let mut r = collector();
    r.triggers(&mut ts);
    r.found.unwrap_or_default()
}

/// The figures and skills of a race.
pub fn refs_of_race(d: &crate::races::RaceDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.race(&mut d);
    r.found.unwrap_or_default()
}

pub fn refs_of_character(d: &crate::defs::CharacterDef) -> Vec<(RefKind, String)> {
    let mut d = d.clone();
    let mut r = collector();
    r.fix(RefKind::Race, &mut d.race);
    r.triggers(&mut d.triggers);
    r.shop(&mut d.shop);
    r.loot(&mut d.loot);
    r.look(&mut d.appearance);
    r.gear(&mut d.equipment, &mut d.inventory);
    r.stat_diseases(&mut d.stats);
    // (The feats its class's choices took, the spells they name.)
    if let Some(hc) = &mut d.class {
        r.feat_picks(&mut hc.picks);
        r.spell_picks(&mut hc.picks);
    }
    r.found.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::ItemDef;

    /// A rig template is a dependency of the model using it (library exports carry it) and
    /// follows renames.
    #[test]
    fn rig_templates_travel_and_follow_renames() {
        use crate::defs::{ModelDef, RigFit};
        let mut db = Database::default();
        db.models.push(ModelDef::new("rig_quadruped", "models/rig_quadruped.glb"));
        db.models.push(ModelDef { rig: Some(RigFit { template: "rig_quadruped".into(), ..Default::default() }), ..ModelDef::new("wolf", "models/wolf.glb") });
        db.reindex();
        assert_eq!(db.refs_of(RefKind::Model, "wolf"), vec![(RefKind::Model, "rig_quadruped".to_string())]);
        let mut config = ProjectConfig::new("t");
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Model, "rig_quadruped", "rig_four_legs"), 1);
        assert_eq!(db.models[1].rig.as_ref().unwrap().template, "rig_four_legs");
    }

    /// A building's pictures travel with it and follow a sheet's rename.
    #[test]
    fn building_pictures_travel_and_follow_renames() {
        use crate::defs::{BuildingShape, Opening, PropDef, TextureRef};
        let mut db = Database::default();
        let shape = BuildingShape { wall: TextureRef::new("walls", 1), roof_picture: TextureRef::new("roofs", 0), openings: vec![Opening { side: Default::default(), at: 40.0, picture: TextureRef::new("doors", 2), size: [24.0, 40.0], sill: 0.0, ..Default::default() }], ..Default::default() };
        db.props.push(PropDef { id: "house".into(), texture: TextureRef::new("icons", 0), building: Some(shape), ..Default::default() });
        db.reindex();
        let refs = db.refs_of(RefKind::Prop, "house");
        for sheet in ["icons", "walls", "roofs", "doors"] {
            assert!(refs.contains(&(RefKind::Texture, sheet.to_string())), "{sheet} in {refs:?}");
        }
        let mut config = ProjectConfig::new("t");
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Texture, "doors", "house_doors"), 1);
        assert_eq!(db.props[0].building.as_ref().unwrap().openings[0].picture.texture, "house_doors");
    }

    /// A joined building travels with the one it is joined to and follows its rename.
    #[test]
    fn joined_buildings_travel_and_follow_renames() {
        use crate::defs::{BuildingShape, Join, PropDef};
        let mut db = Database::default();
        let joined = |other: &str| Some(BuildingShape { joins: vec![Join { prop: other.into(), at: [0.0, 160.0] }], ..Default::default() });
        db.props.push(PropDef { id: "hall".into(), building: joined("wing"), ..Default::default() });
        db.props.push(PropDef { id: "wing".into(), building: joined("hall"), ..Default::default() });
        db.reindex();
        assert!(db.refs_of(RefKind::Prop, "hall").contains(&(RefKind::Prop, "wing".to_string())));
        let mut config = ProjectConfig::new("t");
        assert!(rename_in_db(&mut db, &mut config, RefKind::Prop, "wing", "east_wing") >= 1);
        assert_eq!(db.props[0].building.as_ref().unwrap().joins[0].prop, "east_wing");
    }

    /// A stat block's spells follow a spell's rename, but don't travel with the character.
    #[test]
    fn stat_block_spells_follow_renames() {
        use crate::srd::{StatBlock, StatSpell, StatSpellcasting};
        let mut db = Database::default();
        let cast = StatSpellcasting { spells: vec![StatSpell { spell: "sacred-flame".into(), ..Default::default() }], ..Default::default() };
        db.characters.push(crate::defs::CharacterDef { stats: Some(StatBlock { spellcasting: Some(cast), ..Default::default() }), ..crate::defs::CharacterDef::fresh("cultist") });
        db.reindex();
        assert!(db.refs_of(RefKind::Character, "cultist").iter().all(|(k, _)| *k != RefKind::Spell));
        let mut config = ProjectConfig::new("t");
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Spell, "sacred-flame", "holy-flame"), 1);
        assert_eq!(db.characters[0].stats.as_ref().unwrap().spellcasting.as_ref().unwrap().spells[0].spell, "holy-flame");
    }

    /// The kinds' files are the defs files in order (`parse_defs` / `save_defs` rely on it).
    /// The ids renames didn't follow until 0.36.2 (a class's always prepared spells, a quest an
    /// event starts, a subrace's race, a schedule's map…): renamed with what they name, and not
    /// carried as dependencies (what a library asset brings is as it was).
    #[test]
    fn spells_quests_races_and_schedules_follow_renames() {
        use crate::classes::{ClassDef, ClassFeature, FeatureEffect};
        let mut db = Database::default();
        let feature = ClassFeature { id: "domain".into(), effects: vec![FeatureEffect::AlwaysPrepared { spells: vec!["bless".into()] }], ..Default::default() };
        db.classes.push(ClassDef { id: "cleric".into(), features: vec![feature], ..Default::default() });
        db.races.push(crate::races::RaceDef { id: "hill-dwarf".into(), parent: "dwarf".into(), ..Default::default() });
        let start = Action::Quest { quest: "rats".into(), op: crate::quest::QuestOp::Start, stage: 0 };
        let knows = Condition::new(Cond::KnowsSpell { spell: "bless".into() });
        db.props.push(crate::defs::PropDef { id: "altar".into(), triggers: vec![Trigger { conditions: vec![knows], actions: vec![start], ..Trigger::new(TriggerOn::Interact) }], ..Default::default() });
        db.reindex();
        assert!(db.refs_of(RefKind::Prop, "altar").is_empty(), "no dependencies: {:?}", db.refs_of(RefKind::Prop, "altar"));
        let mut config = ProjectConfig::new("t");
        config.rules.camp_item = "bedroll".into();
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Spell, "bless", "blessing"), 2);
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Quest, "rats", "cellar_rats"), 1);
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Race, "dwarf", "mountain_folk"), 1);
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Item, "bedroll", "blanket"), 1);
        assert_eq!(db.classes[0].features[0].effects[0], FeatureEffect::AlwaysPrepared { spells: vec!["blessing".into()] });
        assert_eq!(db.props[0].triggers[0].conditions[0].cond, Cond::KnowsSpell { spell: "blessing".into() });
        assert!(matches!(&db.props[0].triggers[0].actions[0], Action::Quest { quest, .. } if quest == "cellar_rats"));
        assert_eq!((db.races[0].parent.as_str(), config.rules.camp_item.as_str()), ("mountain_folk", "blanket"));
        let mut map = Map::new("village", 4, 4);
        let mut baker = crate::entity::EntityInstance::new(1, crate::entity::EntityKind::Character, "baker", 0.0, 0.0);
        baker.schedule.push(crate::entity::ScheduleStop { map: "bakery".into(), ..crate::entity::ScheduleStop::new(8.0, 1, 1) });
        map.entities.push(baker);
        assert_eq!(rename_in_map(&mut map, RefKind::Map, "bakery", "bakehouse"), 1);
        assert_eq!(map.entities[0].schedule[0].map, "bakehouse");
    }

    #[test]
    fn kinds_match_the_defs_files() {
        assert_eq!(RefKind::DEFS.map(|k| k.file().unwrap()), crate::project::DEFS);
        assert!(RefKind::ALL.iter().filter(|k| k.is_def()).eq(RefKind::DEFS.iter()));
        assert_eq!(RefKind::parse("Items"), Some(RefKind::Item));
        assert_eq!(RefKind::parse("npc"), Some(RefKind::Character));
        assert_eq!(RefKind::parse(" sprite sheets "), Some(RefKind::Texture));
        assert_eq!(RefKind::parse("maps"), Some(RefKind::Map));
        assert_eq!(RefKind::parse("dragon"), None);
        for k in RefKind::ALL {
            assert_eq!(RefKind::parse(k.name()), Some(k), "{k:?} round-trips");
        }
    }
    use crate::entity::EntityInstance;
    use crate::map::{EdgeLink, Zone};

    #[test]
    fn renames_items_everywhere() {
        let mut m = Map::new("village", 4, 4);
        let mut e = EntityInstance::new(1, EntityKind::Item, "key", 0.0, 0.0);
        e.triggers.push(Trigger {
            on: TriggerOn::UseItem { item: "key".into() },
            conditions: vec![Condition::new(Cond::HasItem { item: "key".into(), count: 1 })],
            actions: vec![Action::If {
                conditions: vec![],
                then: vec![Action::TakeItem { item: "key".into(), count: 1 }],
                otherwise: vec![Action::GiveItem { item: "coin".into(), count: 1 }],
            }],
            once: false,
        });
        m.entities.push(e);
        let mut chest = EntityInstance::new(3, EntityKind::Prop, "chest", 0.0, 0.0);
        chest.container = Some(crate::defs::ContainerSpec {
            items: vec![crate::inventory::ItemStack::new("key", 1), crate::inventory::ItemStack::new("coin", 5)],
            ..Default::default()
        });
        m.entities.push(chest);
        // A prop with the same id must not be touched.
        m.entities.push(EntityInstance::new(2, EntityKind::Prop, "key", 0.0, 0.0));
        assert_eq!(rename_in_map(&mut m, RefKind::Item, "key", "gate_key"), 5);
        let items = &m.entities[1].container.as_ref().unwrap().items;
        assert_eq!((items[0].item.as_str(), items[1].item.as_str()), ("gate_key", "coin"));
        assert_eq!(m.entities[0].def, "gate_key");
        assert_eq!(m.entities[2].def, "key");
        let t = &m.entities[0].triggers[0];
        assert_eq!(t.on, TriggerOn::UseItem { item: "gate_key".into() });
        let Action::If { then, otherwise, .. } = &t.actions[0] else { panic!() };
        assert_eq!(then[0], Action::TakeItem { item: "gate_key".into(), count: 1 });
        assert_eq!(otherwise[0], Action::GiveItem { item: "coin".into(), count: 1 });
    }

    #[test]
    fn renames_characters_in_defeated_conditions() {
        let mut m = Map::new("village", 4, 4);
        m.triggers.push(Trigger {
            on: TriggerOn::MapEnter,
            conditions: vec![Condition::new(Cond::Defeated { character: "slime".into(), op: crate::events::CmpOp::Ge, count: 3 })],
            actions: vec![],
            once: false,
        });
        assert_eq!(rename_in_map(&mut m, RefKind::Character, "slime", "jelly"), 1);
        assert_eq!(m.triggers[0].conditions[0].cond, Cond::Defeated { character: "jelly".into(), op: crate::events::CmpOp::Ge, count: 3 });
    }

    #[test]
    fn renames_reach_structures() {
        let mut db = Database::default();
        let mut e = EntityInstance::new(0, EntityKind::Prop, "chest", 0.0, 0.0);
        e.container = Some(crate::defs::ContainerSpec { items: vec![crate::inventory::ItemStack::new("key", 1)], ..Default::default() });
        db.structures.push(crate::defs::StructureDef { id: "hut".into(), materials: vec!["grass".into()], decor_defs: vec!["oak".into()], entities: vec![e], ..Default::default() });
        let mut cfg = ProjectConfig::new("t");
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Material, "grass", "lawn"), 1);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Prop, "oak", "elm"), 1);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Prop, "chest", "box"), 1);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Item, "key", "gate_key"), 1);
        let d = &db.structures[0];
        assert_eq!((d.materials[0].as_str(), d.decor_defs[0].as_str(), d.entities[0].def.as_str()), ("lawn", "elm", "box"));
        let mut refs = refs_of_structure(d);
        refs.sort();
        refs.dedup();
        assert_eq!(refs, vec![(RefKind::Item, "gate_key".to_string()), (RefKind::Prop, "box".to_string()), (RefKind::Prop, "elm".to_string()), (RefKind::Material, "lawn".to_string())]);
    }

    #[test]
    fn renames_maps_sheets_and_config() {
        let mut m = Map::new("forest", 4, 4);
        m.edges.west = Some(EdgeLink::new("village"));
        m.zones.push(Zone {
            uid: 1,
            name: "p".into(),
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            kind: ZoneKind::Portal { target_map: "village".into(), target_spawn: "s".into(), by_door: false },
            triggers: vec![],
            loot: None,
            shape: Default::default(),
        });
        assert_eq!(rename_in_map(&mut m, RefKind::Map, "village", "town"), 2);
        assert_eq!(m.edges.west.as_ref().unwrap().target_map, "town");

        let mut db = Database::default();
        db.items.push(ItemDef { id: "coin".into(), name: "Coin".into(), icon: "icons/items/items_0.png".into(), ..Default::default() });
        let mut cfg = ProjectConfig {
            name: "p".into(),
            engine_version: String::new(),
            id: String::new(),
            format: 0,
            tile_size: 32,
            start_map: "village".into(),
            start_spawn: "s".into(),
            player: "hero".into(),
            battle_music: String::new(),
            sfx: Default::default(),
            inventory_size: 24,
            creation: Default::default(),
        day_minutes: 24.0, start_hour: 8.0,
        skills: Default::default(),
        rules: Default::default(),
        progression: Default::default(),
        dialog_portraits: true,
        auto_emotions: true,
        party_size: 4,
        party_building: Default::default(),
        kill_standing: 1,
        kill_standing_seen: 5,
        corpse_minutes: 90,
        ground_loot_hours: 24,
        factions: Default::default(),
        hooks: Vec::new(),
        plugins: Vec::new(),
        player_portrait: Default::default(),
        language: "en".into(),
        languages: vec![],
        eight_facings: true,
        shadow_softness: 1.0,
        loading_sign: Default::default(),
        map_titles: [("village".to_string(), "Emberbrook".to_string())].into(),
        fonts: crate::fonts::FontRoles { ui: "mono".into(), fallback: vec!["cjk".into()], ..Default::default() },
        skin: "wood".into(),
        title: Default::default(),
        menu: Default::default(),
        action_bar: Vec::new(),
        credits: String::new(),
        srd: false,
        };
        cfg.sfx.pickup = "blip".into();
        // (An icon is a file of its own: a sheet's rename leaves it.)
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Texture, "items", "icons"), 0);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Map, "village", "town"), 2);
        assert_eq!(cfg.start_map, "town");
        assert_eq!(cfg.map_titles.get("town").map(String::as_str), Some("Emberbrook"));
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Sound, "blip", "ding"), 1);
        assert_eq!(cfg.sfx.pickup, "ding");
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Font, "cjk", "noto"), 1);
        assert_eq!(cfg.fonts.fallback, vec!["noto".to_string()]);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Font, "mono", "pixel"), 1);
        assert_eq!(cfg.fonts.resolve(crate::fonts::Role::Dialog), "pixel");
        // Skins: the project's choice, and the sheets of a skin's pictures.
        let pic = crate::skin::NineSlice::new("ui_wood");
        db.skins.push(crate::skin::SkinDef { id: "wood".into(), frame: Some(pic.clone()), cursor: Some(pic), ..Default::default() });
        assert_eq!(refs_of_skin(&db.skins[0]), vec![(RefKind::Texture, "ui_wood".to_string())]);
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Skin, "wood", "oak"), 1);
        assert_eq!(cfg.skin, "oak");
        assert_eq!(rename_in_db(&mut db, &mut cfg, RefKind::Texture, "ui_wood", "ui_oak"), 2);
        assert_eq!(db.skins[0].cursor.as_ref().unwrap().texture, "ui_oak");
    }

    #[test]
    fn characters_refer_to_their_model_and_items() {
        use crate::defs::{Appearance, CharacterDef, EquipSlot};
        use crate::inventory::ItemStack;
        let mut c: CharacterDef = ron::from_str(r#"(id: "npc", name: "Npc")"#).unwrap();
        c.appearance = Appearance { model: "farmer".into(), colors: [("hair".to_string(), [9, 9, 9])].into(), ..Default::default() };
        *c.equipment.slot_mut(EquipSlot::Clothing) = Some(ItemStack::new("tunic", 1));
        *c.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
        c.inventory = vec![ItemStack::new("apple", 2)];
        let refs = refs_of_character(&c);
        for want in [(RefKind::Model, "farmer"), (RefKind::Item, "tunic"), (RefKind::Item, "sword"), (RefKind::Item, "apple")] {
            assert!(refs.contains(&(want.0, want.1.to_string())), "{want:?} in {refs:?}");
        }
        // Renames follow into the model, equipment and carried items.
        let mut db = crate::defs::Database { characters: vec![c], ..Default::default() };
        let mut cfg = crate::project::ProjectConfig::new("x");
        rename_in_db(&mut db, &mut cfg, RefKind::Model, "farmer", "farmer_m");
        rename_in_db(&mut db, &mut cfg, RefKind::Item, "apple", "pear");
        rename_in_db(&mut db, &mut cfg, RefKind::Item, "tunic", "shirt");
        let c = &db.characters[0];
        assert_eq!(c.appearance.model, "farmer_m");
        assert_eq!(c.appearance.colors["hair"], [9, 9, 9]);
        assert_eq!(c.equipment.item(EquipSlot::Clothing), Some("shirt"));
        assert_eq!(c.inventory[0].item, "pear");
    }

    #[test]
    fn portraits_are_files_no_rename_of_a_sheet_reaches() {
        use crate::defs::CharacterDef;
        let mut c: CharacterDef = ron::from_str(r#"(id: "elder", name: "Elder")"#).unwrap();
        assert!(c.portrait.is_empty() && c.moods.is_empty(), "old characters have none");
        c.portrait = "icons/portraits/elder.png".into();
        c.moods.insert("worried".into(), "icons/portraits/elder_worried.png".into());
        // (Library export carries them as files: `library::asset_files`, tested there.)
        assert!(!refs_of_character(&c).iter().any(|(k, _)| *k == RefKind::Texture));
        let mut db = crate::defs::Database { characters: vec![c], ..Default::default() };
        let mut config = ProjectConfig { player_portrait: "icons/portraits/player.png".into(), ..ProjectConfig::new("t") };
        assert_eq!(rename_in_db(&mut db, &mut config, RefKind::Texture, "faces", "portraits"), 0);
    }

}
