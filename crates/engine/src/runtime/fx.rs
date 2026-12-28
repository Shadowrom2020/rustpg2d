//! Scripted visual effects: sprites that fly to a point and then call a script function
//! (`fly`, the Fly action), and animations played once (`effect`, the Effect action), both
//! optionally glowing; timed lights at a point (Light at point) and area healing (Heal area).
//! Positions in the actions / scripts are tile coordinates.

use gfx::prelude::*;

use super::Game;
use crate::defs::LightSpec;
use crate::events::FxSprite;
use crate::light::Light;

/// What flies, flashes and glows for a moment over the map.
#[derive(Default)]
pub(super) struct Effects {
    /// Short-lived visual effects: (position, age).
    pub(super) puffs: Vec<(Vec2, f32)>,
    /// Shots and thrown things in the air (`combat.rs`).
    pub(super) projectiles: Vec<super::Projectile>,
    /// Scripted effects (Fly / Effect actions).
    pub(super) scripted: Vec<Fx>,
    /// Animation assets playing (`animations.rs`) and the target flashes they started.
    pub(super) anims: Vec<super::animations::AnimRun>,
    pub(super) tint_flashes: Vec<super::animations::TintFlash>,
    /// Lights at a point for a while (Light at point action).
    pub(super) lights: Vec<TimedLight>,
}

impl Effects {
    /// Another map is entered: what flew and glowed over the one before is gone.
    pub(super) fn entering_map(&mut self) {
        *self = Effects::default();
    }
}

pub(super) struct Fx {
    sprite: FxSprite,
    /// World pixels (the sprite's center).
    pos: Vec2,
    age: f32,
    kind: FxKind,
}

/// How far (tiles) the ball of a rolling area shines (Flaming Sphere: bright 20 ft, dim 20 ft more).
const BALL_LIGHT: f32 = 6.0;

/// A light at a point for a while (`light_at`).
pub(super) struct TimedLight {
    pos: Vec2,
    spec: LightSpec,
    pub(super) left: f32,
}

enum FxKind {
    /// Flies to `target` (world pixels) at `speed` pixels per second, then calls `function`
    /// with `tile` (the target in tile coordinates as given). `lift`: where it is drawn from its
    /// ground point at the start (the hero's hand: the upright drawing's offset there) and at
    /// `target` (on a deck, its top), `len` the way between.
    Fly { target: Vec2, tile: Vec2, speed: f32, function: String, lift: (Vec2, Vec2), len: f32 },
    /// Plays its frames once.
    Once,
}

impl Game {
    /// Number of frames of an effect sprite.
    fn fx_frames(&self, s: &FxSprite) -> u32 {
        if s.first == 0 && s.last == 0 {
            self.assets.sheets.get(&s.texture).map_or(1, |t| t.count.max(1))
        } else {
            s.last.saturating_sub(s.first) + 1
        }
    }

