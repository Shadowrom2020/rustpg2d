//! Drawing characters: every character is a 3D model rendered with its gear into an image
//! (`render/model.rs`). [`Game::look`] says which: the character's model; a look of an older
//! project that names a figure plays the model of the same id; anything else is the mannequin.

use gfx::prelude::*;

use super::Game;
pub(super) use crate::render::character::Anim;
use crate::defs::Appearance;
use crate::entity::Facing;
pub(super) use crate::render::model::Gear;
use crate::render::model::{Cell, PoseReq};
use crate::state::Equipment;

impl Game {
    /// What a look is drawn as: its model, else the model named like its (old) figure, else the
    /// mannequin.
    pub(super) fn look(&self, a: &Appearance) -> Appearance {
        self.assets.models.look_of(a)
    }

    /// Size of a character: its race's (trolls are bigger; races list their models) times its own
    /// (the definition's *Size*). (Not loading its model: entering a map builds every character
    /// with its definition's look, which a placed one may not show.)
    pub(super) fn look_size(&self, a: &Appearance) -> f32 {
        self.project.db.body_size(self.assets.models.look_model(a)) * a.scale()
    }

    /// The rendered pose of a character (None: not rendered yet, or no model at all).
    pub(super) fn model_cell(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim)) -> Option<Cell> {
        self.model_cell_turned(a, gear, pose, 0)
    }

    /// [`Self::model_cell`] turned a further eighth (`turn`: -1, 0, 1; see `diagonal_turn`).
    pub(super) fn model_cell_turned(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim), turn: i8) -> Option<Cell> {
        self.model_cell_at(a, gear, pose, turn, gfx::time::get_time() as f32)
    }

    /// [`Self::model_cell_turned`] with looping clips at `now` seconds of their clock (a character
    /// at work: its stroke clock, `Game::work_clock`).
    pub(super) fn model_cell_at(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim), turn: i8, now: f32) -> Option<Cell> {
        let a = &self.look(a);
        let (anim, time, once) = self.assets.models.clip_req(&self.project.db, a, gear, pose.1, now);
        let req = PoseReq { look: a, gear, anim: &anim, time, once, facing: pose.0, turn, bust: false };
        self.assets.models.pose(&self.project.db, &req)
    }

    /// How far a walker is drawn turned from its facing: an eighth towards the diagonal it walks
    /// along (`ProjectConfig::eight_facings`), else none.
    pub(super) fn walk_turn(&self, body: &super::Body, anim: Anim) -> i8 {
        // (The walks of what is held, `walk_carry` and `walk_spear`, turn as the plain walk does.)
        if !self.project.config.eight_facings || !body.moving || !matches!(anim, Anim::Walking(_) | Anim::Extra("walk_carry" | "walk_spear" | "run", _)) {
            return 0;
        }
        crate::render::model::diagonal_turn(body.facing, body.heading)
    }

    /// A character's portrait render (head and shoulders, front).
    pub(super) fn model_bust(&self, a: &Appearance) -> Option<Cell> {
        let a = &self.look(a);
        let req = PoseReq { look: a, gear: &Gear::default(), anim: "idle", time: 0.0, once: true, facing: Facing::Down, turn: 0, bust: true };
        self.assets.models.pose(&self.project.db, &req)
    }

    /// Whether a character's model has a clip for `anim` ("sit", "attack"…).
    pub(super) fn has_anim(&self, a: &Appearance, anim: &str) -> bool {
        self.assets.models.has_anim(&self.look(a).model, anim)
    }

    /// Draws a character with its bottom-center at `feet`. Returns false if nothing could be
    /// drawn (not rendered yet). `pose` = facing and what it does (walk frame, idle, attack, hurt).
    pub(super) fn draw_character(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim), feet: Vec2, tint: Color) -> bool {
        self.draw_character_turned(a, gear, pose, 0, feet, tint)
    }

    /// [`Self::draw_character`] turned a further eighth (see [`Self::walk_turn`]).
    pub(super) fn draw_character_turned(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim), turn: i8, feet: Vec2, tint: Color) -> bool {
        let Some(cell) = self.model_cell_turned(a, gear, pose, turn) else { return false };
        self.assets.models.draw(&cell, feet, self.look_size(a), tint);
        true
    }

    /// [`Self::draw_character`] with looping clips at `now` seconds of their clock ([`Self::model_cell_at`]).
    pub(super) fn draw_character_at(&self, a: &Appearance, gear: &Gear, pose: (Facing, Anim), now: f32, feet: Vec2, tint: Color) -> bool {
        let Some(cell) = self.model_cell_at(a, gear, pose, 0, now) else { return false };
        self.assets.models.draw(&cell, feet, self.look_size(a), tint);
        true
    }

    /// What a character holds: its weapon (or the tool it uses), its left-hand item, a carried prop.
    pub(super) fn character_gear(&self, eq: &Equipment, carrying: &str, tool: Option<&str>) -> Gear {
        Gear::of(eq, carrying, tool)
    }

    /// The far end of held item `item` (the tip of a fishing rod) of a character standing at
    /// `feet`, in the world; looping clips at `now` seconds of their clock ([`Self::model_cell_at`]).
    pub(super) fn held_tip(&self, a: &Appearance, feet: Vec2, gear: &Gear, (pose, now): ((Facing, Anim), f32), item: &str) -> Option<Vec2> {
        let cell = self.model_cell_at(a, gear, pose, 0, now)?;
        let size = self.look_size(a);
        cell.tips.iter().find(|(id, _)| id == item).map(|(_, p)| feet + (*p - cell.feet) / cell.px * size)
    }

    /// Whether a character swings its own attack (its model has an attack clip) instead of the
    /// weapon's swing picture.
    pub(super) fn figure_animates(&self, a: &Appearance) -> bool {
        self.has_anim(a, "attack")
    }

    /// Breathing frame (0 / 1) of a character standing still; `seed` keeps neighbours apart.
    fn breath(seed: u32) -> u32 {
        ((gfx::time::get_time() * 1.25 + (seed % 97) as f64 * 0.37) as u32) % 2
    }

    /// The clip a figure standing (`moving` false) or walking plays for what it holds, when its
    /// model has one: carrying a prop `carry` / `walk_carry` (the arms around it); out of combat
    /// with a long weapon in hand (a spear, a polearm: [`crate::defs::Weapon::long`]) `rest_spear`
    /// / `walk_spear` (held upright). Else None: the plain idle and walk.
    /// (`weapon`: the item in the right hand; `ready`: whether it fights.)
    fn held_anim(&self, a: &Appearance, carrying: &str, weapon: Option<&str>, ready: impl Fn() -> bool, moving: bool) -> Option<Anim> {
        let long = || weapon.and_then(|w| self.project.db.item(w)).and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.long);
        let (rest, walk) = if !carrying.is_empty() {
            ("carry", "walk_carry")
        } else if long() && !ready() {
            ("rest_spear", "walk_spear")
        } else {
            return None;
        };
        let name = if moving { walk } else { rest };
        self.has_anim(a, name).then_some(Anim::Extra(name, 0))
    }

    /// What the player shows: a strike, blocking, being hurt, sneaking, walking or breathing.
    pub(super) fn player_anim(&self) -> Anim {
        if let Some(a) = self.route_anim(crate::character::Who::HERO) {
            return a;
        }
        // A gathering stroke (felling, mining) plays over the swing it came with.
        if let Some(s) = self.gathering.stroke.as_ref().filter(|s| s.by.is_none()) {
            return s.anim();
        }
        let e = &self.loaded.entities.hero;
        if e.fighter.strike > 0.0 {
            let p = ((1.0 - e.fighter.strike / e.fighter.strike_len.max(0.05)).clamp(0.0, 1.0) * 1000.0) as u16;
            // (In a fight the whole clip, its blow when what it does is shown; outside one the blow lands on the key press.)
            return if self.combat.strike_whole { Anim::Blow(p) } else { Anim::Strike(p) };
        }
        if e.fighter.hurt > 0.0 || e.fighter.invuln > super::combat::HURT_INVULN - 0.25 {
            return Anim::Hurt;
        }
        // (Sneaking keeps its own clip.)
        let weapon = self.world.hero.equipment.item(crate::defs::EquipSlot::Weapon);
        let held = || self.player_appearance().and_then(|a| self.held_anim(&a, &self.world.person.carrying, weapon, || self.player_in_combat(), self.player().moving));
        if let Some(a) = (!(self.player().moving && self.sneaking())).then(held).flatten() {
            return a;
        }
        if self.player().moving {
            // Sneaking: the model's sneak clip, else the (slowed) walk.
            if self.sneaking() && self.player_appearance().is_some_and(|a| self.has_anim(&a, "sneak")) {
                return Anim::Extra("sneak", 0);
            }
            // Running (the fast pace): the model's run clip, else the walk.
            if self.hero_fast_pace() && self.player_appearance().is_some_and(|a| self.has_anim(&a, "run")) {
                return Anim::Extra("run", 0);
            }
            Anim::Walking((self.player().anim * 100.0) as u32)
        } else {
            Anim::Idle(Self::breath(0))
        }
    }

    /// The pose `who` is drawn in: the hero's by what the player does (the keys, a tool, a seat: [`Game::player_anim`]),
    /// anyone else's by what it does ([`Game::npc_anim`]).
    pub(super) fn who_anim(&self, who: super::who::Who) -> Anim {
        if who.is_hero() {
            return self.player_anim();
        }
        self.who_index(who).map_or(Anim::Idle(0), |i| self.npc_anim(i))
    }

    /// What character `i`'s frame shows: its attack, being hurt, walking or breathing.
    pub(super) fn npc_anim(&self, i: usize) -> Anim {
        // A clip of a move route plays over anything else.
        if let Some(a) = self.route_anim(self.loaded.entities[i].who()) {
            return a;
        }
        let e = &self.loaded.entities[i];
        // (A member walked alone gathering: its stroke, 0.44.)
        if let Some(s) = self.gathering.stroke.as_ref().filter(|s| s.by == Some(e.uid)) {
            return s.anim();
        }
        // (A character strikes only in fights: the whole clip.)
        if e.fighter.strike > 0.0 {
            let p = 1.0 - e.fighter.strike / e.fighter.strike_len.max(0.05);
            return Anim::Blow((p.clamp(0.0, 1.0) * 1000.0) as u16);
        }
        if e.fighter.hurt > 0.0 {
            return Anim::Hurt;
        }
        if let Some(a) = self.held_anim(&e.person.appearance, &e.person.carrying, self.gear_of(e).item(crate::defs::EquipSlot::Weapon), || self.npc_in_combat(i), e.body.moving) {
            return a;
        }
        if e.body.moving {
            Anim::Walking((e.body.anim * 100.0) as u32)
        } else {
            Anim::Idle(Self::breath(e.uid))
        }
    }

    /// `anims=` for `status`: the player's and every nearby character's animation.
    pub(super) fn anims_status(&self) -> Vec<String> {
        let ts = self.ts();
        // A diagonal walker's direction follows its animation: "walk@se".
        let dir = |body: &super::Body, anim: Anim| match self.walk_turn(body, anim) {
            0 => String::new(),
            t => format!("@{}", crate::render::model::compass(body.facing, t)),
        };
        // The animation the clip comes from when the equipment chose one ("strike>attack_2h").
        let chosen = |a: &Appearance, gear: &Gear, anim: Anim| {
            let look = self.look(a);
            let (name, _, _) = self.assets.models.clip_req(&self.project.db, &look, gear, anim, 0.0);
            let base = crate::render::model::anim_req(anim, 0.0).0;
            if name != base && matches!(base, "attack" | "idle" | "walk" | "block") { format!(">{name}") } else { String::new() }
        };
        let anim = self.player_anim();
        let me = self.player_appearance().map_or(String::new(), |a| chosen(&a, &self.player_gear(), anim));
        let mut out = vec![format!("player:{}{}{}", anim.name(), me, dir(self.player(), anim))];
        for (i, e) in self.loaded.entities.iter().enumerate() {
            if e.active && e.kind == crate::entity::EntityKind::Character && e.body.pos.distance(self.player().pos) < 8.0 * ts && e.routine.npc_seat.is_none() {
                let anim = self.npc_anim(i);
                let gear = self.thrown_back(e.who(), Gear { ready: self.npc_in_combat(i), ..self.character_gear(self.shown_gear(e), &e.person.carrying, self.activity_tool(i).as_deref()) });
                out.push(format!("{}:{}{}{}", if e.name.is_empty() { &e.def } else { &e.name }, anim.name(), chosen(&e.person.appearance, &gear, anim), dir(&e.body, anim)));
            }
        }
        out
    }

    /// `parts=` for `status`: the pieces the player's figure and those of the characters within 8
    /// tiles show, as `who:style+style` (hair, outfit, headwear…; a piece without a style by its
    /// id), on furniture as they sit or lie. Figures without pieces are left out.
    pub(super) fn parts_status(&self) -> Vec<String> {
        let db = &self.project.db;
        let line = |who: &str, a: &Appearance, gear: &Gear| -> Option<String> {
            let look = self.look(a);
            let parts = crate::render::model::parts_of(db, &look.model, &look, gear);
            let names: Vec<String> = parts.iter().map(|id| db.model(id).and_then(|m| m.part.as_ref()).map(|p| p.style.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| id.clone())).collect();
            (!names.is_empty()).then(|| format!("{who}:{}", names.join("+")))
        };
        let seated = |gear: Gear, pose: Option<crate::defs::Pose>| match pose {
            Some(p) => gear.on_furniture(db, p),
            None => gear,
        };
        let mut out: Vec<String> = self.player_appearance().and_then(|a| line("player", &a, &seated(self.player_gear(), self.furniture.seat.as_ref().map(|s| s.pose)))).into_iter().collect();
        let ts = self.ts();
        for (i, e) in self.loaded.entities.iter().enumerate() {
            if e.active && e.kind == crate::entity::EntityKind::Character && e.body.pos.distance(self.player().pos) < 8.0 * ts {
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                out.extend(line(who, &e.person.appearance, &seated(self.character_gear(self.shown_gear(e), &e.person.carrying, self.activity_tool(i).as_deref()), e.routine.npc_seat.as_ref().map(|s| s.pose))));
            }
        }
        out
    }

    /// `held=` for `status`: what the player and the characters within 8 tiles hold, as
    /// `who:item@hand` (`R`, `L`, `B` = both; a carried prop too), a sheathed weapon as
    /// `who:item@hip`, a slung two-handed one and a backpack as `who:item@back`.
    pub(super) fn held_status(&self) -> Vec<String> {
        let line = |who: &str, _a: &Appearance, gear: &Gear, pose: (Facing, Anim)| -> Vec<String> {
            let held = crate::hands::in_hands(&self.project.db, &gear.equipment(), &gear.carrying, None);
            // (Out of combat a one-handed weapon hangs at the hip: `@hip`.)
            let action = matches!(pose.1, Anim::Strike(_) | Anim::Blow(_) | Anim::Windup(_) | Anim::Swing(_) | Anim::Block(_) | Anim::Attack(_));
            // (A second weapon, the left hand's, at the other hip: `@hipL`.)
            let db = &self.project.db;
            let hips = if action { [None, None] } else { [crate::render::model::sheathed(db, gear, "idle"), crate::render::model::sheathed_offhand(db, gear, "idle")] };
            // (A two-handed one slung across the back: `@back`, as a backpack.)
            let slung = if action { None } else { crate::render::model::slung(db, gear, "idle") };
            let mut out: Vec<String> = held
                .into_iter()
                .map(|h| {
                    let left = h.hand == crate::hands::Hand::Left;
                    match hips[usize::from(left)] {
                        Some(id) if id == h.id => format!("{who}:{}@hip{}", h.id, if left { "L" } else { "" }),
                        _ if slung == Some(h.id.as_str()) => format!("{who}:{}@back", h.id),
                        _ => format!("{who}:{}@{}", h.id, &format!("{:?}", h.hand)[..1]),
                    }
                })
                .collect();
            out.extend(gear.back.as_ref().map(|b| format!("{who}:{b}@back")));
            out
        };
        let mut out = match self.player_appearance() {
            Some(a) => line("player", &a, &self.player_gear(), (self.player().facing, self.player_anim())),
            None => Vec::new(),
        };
        let ts = self.ts();
        // (Near the hero, or near the member walked alone, whom the view follows.)
        let walked = self.walked_body().pos;
        for (i, e) in self.loaded.entities.iter().enumerate() {
            if e.active && e.kind == crate::entity::EntityKind::Character && (e.body.pos.distance(self.player().pos) < 8.0 * ts || e.body.pos.distance(walked) < 8.0 * ts) {
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                let gear = self.thrown_back(e.who(), Gear { ready: self.npc_in_combat(i), ..self.character_gear(self.shown_gear(e), &e.person.carrying, self.activity_tool(i).as_deref()) });
                out.extend(line(who, &e.person.appearance, &gear, (e.body.facing, self.npc_anim(i))));
            }
        }
        out
    }

    /// Draws a character's front idle frame scaled into `dest` (the creator, windows), with what
    /// it holds.
    pub(super) fn draw_character_in(&self, a: &Appearance, gear: &Gear, dest: Rect) {
        // (A close view: its textures at full detail, `render::detail`.)
        self.assets.models.set_close(true);
        if let Some(cell) = self.model_cell(a, gear, (Facing::Down, Anim::Idle(0))) {
            self.assets.models.draw_in(&cell, dest, WHITE);
        }
        self.assets.models.set_close(false);
    }

    /// What the player holds (fishing: the rod instead of the weapon; carrying a prop).
    pub(super) fn player_gear(&self) -> Gear {
        if self.world.hero.shape.is_some() {
            return Gear::default();
        }
        // (A weapon thrown is seen in the hand until it leaves it: `shown.rs`.)
        self.thrown_back(super::who::Who::HERO, Gear { ready: self.player_in_combat(), ..self.character_gear(&self.world.hero.equipment, &self.world.person.carrying, self.player_tool_in_use().as_deref()) })
    }

    /// World size of a character's frame (32 x 48 without any model).
    pub(super) fn character_frame_size(&self, a: &Appearance) -> (f32, f32) {
        self.assets.models.frame_size(&self.look(a).model).unwrap_or((32.0, 48.0))
    }

    /// The player's model: the creator's choice, else the player definition's.
    pub(super) fn player_appearance(&self) -> Option<Appearance> {
        // (In a beast's shape: the beast.)
        if let Some(d) = self.world.hero.shape.as_ref().and_then(|s| self.project.db.character(&s.form)) {
            return Some(d.appearance.clone());
        }
        let def = self.project.db.character(&self.project.config.player);
        if let Some(a) = &self.world.person.appearance {
            // (The creator chooses model and colours; the size is the player character's.)
            return Some(Appearance { size: def.map_or(0, |d| d.appearance.size), ..a.clone() });
        }
        def.map(|d| d.appearance.clone())
    }
}

impl Game {
    /// What a character is drawn wearing and holding: its equipment, nothing while a party member is in its Wild Shape
    /// (drawn as the beast, 0.44; its gear stays its own).
    pub(super) fn shown_gear<'a>(&'a self, e: &'a super::RtEntity) -> &'a crate::state::Equipment {
        static NONE: std::sync::OnceLock<crate::state::Equipment> = std::sync::OnceLock::new();
        if e.companion.as_ref().is_some_and(|l| l.own_look.is_some()) {
            NONE.get_or_init(Default::default)
        } else {
            self.gear_of(e)
        }
    }
}