    /// Where spells leave the player (about chest height).
    pub(super) fn cast_origin(&self) -> Vec2 {
        self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0 + 2.0)
    }

    /// Sends an animated sprite from the player to tile point `tile`; `function(x, y)` runs when
    /// it arrives.
    /// Applies a sprite's named animation (`FxSprite::tag`) from its sheet's tags.
    fn resolve_tag(&self, mut sprite: FxSprite) -> FxSprite {
        if !sprite.tag.is_empty() {
            match self.project.db.texture(&sprite.texture).and_then(|d| d.tags.iter().find(|t| t.name == sprite.tag)) {
                Some(t) => (sprite.first, sprite.last, sprite.fps) = (t.first, t.last.max(t.first), t.fps.max(0.1)),
                None => crate::say!(Fx, "sheet '{}' has no animation '{}'", sprite.texture, sprite.tag),
            }
        }
        sprite
    }

    pub(super) fn spawn_fly(&mut self, sprite: FxSprite, tile: Vec2, speed_tiles: f32, function: String) {
        let sprite = self.resolve_tag(sprite);
        if !self.assets.sheets.contains_key(&sprite.texture) {
            crate::say!(Fx, "fly: unknown sprite sheet '{}'", sprite.texture);
        }
        let ts = self.ts();
        let origin = self.cast_origin();
        let target = tile * ts;
        if let Some(f) = crate::entity::Facing::from_vec(target.x - origin.x, target.y - origin.y) {
            self.player_mut().facing = f;
        }
        // Drawn from the hero's hand (its way over the ground and so its time as before), down to the
        // ground, or a deck's top, at the target.
        let (hand, _) = self.body_points(super::who::Who::HERO, false);
        let h = crate::render::iso::HEIGHT;
        let lift = (crate::render::iso::lay(hand.ground - origin) - vec2(0.0, hand.height * h), vec2(0.0, -self.deck_height(target) * h));
        let kind = FxKind::Fly { target, tile, speed: speed_tiles.max(0.5) * ts, function, lift, len: (target - origin).length() };
        self.effects.scripted.push(Fx { sprite, pos: origin, age: 0.0, kind });
    }

    /// Plays an animated sprite once, centered on tile point `tile` (an animation asset when
    /// the sheet names one).
    pub(super) fn spawn_effect(&mut self, sprite: FxSprite, tile: Vec2) {
        if self.play_animation(&sprite.texture, tile * self.ts(), None) {
            return;
        }
        let sprite = self.resolve_tag(sprite);
        if !self.assets.sheets.contains_key(&sprite.texture) {
            crate::say!(Fx, "effect: unknown sprite sheet '{}'", sprite.texture);
        }
        let pos = tile * self.ts();
        // Explosions and the like can shake the screen (a bit harder than a hit).
        self.shake_screen(sprite.shake, 1.3);
        self.effects.scripted.push(Fx { sprite, pos, age: 0.0, kind: FxKind::Once });
    }

    /// A light at `pos` (world pixels) for `seconds`; it fades out during its last second.
    pub(super) fn light_at(&mut self, pos: Vec2, radius: f32, seconds: f32, color: [u8; 3], flicker: bool) {
        self.effects.lights.push(TimedLight { pos, spec: LightSpec::new(radius.max(0.1), color, flicker), left: seconds.max(0.05) });
    }

    /// Heals the player and friendly characters (not hostile ones) within `radius` tiles of
    /// `center` (world pixels).
    pub(super) fn heal_area(&mut self, center: Vec2, radius: f32, amount: i32) {
        let r = radius.max(0.5) * self.ts();
        if self.player().pos.distance(center) <= r {
            self.heal(amount);
        }
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if e.active && !e.hostile && e.max_hp > 0 && e.body.pos.distance(center) <= r {
                let target = e.name.clone();
                let amount = self.heal_hook(&target, amount);
                self.gain_hp(self.loaded.entities[i].who(), amount);
                self.companion_healed(i);
            }
        }
    }

    /// Tells the script engine where the player is (player_x() / player_y() / ...).
    /// Gives the script host what scripts read about the player and the characters; called right
    /// before a script runs (not every frame: it clones every character's name).
    pub(super) fn sync_script_player(&mut self) {
        let ts = self.ts();
        let info = crate::script::PlayerInfo { x: self.player().pos.x / ts, y: self.player().pos.y / ts, max_hp: self.player_max_hp(), facing: self.player().facing, weather: self.weather(), wind: self.wind(), pose: self.pose_name().into(), sleeping: self.sleeping(), faction: self.player_faction(), sneaking: self.sneaking(), walking: self.walking_status(), armor_class: self.armor_class(), hit_dice: self.hit_dice_count(super::who::Who::HERO).0, attuner: self.attuner(super::who::Who::HERO), combat_round: self.fight.as_ref().map_or(0, |c| c.round), carried: self.carried_weight(), spell_dc: self.spell_dc(super::who::Who::HERO), capacity: self.hero_capacity(), members: self.members_carry(), party: self.party_blocks(), features: self.who_features(super::who::Who::HERO), resources: self.hero_uses(), slots: {
            let (max, left) = (self.slot_max(super::who::Who::HERO), self.slots_left(super::who::Who::HERO));
            std::array::from_fn(|k| (max[k], left[k]))
        }, prepared: self.prepared_of(super::who::Who::HERO), preparable: self.preparable(super::who::Who::HERO), prepare_max: self.prepare_max(super::who::Who::HERO) + { let always = self.always_prepared(super::who::Who::HERO); self.prepared_of(super::who::Who::HERO).iter().filter(|s| always.contains(s)).count() } };
        self.scripts.set_player(info);
        self.scripts.set_party_max(self.party_max());
        let leads = self.lead_options();
        self.scripts.set_leads(leads);
        let chars = self.loaded.entities.iter().filter(|e| e.active && e.max_hp > 0).map(|e| (e.uid, e.name.clone(), self.hp_of(e))).collect();
        self.scripts.set_characters(chars);
        let factions = self.loaded.entities.iter().filter(|e| e.kind == crate::entity::EntityKind::Character).map(|e| (e.uid, e.name.clone(), self.faction_id(e))).collect();
        self.scripts.set_character_factions(factions);
        let blocks = self.loaded.entities.iter().filter_map(|e| Some((e.uid, e.name.clone(), self.stat_block(e)?.clone()))).collect();
        let conds = self.loaded.entities.iter().filter(|e| !self.effects_of(e).is_empty()).map(|e| (e.uid, e.name.clone(), self.effects_of(e).to_vec())).collect();
        self.scripts.set_npc_conditions(conds);
        self.scripts.set_stat_blocks(blocks);
        let locks = self.lock_list();
        self.scripts.set_locks(locks);
        let objects = (0..self.loaded.entities.len()).filter_map(|i| self.object_hp(i).map(|(hp, _)| (self.loaded.entities[i].uid, self.loaded.entities[i].name.clone(), hp))).collect();
        self.scripts.set_objects(objects);
        let traps = self.trap_list();
        self.scripts.set_traps(traps);
        self.sync_things();
        let merchants = self.merchant_stock();
        self.scripts.set_merchants(merchants);
        let bottom = self.loaded.entities.iter().filter(|e| e.active && e.lying.in_chasm.is_some()).map(|e| (e.uid, e.name.clone())).collect();
        self.scripts.set_chasms(bottom, self.loaded.chasms.clone(), self.loaded.bridged.clone());
        let casters = (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].kind == crate::entity::EntityKind::Character)
            .map(|i| (self.loaded.entities[i].uid, self.loaded.entities[i].name.clone(), self.npc_spell_list(i)))
            .filter(|c| !c.2.is_empty())
            .collect();
        self.scripts.set_casters(casters);
    }

    /// What stands on the map, for the script function `near()`.
    fn sync_things(&mut self) {
        use crate::entity::EntityKind;
        let ts = self.ts();
        let thing = |e: &super::RtEntity| crate::script::Thing {
            uid: e.uid,
            kind: match e.kind {
                _ if e.lying.corpse.is_some() => "corpse",
                EntityKind::Character => "character",
                EntityKind::Prop => "prop",
                EntityKind::Item => "item",
            },
            def: e.def.clone(),
            at: [e.body.pos.x / ts, e.body.pos.y / ts],
            hostile: e.hostile,
            party: self.in_party(e.who()),
            alive: e.max_hp <= 0 || self.hp_of(e) > 0,
            state: e.state,
        };
        // (A corpse is an inactive entity: it lies there all the same.)
        let things = self.loaded.entities.iter().filter(|e| e.active || e.lying.corpse.is_some()).map(thing).collect();
        let db = &self.project.db;
        self.scripts.set_things(things, |t| match t.kind {
            "character" | "corpse" => db.character(&t.def).map(|d| crate::script::ThingKind {
                title: d.name.clone(),
                creature_type: d.stats.as_ref().map_or(String::new(), |b| b.creature_type.to_ascii_lowercase()),
                mind: d.stats.as_ref().map_or(10, |b| b.abilities.score(crate::srd::Ability::Int)),
                ..Default::default()
            }),
            // (The state it is placed in counts as one: a street lamp's "lit".)
            "prop" => db.prop(&t.def).map(|d| crate::script::ThingKind { title: d.name.clone(), states: std::iter::once(d.default_state.clone()).chain(d.states.iter().map(|s| s.name.clone())).collect(), ..Default::default() }),
            _ => db.item(&t.def).map(|d| crate::script::ThingKind { title: d.name.clone(), magic: d.magic.is_some(), ..Default::default() }),
        }
        .unwrap_or_default());
    }

    /// What a script call may ask about its trigger: the used item (`used_item()`), the
    /// owner's name (`self_name()`) and its text where it is placed (`self_text()`).
    pub(super) fn script_event(&mut self, ctx: &crate::events::runner::ActionCtx) {
        let name = ctx.owner.and_then(|u| self.loaded.entities.iter().find(|e| e.uid == u)).map_or(String::new(), |e| e.name.clone());
        self.scripts.set_event(&ctx.item, &name);
        // (What it says here: the placement's own text on the map.)
        let text = ctx.owner.and_then(|u| self.loaded.map.entities.iter().find(|e| e.uid == u)).map_or(String::new(), |e| e.text.clone());
        self.scripts.set_self_text(&text);
    }

    /// Runs a script function and queues its actions (automated play-throughs).
    pub fn run_script(&mut self, function: &str) {
        let _in = self.put_in_place();
        self.sync_script_player();
        let actions = self.scripts.call(&mut self.world, function, None);
        self.events.runner.push(&actions, &crate::events::runner::ActionCtx::default());
    }

    pub(super) fn update_fx(&mut self, dt: f32) {
        for l in &mut self.effects.lights {
            l.left -= dt;
        }
        self.effects.lights.retain(|l| l.left > 0.0);
        let mut arrived = Vec::new();
        let frames: Vec<u32> = self.effects.scripted.iter().map(|f| self.fx_frames(&f.sprite)).collect();
        let mut k = 0;
        self.effects.scripted.retain_mut(|f| {
            let n = frames[k];
            k += 1;
            f.age += dt;
            match &mut f.kind {
                FxKind::Fly { target, tile, speed, function, .. } => {
                    let d = *target - f.pos;
                    let step = *speed * dt;
                    if d.length() <= step {
                        arrived.push((std::mem::take(function), *tile));
                        false
                    } else {
                        f.pos += d.normalize() * step;
                        true
                    }
                }
                FxKind::Once => f.age * f.sprite.fps < n as f32,
            }
        });
        for (function, tile) in arrived {
            if function.is_empty() {
                continue;
            }
            let args = vec![rhai::Dynamic::from(tile.x as f64), rhai::Dynamic::from(tile.y as f64)];
            let actions = self.scripts.call_args(&mut self.world, &function, args, None);
            if !actions.is_empty() {
                self.events.runner.push(&actions, &crate::events::runner::ActionCtx::default());
            }
        }
    }

    /// Draws the effects played once (explosions, bursts) over the scene; flying sprites are
    /// depth-sorted with characters and props instead ([`Self::flying_fx`]).
    pub(super) fn draw_fx(&self) {
        for (k, f) in self.effects.scripted.iter().enumerate() {
            if matches!(f.kind, FxKind::Once) {
                self.upright(f.pos, || self.draw_one_fx(k));
            }
        }
        // (Flaming Sphere: the ball lies where it is.)
        for (t, look) in self.rolling_areas() {
            let Some(look) = look else { continue };
            let pos = crate::grid::feet_spot(t, self.ts());
            self.upright(pos, || {
                self.assets.draw_frame_scaled(&look.texture, look.frame, pos - vec2(0.0, self.ts() * 0.4), 0.0, 1.0, WHITE);
            });
        }
    }

    /// Flying sprites: index and position (their height in the air is added by the caller).
    pub(super) fn flying_fx(&self) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        self.effects.scripted.iter().enumerate().filter(|(_, f)| matches!(f.kind, FxKind::Fly { .. })).map(|(k, f)| (k, f.pos))
    }

    /// Draws effect `k`.
    pub(super) fn draw_one_fx(&self, k: usize) {
        if let Some(f) = self.effects.scripted.get(k) {
            let n = self.fx_frames(&f.sprite);
            let step = (f.age * f.sprite.fps) as u32;
            let (frame, angle, at) = match &f.kind {
                FxKind::Fly { target, lift, len, .. } => {
                    // From the hand to the target in a straight line (drawn at its ground point: its
                    // offset from there goes from the hand's to the target's as it flies).
                    let left = (*target - f.pos).length();
                    let t = if *len > 0.0 { (1.0 - left / len).clamp(0.0, 1.0) } else { 1.0 };
                    let at = f.pos + lift.0.lerp(lift.1, t);
                    // (Pointing where it flies on the screen.)
                    let d = crate::render::iso::lay(*target - f.pos) + lift.1 - (at - f.pos);
                    (step % n, d.y.atan2(d.x), at)
                }
                FxKind::Once => (step.min(n - 1), 0.0, f.pos),
            };
            if !self.assets.draw_frame_scaled(&f.sprite.texture, f.sprite.first + frame, at, angle, f.sprite.scale, WHITE) {
                draw_circle(at.x, at.y, 6.0 * f.sprite.scale, ORANGE);
            }
        }
    }

    /// Lights of glowing effects (an effect played once fades out) and timed lights.
    pub(super) fn fx_lights(&self) -> Vec<Light> {
        let timed = self.effects.lights.iter().map(|l| Light::new(l.pos, &LightSpec { intensity: l.spec.intensity * l.left.min(1.0), ..l.spec.clone() }));
        self.effects.scripted
            .iter()
            .filter(|f| f.sprite.light > 0.0)
            .map(|f| {
                let fade = match f.kind {
                    FxKind::Fly { .. } => 1.0,
                    FxKind::Once => (1.0 - f.age * f.sprite.fps / self.fx_frames(&f.sprite) as f32).clamp(0.0, 1.0),
                };
                let spec = LightSpec { intensity: fade, ..LightSpec::new(f.sprite.light * (0.5 + 0.5 * fade), f.sprite.glow, true) };
                Light::new(f.pos, &spec)
            })
            .chain(timed)
            .chain(self.rolling_areas().map(|(t, _)| Light::new(crate::grid::feet_spot(t, self.ts()), &LightSpec::new(BALL_LIGHT, [255, 150, 60], true))))
            .collect()
    }

    /// Effect state for `Game::status()`: "fly:SHEET@x,y" / "once:SHEET" (tiles).
    pub(super) fn fx_status(&self) -> Vec<String> {
        let ts = self.ts();
        self.effects.scripted
            .iter()
            .map(|f| match f.kind {
                FxKind::Fly { .. } => format!("fly:{}@{:.1},{:.1}", f.sprite.texture, f.pos.x / ts, f.pos.y / ts),
                FxKind::Once => format!("once:{}[{}-{}@{}fps]", f.sprite.texture, f.sprite.first, f.sprite.last, f.sprite.fps),
            })
            .chain(self.effects.lights.iter().map(|l| format!("light@{:.1},{:.1}", l.pos.x / ts, l.pos.y / ts)))
            .chain(self.animation_status())
            .collect()
    }
}
