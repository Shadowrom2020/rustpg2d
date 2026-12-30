//! Real-time combat: player attacks, hostile characters, knockback, defeat and game over.

use gfx::prelude::*;

use crate::hooks;
use super::who::Who;
use super::{input, Arrival, Game, Source};
use crate::defs::{CharacterDef, TextureRef};
use crate::entity::Facing;
use crate::events::GameEvent;
use crate::state::WorldState;
use super::juice::NumberKind;
use super::text::{draw_text, measure_text};

/// What only who fights has: the weapon in its hand, its blow, its hurt and its health bar (`RtEntity::fighter`).
pub(super) struct Fighter {
    /// The weapon in its hand (`Game::things_changed`): fights' shots look like its projectile.
    pub(super) weapon: Option<crate::defs::Weapon>,
    /// The attack animation (a fight's attack): seconds left of it, and how long it lasts.
    pub(super) strike: f32,
    pub(super) strike_len: f32,
    /// The fight's attack it makes now is a melee one: with a ranged weapon in hand its clip is a swing, not a shot
    /// (`render::model::Gear::melee`).
    pub(super) strike_melee: bool,
    /// Seconds it stays battle-ready (`battle.rs`): a stance, its weapon drawn.
    pub(super) combat_t: f32,
    pub(super) invuln: f32,
    pub(super) flash: f32,
    /// Seconds it still shows its hurt frame (animation rows) after a hit.
    pub(super) hurt: f32,
    /// Seconds its health bar still shows after a hit, and the HP share the bar's white "lost"
    /// part reaches down to (it drains towards the HP left).
    pub(super) bar: f32,
    pub(super) bar_lag: f32,
    /// HP the last hit took (a character drinks a potion before the next one would fell it).
    pub(super) last_hit: i32,
    /// Seconds before it uses another item it carries.
    pub(super) item_cd: f32,
    /// When it was last kept from dying (`undying.rs`; the window's clock).
    pub(super) spared_at: f64,
}

impl Default for Fighter {
    fn default() -> Fighter {
        Fighter { weapon: None, strike: 0.0, strike_len: 0.5, strike_melee: false, combat_t: 0.0, invuln: 0.0, flash: 0.0, hurt: 0.0, bar: 0.0, bar_lag: 0.0, last_hit: 0, item_cd: 0.0, spared_at: f64::MIN }
    }
}

super::entity::rare!(Fighter);

pub(super) const SWING_TIME: f32 = 0.18;
/// Half the angle a swing outside fights sweeps in front of the hero (degrees): what a tree or a vein must be within.
const SWING_ARC: f32 = 60.0;
/// How long the hero blinks after being hurt (seconds; only the look: it doesn't protect).
pub(super) const HURT_INVULN: f32 = 1.0;
const GAME_OVER_TIME: f32 = 2.5;
/// How long a knocked-out character lies unconscious: the Short Rest it starts (SRD 5.2.1), an hour of the world's clock.
pub(super) const KNOCKED_OUT_HOURS: f64 = 1.0;
/// Attack (or a click on a hostile character) starts a fight with one this near (tiles) and in sight.
pub(super) const ATTACK_SIGHT: f32 = 8.0;
const EFFECT_TIME: f32 = 0.35;
/// Seconds a character's attack animation lasts in a fight (the AI's next move waits for it).
pub(super) const FIGHT_STRIKE: f32 = 0.5;
/// How fast a fight's shot flies (tiles a second over the ground).
const SHOT_SPEED: f32 = 14.0;

/// What a shot looks like in flight: a spell's bolt (a frame of its sheet) or a weapon's picture
/// (an arrow's, a bolt's, a thrown weapon's icon: picture files, [`crate::icons`]), drawn pointing
/// right and turned to where it flies.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShotLook {
    Frames(TextureRef),
    Picture(String),
}

impl ShotLook {
    /// Its name in `shots=`: the sheet's, or the picture file's without its folder and extension.
    fn name(&self) -> &str {
        match self {
            ShotLook::Frames(s) => &s.texture,
            ShotLook::Picture(f) => f.rsplit('/').next().unwrap_or(f).trim_end_matches(".png"),
        }
    }
}

/// A flying arrow, bolt, ...: in a straight line through the air ([`shot_line`]). Only the look of a fight's
/// ranged attack or spell (the roll decided it already): it hits nothing (the real-time shots that did went with the
/// fights' turns; their sneak attack's double damage with them, SRD 5.2.1 has none).
pub(super) struct Projectile {
    /// The ground point under it.
    pos: Vec2,
    /// Its speed over the ground.
    vel: Vec2,
    dist_left: f32,
    traveled: f32,
    /// How high it flies over the ground (world pixels) where it starts and where it ends, the
    /// ground between them `traveled + dist_left` long.
    heights: (f32, f32),
    sprite: ShotLook,
    /// A fight's shot: where it was aimed, so that a reaction that turns its hit into a miss
    /// (Shield) sends it past instead ([`Game::shot_turns_to_miss`]).
    aim: Option<ShotAim>,
    /// A spell's impact, shown when the bolt arrives ([`Game::impact_on_arrival`]): where it hits,
    /// at the bolt's end when it misses.
    impact: Option<Impact>,
    /// Seconds until it sets off, unseen till then: a leap waits for the orb it leaps from ([`Game::leap_shots`]).
    wait: f32,
}

/// Where a fight's shot was aimed: from the hand at the chest, which shoulder a miss passes and
/// how wide ([`shot_line`]).
#[derive(Clone, Copy, Debug)]
struct ShotAim {
    from: Aloft,
    chest: Aloft,
    hit: bool,
    side: f32,
    size: f32,
}

/// A spell's impact effect: its frames centered on a world point, or an area's ring there.
#[derive(Clone, Debug)]
pub(super) struct Impact {
    pub sprite: Option<crate::events::FxSprite>,
    pub at: Vec2,
}

/// What dealt damage outside an attack roll: a trap, a fall, a poison, an area. Never critical (SRD 5.2.1, *Critical
/// Hits*: only an attack roll is, one that hits a paralyzed or unconscious creature from within 5 feet always; attacks
/// are rolled in fights only, [`Game::make_attack`]).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Blow {
    /// Where the player's side attacked from (the player's or a companion's feet): an enemy the
    /// blow hurts notices it, however far it came from (`ai.rs` `notice_attack`).
    pub attacker: Option<Vec2>,
    /// Its damage type (resistances; `None` = untyped).
    pub damage_type: Option<crate::srd::DamageType>,
    /// Ongoing damage (a poison's, a burn's round), no hit: whoever takes it goes on walking.
    pub ongoing: bool,
}

impl Projectile {
    /// The point on the ground under it (what it is depth-sorted by).
    pub(super) fn ground_point(&self) -> Vec2 {
        self.pos
    }

    /// How much it climbs per pixel over the ground (falls: negative).
    fn climb(&self) -> f32 {
        let len = self.traveled + self.dist_left;
        if len > 0.0 {
            (self.heights.1 - self.heights.0) / len
        } else {
            0.0
        }
    }

    /// How high over the ground it is now (world pixels).
    pub(super) fn height(&self) -> f32 {
        self.heights.0 + self.climb() * self.traveled
    }
}

/// A point in the air: the ground point under it and how high over the ground it is (world pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Aloft {
    pub ground: Vec2,
    pub height: f32,
}

impl Aloft {
    fn lerp(self, to: Aloft, t: f32) -> Aloft {
        Aloft { ground: self.ground.lerp(to.ground, t), height: self.height + (to.height - self.height) * t }
    }
}

/// How far from a medium target's chest a shot that misses it passes on the screen (upright pixels at zoom 1, as
/// figures are drawn): beside it clear of its shoulder (`MISS_BESIDE`), over it clear of its head (`MISS_OVER`;
/// a person's chest is drawn about 20 high, the top of its head 32). Until 0.40 it passed 9 px beside the chest
/// over the ground, which the view could show in front of the body: a graze. A creature of another size: times
/// its size.
const MISS_BESIDE: f32 = 16.0;
const MISS_OVER: f32 = 18.0;

/// Where `p` is drawn on the screen (upright pixels at zoom 1, from the world's origin).
fn on_screen(p: Aloft) -> Vec2 {
    crate::render::iso::lay(p.ground) - vec2(0.0, p.height * crate::render::iso::HEIGHT)
}

/// The straight line a shot flies from `from` (the shooter's hand) at a target's chest `chest`: there when it
/// hits; when it misses past the target and on for `on` pixels over the ground. A miss passes the chest square
/// to its line on the screen, over the target (a line across the screen) or beside it (a line up or down the
/// screen: `side` 1 on its right as the shooter sees it, -1 its left), as far as its size asks (`size`: 1 = a
/// person), and at the target's own depth, so it is drawn clear of the body. Returns where it starts and where it
/// ends.
pub(super) fn shot_line(from: Aloft, chest: Aloft, hit: bool, side: f32, on: f32, size: f32) -> (Aloft, Aloft) {
    if hit {
        return (from, chest);
    }
    let Some(dir) = (on_screen(chest) - on_screen(from)).try_normalize().filter(|_| (chest.ground - from.ground).length() >= 1.0) else { return (from, chest) };
    // Square to the line on the screen: upwards (over it) where that is clear, else to the side asked.
    let mut o = vec2(-dir.y, dir.x);
    if o.y.abs() > 0.2 {
        o *= -o.y.signum();
    } else {
        o *= if o.x * side >= 0.0 { 1.0 } else { -1.0 };
    }
    let o = o * (MISS_BESIDE * o.x).hypot(MISS_OVER * o.y) * size;
    // Across the screen along the ground's line of equal depth (x - y), up the screen as height.
    let a = o.x / std::f32::consts::SQRT_2;
    let past = Aloft { ground: chest.ground + vec2(a, -a), height: chest.height - o.y / crate::render::iso::HEIGHT };
    let far = (past.ground - from.ground).length().max(1.0);
    (from, from.lerp(past, (far + on) / far))
}

pub(super) struct PlayerCombat {
    /// The player's character is a combatant (`CharacterDef::combatant`): off disables combat
    /// (no HUD, no attacking, can't be hurt).
    pub on: bool,
    pub cooldown: f32,
    /// Seconds until a held E works a tree or rock again (Hold to repeat).
    pub hold_e: f32,
    pub swing: f32,
    /// Sneaking (`stealth.rs`), and the Stealth roll made when it began (enemies' passive
    /// Perception has to reach it).
    pub sneak: bool,
    pub sneak_roll: i32,
    /// The last attack made hidden or invisible, and who saw it (`factions.rs`: a kill's witnesses).
    pub(super) unseen_blow: Option<super::factions::UnseenBlow>,
    /// The attack animation (`RtEntity.fighter.strike` of the hero's entity) is a fight's: its whole clip plays (`Anim::Blow`), not hurried to its blow (`Anim::Strike`).
    pub strike_whole: bool,
    /// Whether the timers ran this frame (the world wasn't held by a menu): the hero blinks after a
    /// hit only while they do, so a menu opened at once (a fall's climb) never holds it unseen.
    pub ran: bool,
    /// Last melee swing: direction, reach (px) and half-angle (radians), for drawing.
    swing_dir: Vec2,
    swing_reach: f32,
    swing_arc: f32,
}

impl PlayerCombat {
    pub fn new(def: Option<&CharacterDef>) -> Self {
        PlayerCombat {
            on: def.is_some_and(|d| d.combatant),
            cooldown: 0.0,
            swing: 0.0,
            hold_e: 0.0,
            sneak: false,
            sneak_roll: 0,
            unseen_blow: None,
            strike_whole: false,
            ran: false,
            swing_dir: vec2(0.0, 1.0),
            swing_reach: 16.0,
            swing_arc: 1.0,
        }
    }
    pub fn enabled(&self) -> bool {
        self.on
    }
    pub fn reset(&mut self) {
        *self = PlayerCombat { on: self.on, ..PlayerCombat::new(None) };
    }
}

/// How long a thrown weapon is drawn in flight, world pixels (its icon's longer side).
const THROWN_SIDE: f32 = 16.0;

/// How far to the sides and up the flames on a figure stand (`draw_flames`): along the ground on one that lies.
fn flames_on(lying: bool) -> (f32, f32) {
    if lying { (11.0, 0.0) } else { (5.0, 4.7) }
}

impl Game {
    pub(super) fn hp(&self) -> i32 {
        self.world.hero.hp.unwrap_or(self.player_max_hp())
    }

    /// Advances the game-over screen; returns true while it is showing. Once the red fade is
    /// done the defeat menu opens (continue from the last save, start over, quit to the main
    /// menu); the screen stays red behind it.
    pub(super) fn update_game_over(&mut self, dt: f32) -> bool {
        let Some(t) = &mut self.game_over else { return false };
        *t += dt;
        if *t >= GAME_OVER_TIME {
            *t = GAME_OVER_TIME;
            self.open_defeat_menu();
        }
        true
    }

    /// The defeat menu's *Start over*: a new game from the start, as the same hero (name, sex
    /// and look stay).
    pub(super) fn start_over(&mut self) {
        let (name, sex, look) = (self.world.person.name.clone(), self.world.person.sex, self.world.person.appearance.clone());
        self.new_game();
        self.world.person.name = name;
        self.world.person.sex = sex;
        self.world.person.appearance = look;
    }

    /// Starts over with a fresh world at the project's start map / spawn.
    pub(super) fn new_game(&mut self) {
        self.reset_world();
        if self.hooked("new_game") {
            self.hook("new_game", hooks::map([]));
        }
        let (map, spawn) = (self.project.config.start_map.clone(), self.project.config.start_spawn.clone());
        self.transition(&map, Arrival::Spawn(spawn));
    }

    /// A fresh world (the start map is entered by the caller).
    pub(super) fn reset_world(&mut self) {
        self.world = WorldState { hero: crate::character::CharacterState { hp: Some(0), ..Default::default() }, clock: crate::state::Clock { hour: self.project.config.start_hour, ..Default::default() }, ..Default::default() };
        // The hero's SRD ability scores and proficiencies (the creator / race may change them).
        let rules = &self.project.config.rules;
        self.world.person.abilities = rules.abilities;
        self.world.person.proficiencies = rules.proficiencies.iter().map(|p| crate::srd::abilities::proficiency_id(p)).filter(|p| !p.is_empty()).collect();
        // (Full SRD hit points with those scores.)
        if self.combat.enabled() {
            self.world.hero.hp = Some(self.player_max_hp());
        }
        self.saving.slot = None;
        self.prepare_world();
        self.forget_game_left();
        self.player_mut().facing = crate::entity::Facing::Down;
    }

    pub(super) fn update_combat(&mut self, dt: f32, frozen: bool, key_consumed: bool) {
        // (Timers stop at 0 instead of counting down forever.)
        let c = &mut self.combat;
        c.cooldown = (c.cooldown - dt).max(0.0);
        c.swing = (c.swing - dt).max(0.0);
        c.ran = true;
        for e in self.loaded.entities.everyone_mut() {
            // (Who can't be hurt and never was has no part to count down.)
            if e.max_hp <= 0 && e.fighter.get_mut().is_none() {
                continue;
            }
            e.fighter.invuln = (e.fighter.invuln - dt).max(0.0);
            e.fighter.flash = (e.fighter.flash - dt).max(0.0);
            e.fighter.hurt = (e.fighter.hurt - dt).max(0.0);
            e.fighter.strike = (e.fighter.strike - dt).max(0.0);
            // The bar's lost part waits a moment, then drains to the HP left.
            let frac = if e.max_hp > 0 { super::hitpoints::hp_in(&self.world, e).max(0) as f32 / e.max_hp as f32 } else { 0.0 };
            if e.fighter.bar < super::juice::BAR_TIME - 0.3 {
                e.fighter.bar_lag -= dt * 0.8;
            }
            e.fighter.bar_lag = e.fighter.bar_lag.max(frac);
            e.fighter.bar = (e.fighter.bar - dt).max(0.0);
        }
        for fx in &mut self.effects.puffs {
            fx.1 += dt;
        }
        self.effects.puffs.retain(|fx| fx.1 < EFFECT_TIME);
        // In a fight the turns take the input (`turns/`).
        if !self.combat.enabled() || frozen || self.fight.is_some() {
            return;
        }
        if !key_consumed && input::act_pressed(input::Act::SwitchWeapon) {
            self.cycle_weapon();
        }
        self.update_sneak(key_consumed);
        // (Options › Accessibility › Hold to repeat: holding Attack keeps swinging at a tree or a vein.)
        let attack = input::act_pressed(input::Act::Attack) || (self.settings.hold_repeat && input::act_down(input::Act::Attack));
        if !key_consumed && self.combat.cooldown <= 0.0 && attack {
            self.mouse.order = None;
            self.attack_at(None);
        }
    }

    /// Attack outside a fight: a hostile character near and in sight starts one (the hero struck
    /// first: those that hadn't noticed them are surprised); otherwise a swing at a gathering
    /// prop in reach (trees, veins). `aim` (world point) sets the direction.
    pub(super) fn attack_at(&mut self, aim: Option<Vec2>) {
        // A member walked alone (`walking.rs`): a hostile character near it and in its sight starts a fight (the party
        // strikes first); else a swing at the tree or vein in front of it is a gathering hit with its own tool.
        if let Some(i) = self.walked() {
            let near = (0..self.loaded.entities.len()).any(|j| {
                let e = &self.loaded.entities[j];
                e.active && e.hostile && e.max_hp > 0 && self.hp_of(e) > 0 && e.kind == crate::entity::EntityKind::Character && self.starts_fight_with(j)
            });
            let able = crate::srd::conditions::can_act(self.effects_of(&self.loaded.entities[i]));
            if near && self.combat.enabled() && able {
                self.start_combat(true, true);
            } else if able && !self.climbing() {
                if let Some(f) = self.facing_entity().filter(|&f| self.gatherable(f).is_some()) {
                    self.gather_hit(f);
                }
            }
            return;
        }
        // Both hands on the rungs.
        if !self.combat.enabled() || self.combat.cooldown > 0.0 || self.player_stunned() || self.climbing() || self.fight.is_some() {
            return;
        }
        // Charmed: the hero won't attack.
        if crate::srd::conditions::has(&self.world.hero.effects, crate::srd::Condition::Charmed) {
            return;
        }
        // Both hands full.
        if !self.world.person.carrying.is_empty() {
            self.ui.toast("Put down what you carry first.".into());
            self.combat.cooldown = 0.5;
            return;
        }
        if self.hostile_in_sight(ATTACK_SIGHT) {
            // The attack waits, aimed at the enemy it was meant for, for the hero's first turn.
            let target = self.opening_target(aim, ATTACK_SIGHT);
            self.turns.opening = Some((super::turns::Aim::Attack, target, Who::HERO));
            if self.start_combat(true, true) {
                return;
            }
            self.turns.opening = None;
        }
        let weapon = self.attack_weapon();
        let cooldown = weapon.swing_time();
        let ts = self.ts();
        let center = self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0);
        let dir = aim.and_then(|t| (t - center).try_normalize()).unwrap_or_else(|| Vec2::from(self.player().facing.dir()));
        if let Some(f) = Facing::from_vec(dir.x, dir.y) {
            self.player_mut().facing = f;
        }
        self.combat.cooldown = cooldown;
        // (A flask of alchemist's fire isn't swung: thrown at a thing ahead.)
        if weapon.burst_save.is_some() {
            self.start_strike(cooldown);
            self.throw_at_object(aim, dir);
            return;
        }
        self.start_strike(cooldown);
        self.audio.play(&self.project.config.sfx.attack);
        if weapon.ranged.is_some() {
            return;
        }
        // (The swing at a tree or a vein: its reach in fights, a tile for bare hands and most weapons.)
        let reach = weapon.reach_tiles().max(1) as f32 * ts;
        let arc = SWING_ARC.to_radians();
        self.combat.swing = SWING_TIME;
        self.combat.swing_dir = dir;
        self.combat.swing_reach = reach;
        self.combat.swing_arc = arc;
        // A gathering prop in the swing takes a hit (veins, trees).
        let prop = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].kind == crate::entity::EntityKind::Prop && self.loaded.entities[i].active).find(|&i| {
            let e = &self.loaded.entities[i];
            let to = (e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0)) - center;
            let radius = e.body.hitbox.x.max(e.body.hitbox.y) / 2.0 + 2.0;
            let object = self.project.db.prop(&e.def).is_some_and(|d| d.object.is_some()) && e.prop.obj_hp != Some(0);
            // (An object next to the hero is in reach of any swing, bare hands too: a fist's narrow
            // arc would miss one a few pixels off the line.)
            let (reach, arc) = if object { (reach.max(ts), arc.max(60f32.to_radians())) } else { (reach, arc) };
            (object || self.project.db.prop(&e.def).is_some_and(|d| d.gather.is_some())) && (to.length() < ts * 0.5 || (to.length() - radius <= reach && to.angle_to(dir).abs() <= arc))
        });
        // (A gathering prop takes a gathering hit; an object an attack: crates, doors.)
        if let Some(i) = prop {
            if !self.gather_hit(i) {
                self.strike_object(i);
            }
        }
    }

    /// A click on hostile character `i` starts a fight from here: near enough to the walked one (the hero, or a member
    /// walked alone) and in its sight.
    pub(super) fn starts_fight_with(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        let me = self.walked_body();
        let eye = me.pos - vec2(0.0, me.hitbox.y / 2.0);
        e.body.pos.distance(me.pos) <= ATTACK_SIGHT * self.ts() && self.line_clear(eye, e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0))
    }

    /// The enemy an opening move outside a fight is meant for: the one nearest the aim (a
    /// world point: the mouse), else in front of the hero, else the nearest; within `tiles` and
    /// in sight.
    pub(super) fn opening_target(&self, aim: Option<Vec2>, tiles: f32) -> Option<u32> {
        let ts = self.ts();
        // (Measured from the one walked: a member walked alone opens the fight where it stands, 0.44.)
        let me = self.walked_body();
        let eye = me.pos - vec2(0.0, me.hitbox.y / 2.0);
        let ahead = vec2(me.facing.dir().0, me.facing.dir().1);
        let foes: Vec<(u32, Vec2)> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.active && e.hostile && e.max_hp > 0 && self.hp_of(e) > 0 && e.kind == crate::entity::EntityKind::Character && e.body.pos.distance(me.pos) <= tiles * ts && self.line_clear(eye, e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0)))
            .map(|e| (e.uid, e.body.pos))
            .collect();
        let score = |p: Vec2| match aim {
            Some(a) => p.distance(a),
            // (In front first: a foe behind counts as twice as far.)
            None => p.distance(me.pos) * if (p - me.pos).dot(ahead) >= 0.0 { 1.0 } else { 2.0 },
        };
        foes.into_iter().min_by(|a, b| score(a.1).total_cmp(&score(b.1))).map(|(u, _)| u)
    }

    /// A hostile character that can fight within `tiles` of the one walked (the hero, a member walked alone) and in a
    /// clear line.
    pub(super) fn hostile_in_sight(&self, tiles: f32) -> bool {
        let ts = self.ts();
        let me = self.walked_body();
        let eye = me.pos - vec2(0.0, me.hitbox.y / 2.0);
        self.loaded.entities.iter().any(|e| {
            e.active && e.hostile && e.max_hp > 0 && self.hp_of(e) > 0 && e.kind == crate::entity::EntityKind::Character && e.body.pos.distance(me.pos) <= tiles * ts && self.line_clear(eye, e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0))
        })
    }

    /// A fight's shot or bolt (only its look) flying in a straight line from `from` (a hand) at `to` (a chest, a
    /// spot on the ground): there when it hits, past it when it misses ([`shot_line`]; `size`: the target's, 1 = a
    /// person).
    pub(super) fn fly_visual(&mut self, from: Aloft, to: Aloft, hit: bool, size: f32, sprite: ShotLook) {
        let ts = self.ts();
        // (Which shoulder it misses by: the one or the other, as the two places fall.)
        let side = if ((from.ground.x + to.ground.y) / ts).floor() as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let aim = ShotAim { from, chest: to, hit, side, size };
        self.effects.projectiles.push(Projectile { pos: from.ground, vel: Vec2::ZERO, dist_left: 0.0, traveled: 0.0, heights: (0.0, 0.0), sprite, aim: None, impact: None, wait: 0.0 });
        let k = self.effects.projectiles.len() - 1;
        self.aim_shot(k, aim);
    }

    /// Puts shot `k` on the line of `aim` ([`shot_line`]), as far along it as it has flown.
    fn aim_shot(&mut self, k: usize, aim: ShotAim) {
        let ts = self.ts();
        let (from, to) = shot_line(aim.from, aim.chest, aim.hit, aim.side, 2.0 * ts, aim.size);
        let d = to.ground - from.ground;
        let dir = d.try_normalize().unwrap_or(vec2(1.0, 0.0));
        let p = &mut self.effects.projectiles[k];
        let flown = p.traveled.min(d.length());
        (p.pos, p.vel, p.traveled, p.dist_left, p.heights, p.aim) = (from.ground + dir * flown, dir * SHOT_SPEED * ts, flown, d.length() - flown, (from.height, to.height), Some(aim));
    }

    /// A reaction (Shield, Parry) turned the hit of the shot that is flying into a miss: it flies past the target
    /// from where it is, as a miss does, and the impact it brings lands where it ends.
    pub(super) fn shot_turns_to_miss(&mut self) {
        // (Still in the hand: it leaves it to fly past.)
        if self.waiting_shot_misses() {
            return;
        }
        let Some(k) = self.effects.projectiles.iter().rposition(|p| p.aim.is_some_and(|a| a.hit)) else { return };
        let aim = ShotAim { hit: false, ..self.effects.projectiles[k].aim.unwrap() };
        self.aim_shot(k, aim);
    }

    /// Shows `impact` when the shot launched since there were `before` shots arrives (a spell's bolt: the burst
    /// when it gets there, at its end when it misses), at once when none was launched.
    pub(super) fn impact_on_arrival(&mut self, before: usize, impact: Impact) {
        match self.effects.projectiles.iter_mut().skip(before).find(|p| p.impact.is_none()) {
            Some(p) => p.impact = Some(impact),
            None => self.show_impact(impact),
        }
    }

    /// Seconds until every shot in the air has landed.
    pub(super) fn shots_land(&self) -> f32 {
        self.effects.projectiles.iter().map(|p| p.wait + p.dist_left / p.vel.length().max(1.0)).fold(0.0, f32::max)
    }

    /// What is shown now waits until shot `at` lands (more of what a spell's bolt does to the one it hits). None: no such shot, or
    /// everything is shown at once (`turn fast`, outside fights).
    pub(super) fn shot_lands(&self, at: usize) -> Option<super::shown::Hold> {
        if self.fight.as_ref().is_none_or(|c| c.fast) {
            return None;
        }
        let land = self.effects.projectiles.get(at).map(|p| p.wait + p.dist_left / p.vel.length().max(1.0))?;
        Some(super::shown::Hold { release: land, land, from: self.shown_queued(), leap: true })
    }

    /// The shots launched since there were `before` set off in `wait` seconds (Chromatic Orb's leap: when the orb is there), and
    /// bring `impact` where they land.
    pub(super) fn leap_shots(&mut self, before: usize, wait: f32, impact: Impact) {
        if let Some(p) = self.effects.projectiles.get_mut(before) {
            p.wait = wait;
        }
        if impact.sprite.is_some() {
            self.impact_on_arrival(before, impact);
        }
    }

    /// The spell's shot just launched (`at`, at `target`) sets off in `wait` seconds (a leap's: when the orb is there; a bolt's from
    /// the caster: now), and its number, sounds and flash wait until it lands.
    pub(super) fn leap_holds(&mut self, at: usize, wait: f32, target: Who) {
        if self.fight.as_ref().is_none_or(|c| c.fast) {
            return;
        }
        let Some(p) = self.effects.projectiles.get_mut(at) else { return };
        p.wait = wait;
        self.shown.hold = self.shot_lands(at).map(|h| super::shown::Hold { release: wait, ..h });
        let hp = self.who_hp(target).0;
        self.show(super::shown::Show::Target(target, hp));
    }

    /// The seconds each shot in the air still waits before it sets off (0: it flies; for tests).
    pub fn shots_waiting(&self) -> Vec<f32> {
        self.effects.projectiles.iter().map(|p| p.wait).collect()
    }

    /// Shows a spell's impact effect now.
    pub(super) fn show_impact(&mut self, impact: Impact) {
        match impact.sprite {
            Some(sprite) => self.spawn_effect(sprite, impact.at / self.ts()),
            None => self.effects.puffs.push((impact.at, 0.0)),
        }
    }

    /// How big `who` is drawn against a person (1; its look's size: a halfling smaller, an ogre larger).
    pub(super) fn who_look_scale(&self, who: Who) -> f32 {
        self.who_look(who).map_or(1.0, |a| self.look_size(&a)).clamp(0.3, 4.0)
    }

    /// `who`'s look: the hero's by the creator's choice or the player's definition (a beast's in its shape), else its
    /// entity's. None: nobody here.
    fn who_look(&self, who: Who) -> Option<crate::defs::Appearance> {
        if who.is_hero() {
            return self.player_appearance();
        }
        self.who_index(who).map(|i| self.loaded.entities[i].person.appearance.clone())
    }

    /// What `who` is drawn holding and wearing now, the hero with what the player does (a tool, a seat; `thrown_back`: a weapon thrown until it leaves the hand).
    fn who_gear(&self, who: Who) -> super::paperdoll::Gear {
        if who.is_hero() {
            return self.player_gear();
        }
        let e = self.who_index(who).map(|i| &self.loaded.entities[i]);
        e.map_or_else(Default::default, |e| self.thrown_back(who, self.character_gear(self.shown_gear(e), &e.person.carrying, None)))
    }

    /// The part of `who`'s attack clip its blow lands at.
    fn hit_share(&self, who: Who) -> f32 {
        self.who_look(who).map_or(crate::defs::DEFAULT_HIT, |a| self.assets.models.hit_share(&self.project.db, &self.look(&a), &self.who_gear(who)))
    }

    /// Where `who`'s hand is (`left`: its left one), and its chest, in the air: its pose of the moment
    /// ([`crate::render::model::Cell::hands`]; a figure without hands: its front at the chest's height), on a
    /// deck over its top. Without a pose (not made yet, no model): where they are on a person its size.
    pub(super) fn body_points(&self, who: Who, left: bool) -> (Aloft, Aloft) {
        let (look, gear, feet) = (self.who_look(who), self.who_gear(who), self.who_pos(who));
        let pose = (self.body(who).map_or(Facing::Down, |b| b.facing), self.who_anim(who));
        let base = self.deck_height(feet) - self.sunk_at(feet);
        let size = look.as_ref().map_or(1.0, |a| self.look_size(a));
        let at = |p: Vec3| Aloft { ground: feet + vec2(p.x, p.z) * size, height: base + p.y * size };
        if let Some(cell) = look.as_ref().and_then(|a| self.model_cell_at(a, &gear, pose, 0, gfx::time::get_time() as f32)) {
            return (at(cell.hands[usize::from(left)]), at(cell.chest));
        }
        // (A person about 37 px tall, the hand a little in front at the waist.)
        let ahead = Vec2::from(pose.0.dir()) * 6.0;
        (at(vec3(ahead.x, 18.0, ahead.y)), at(vec3(0.0, 23.0, 0.0)))
    }

    /// The shots fly on (only their looks: a fight's roll decided what they do); one that has flown its way is gone and
    /// shows the impact it brings.
    pub(super) fn update_projectiles(&mut self, dt: f32) {
        // (While the hero is asked for a reaction to a hit, the shot waits in the air: Shield may still turn it.)
        if self.fight.as_ref().is_some_and(|c| c.pending_react.is_some()) {
            return;
        }
        let mut arrived = Vec::new();
        let mut i = 0;
        while i < self.effects.projectiles.len() {
            let p = &mut self.effects.projectiles[i];
            if p.wait > 0.0 {
                p.wait -= dt;
                i += 1;
                continue;
            }
            let step = p.vel * dt;
            p.pos += step;
            p.dist_left -= step.length();
            p.traveled += step.length();
            if p.dist_left > 0.0 {
                i += 1;
                continue;
            }
            let p = self.effects.projectiles.swap_remove(i);
            if let Some(mut impact) = p.impact {
                // (A miss: where the bolt ends, on the ground past the target.)
                if p.aim.is_some_and(|a| !a.hit) {
                    impact.at = p.pos;
                }
                arrived.push(impact);
            }
        }
        for impact in arrived {
            self.show_impact(impact);
        }
    }

    /// Applies damage to character `i` (outside a fight as in one: through its resistances, no armour taken off).
    pub(super) fn damage_entity(&mut self, i: usize, dmg: i32) {
        self.strike_entity(i, dmg, Blow::default());
    }

    /// [`Self::damage_entity`] with what dealt the damage. Outside a fight
    /// the fight's rules hold (SRD 5.2.1): the damage after resistances, no flat armour, no knockback, never doubled
    /// on a helpless target (no attack roll hit it); a companion at 0 HP falls unconscious and rolls death saves ([`Game::falls_outside_fight`]).
    pub(super) fn strike_entity(&mut self, i: usize, dmg: i32, blow: Blow) {
        // In a fight: the turns' damage (death saves, the order).
        let uid = self.loaded.entities[i].uid;
        if self.fighting(uid) {
            self.combat_damage(Who::of(uid), dmg, blow.damage_type, false, None);
            return;
        }
        // (Dead already, by a burst in the middle of what hits it now.)
        if !self.loaded.entities[i].active {
            return;
        }
        let ts = self.ts();
        // Its damage type against its stat block's resistances (immune: nothing).
        let defenses = self.fight_defenses(Who::of(uid));
        let e = &self.loaded.entities[i];
        let typed = defenses.apply(dmg, blow.damage_type);
        if typed <= 0 && dmg > 0 {
            return;
        }
        let mut hit = typed;
        // Script hook: the damage can change (0 = none).
        if self.hooked("damage") {
            let (name, def) = (e.name.clone(), e.def.clone());
            // (`attacker` is empty: outside a fight nobody's attack roll dealt it.)
            let m = self.hook("damage", hooks::map([("attacker", "".into()), ("target", name.into()), ("target_def", def.into()), ("amount", (hit as i64).into()), ("crit", false.into())]));
            hit = hooks::int(&m, "amount", hit as i64).clamp(0, i32::MAX as i64) as i32;
            if hit == 0 || i >= self.loaded.entities.len() {
                return;
            }
        }
        // (Asleep from a poison: the hit wakes it.)
        self.wake_poisoned(Who::of(uid));
        self.hurt_ends(Who::of(uid));
        // (A party member's temporary hit points go first, as the hero's, 0.44.)
        let taken = hit;
        let hit = self.soak_temp_hp(Who::of(uid), hit);
        if hit <= 0 {
            if self.loaded.entities.get(i).is_some_and(|e| e.companion.is_some()) {
                self.disease_fit(Who::of(uid), &[blow.damage_type]);
            }
            self.damage_taken(Who::of(uid), taken);
            return;
        }
        let before = self.hp_of(&self.loaded.entities[i]);
        self.set_hp_at(i, before - hit);
        let e = &mut self.loaded.entities[i];
        e.fighter.last_hit = hit;
        e.fighter.flash = super::juice::HIT_FLASH;
        e.fighter.hurt = 0.25;
        // The health bar shows again; what the hit took drains away from where the bar stood.
        if e.fighter.bar <= 0.0 && e.max_hp > 0 {
            e.fighter.bar_lag = before.max(0) as f32 / e.max_hp as f32;
        }
        e.fighter.bar = super::juice::BAR_TIME;
        if !blow.ongoing {
            e.body.move_target = None;
        }
        let kind = if e.companion.is_some() { NumberKind::Hurt } else { NumberKind::Hit };
        let (head, killed) = ((e.body.pos, ts * 1.1), before - hit <= 0);
        self.damage_number(head, hit, kind);
        let who = Who::of(uid);
        // (Death Ward, Relentless Endurance: 1 HP instead of 0, as the hero.)
        if killed && before > 0 && self.loaded.entities[i].companion.is_some() && (self.death_ward(who) || self.relentless(who)) {
            self.set_hp_at(i, 1);
        }
        // (A character in a beast's shape: itself again, the rest carried over, as in a fight.)
        let (before, hit) = self.npc_shape_takes(i, before, hit);
        // (One who can't die: on 1 hit point.)
        if self.hp_of(&self.loaded.entities[i]) <= 0 {
            self.spared(i);
        }
        let killed = self.hp_of(&self.loaded.entities[i]) <= 0;
        if let Some(at) = blow.attacker.filter(|_| !killed) {
            self.notice_attack(i, at);
        }
        if killed && self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].summon.is_some() {
            // (A summoned creature of the party vanishes at 0 HP, as in a fight.)
            self.unsummon(i);
        } else if killed && self.loaded.entities[i].companion.is_some() {
            // (Its Wild Shape ends at 0 HP: it falls as itself.)
            if self.member_shape(who).is_some() {
                self.revert_member(uid);
            }
            // (A companion: unconscious and its death saves, as in a fight; massive damage kills it.)
            let max = self.loaded.entities[i].max_hp;
            if crate::srd::combat::massive_damage(before, hit, max) {
                self.set_hp_at(i, 0);
                self.member_dies(i, true);
            } else {
                self.set_hp_at(i, 0);
                self.falls_outside_fight(who);
            }
        } else if killed {
            self.bursts(who);
            self.defeat(i);
        } else {
            let (hit, at) = (self.project.config.sfx.hit.clone(), self.loaded.entities[i].body.pos);
            self.sound_from(&hit, at);
            self.hp_dropped(i, before);
            // (Hurt and sick, a party member as the hero: a contagion's fit.)
            if self.loaded.entities.get(i).is_some_and(|e| e.companion.is_some()) {
                self.disease_fit(Who::of(uid), &[blow.damage_type]);
            }
        }
        self.damage_taken(who, taken);
    }

    /// `n` damage of type `t` to `who`, the hero or anyone else on the map, in a fight or not.
    pub(super) fn hurt_who(&mut self, who: Who, n: i32, t: Option<crate::srd::DamageType>) {
        match who {
            Who::HERO => self.hurt_player_by(n, t),
            _ => {
                if let Some(i) = self.who_index(who) {
                    self.strike_entity(i, n, Blow { damage_type: t, ..Default::default() });
                }
            }
        }
    }

    /// `DefeatEnemies`: defeats every living hostile character on the map. Returns how many.
    pub(super) fn defeat_enemies(&mut self) -> usize {
        let hostile: Vec<usize> = (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && e.hostile && e.max_hp > 0 && e.kind == crate::entity::EntityKind::Character
            })
            .collect();
        // A scripted defeat gives no experience: the player didn't fight.
        for &i in &hostile {
            self.set_hp_at(i, 0);
            self.defeat_with(i, false);
        }
        // A fight in progress is decided at once, not when the turn ends or the *Defeat* triggers
        // the defeats queued have run (the fight waits while the runner is busy).
        if self.fight.is_some() {
            self.drop_peaceful();
            if self.fight.as_ref().is_some_and(|c| c.over) {
                self.end_combat();
            }
        }
        hostile.len()
    }

    pub(super) fn defeat(&mut self, i: usize) {
        self.defeat_with(i, true);
    }

    fn defeat_with(&mut self, i: usize, xp: bool) {
        self.defeat_by(i, xp, true);
    }

    /// Defeats character `i`; `xp`: the player gains its experience; `bestiary`: it counts as
    /// the player's.
    fn defeat_by(&mut self, i: usize, xp: bool, bestiary: bool) {
        self.defeat_how(i, xp, bestiary, false, false);
    }

    /// Character `i` fell into a deadly chasm (`chasms.rs`): defeated (`xp`: the player gains its
    /// experience), but gone: no body, no corpse, no loot, nothing it carried on the ground.
    pub(super) fn defeat_gone(&mut self, i: usize, xp: bool) {
        self.defeat_how(i, xp, true, false, true);
    }

    /// A character knocked out in a fight (the player's choice): defeated (experience, loot,
    /// *Defeat* triggers, saved as defeated) but it lies unconscious where it fell until the hero
    /// leaves the map, and `WorldState.maps.knocked_out` remembers it.
    pub(super) fn knock_out_entity(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        let k = crate::state::KnockedOut { map: self.loaded.map.name.clone(), uid: e.uid, name: e.name.clone(), def: e.def.clone() };
        if !self.world.maps.knocked_out.contains(&k) {
            self.world.maps.knocked_out.push(k);
        }
        self.defeat_how(i, true, true, true, false);
    }

    fn defeat_how(&mut self, i: usize, xp: bool, bestiary: bool, knocked: bool, gone: bool) {
        if self.spared(i) {
            return;
        }
        // A shapechanger (*Change shape* keeping its hit points) dies in its own shape: its
        // experience, loot and *Defeat* triggers are its own.
        if self.loaded.entities[i].shape.as_ref().is_some_and(|s| s.keep_hp) {
            self.revert_npc(i, 0);
        }
        if self.loaded.entities[i].companion.is_some() {
            // A party member isn't defeated: it dies (a deadly fall takes its body and things with it).
            self.member_dies(i, !gone);
            return;
        }
        if xp {
            let n = self.xp_of(i);
            self.give_xp(n as i64);
            if self.loaded.entities[i].hostile {
                self.battle.won += 1;
            }
        }
        // The bestiary counts every character kind the player's side defeated.
        if bestiary && self.loaded.entities[i].kind == crate::entity::EntityKind::Character {
            let def = self.loaded.entities[i].def.clone();
            *self.world.story.bestiary.entry(def).or_insert(0) += 1;
        }
        let e = &mut self.loaded.entities[i];
        if knocked {
            // Lying unconscious, out of everything (saved as defeated: `persist` reads it). (SRD 5.2.1, *Knocking Out a
            // Creature*: on 1 HP, not 0.)
            e.lying.knocked_out = true;
            e.lying.wakes = Some((self.world.game_hours() + KNOCKED_OUT_HOURS, e.hostile));
            e.hostile = false;
            e.own_hp = 1;
            e.routine.patrol = None;
            e.routine.schedule = None;
            e.body.moving = false;
            e.ai = Default::default();
            crate::srd::conditions::apply(&mut e.person.own_effects, &crate::srd::ConditionSpec::new(crate::srd::Condition::Unconscious, 0.0));
        } else {
            e.active = false;
        }
        let (uid, pos, spawned_by) = (e.uid, e.body.pos - vec2(0.0, e.body.hitbox.y), e.spawned_by);
        let (feet, loot) = (e.body.pos, e.person.loot.clone());
        // Its body falls in its model's `die` clip, else it is gone in a white burst
        // (`bodies.rs`); down a deadly chasm, nothing is seen of it.
        if !knocked && !gone && !self.body_falls(i) {
            self.show(super::shown::Show::Burst(pos));
        }
        self.persist(i);
        // It stays where it fell holding its loot (`corpses.rs`); knocked out (or a project
        // without corpses) its loot falls to the ground, left behind; down a deadly chasm it is lost.
        if !gone && (knocked || !self.leave_corpse(i, &loot)) {
            self.drop_loot(&loot, feet);
            self.drop_npc_items(i);
        }
        if let Some(zone) = spawned_by {
            self.spawned_defeated(zone);
        }
        let (defeat, at) = (self.project.config.sfx.defeat.clone(), self.loaded.entities[i].body.pos);
        self.show(super::shown::Show::SoundAt(defeat, at));
        if !knocked {
            self.kill_costs_standing(i);
            self.person_died(i);
        }
        self.fire(GameEvent::Defeat, Source::Entity(uid));
    }

    /// Knocked-out characters whose hour is over wake (SRD 5.2.1, *Knocking Out a Creature*: the Short Rest it started
    /// ends, and with it the Unconscious condition): up on its 1 HP or more, hostile again if it was, saved as standing
    /// there. Its experience, loot and *Defeated* triggers were given when it fell; *Was knocked out* stays true. Healing
    /// wakes it at once.
    pub(super) fn knocked_out_wake(&mut self) {
        let now = self.world.game_hours();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            let Some((at, hostile)) = e.lying.wakes.filter(|_| e.lying.knocked_out && e.active) else { continue };
            if now < at && self.hp_of(e) <= 1 {
                continue;
            }
            let e = &mut self.loaded.entities[i];
            (e.lying.knocked_out, e.lying.wakes, e.hostile) = (false, None, hostile);
            e.own_hp = e.own_hp.max(1);
            crate::srd::conditions::remove(&mut e.person.own_effects, crate::srd::Condition::Unconscious);
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(crate::lang::tr_ui("{} comes to").replacen("{}", &name, 1));
            self.persist(i);
        }
    }

    /// `out_cold=`: the knocked-out characters lying on the map and the world's hours until they wake, `Bandit:0.8h`
    /// (by name, else definition); `-` without.
    pub(super) fn out_cold_status(&self) -> String {
        let now = self.world.game_hours();
        let lying: Vec<String> = self.loaded.entities.iter().filter(|e| e.lying.knocked_out && e.active).filter_map(|e| e.lying.wakes.map(|(at, _)| format!("{}:{:.1}h", if e.name.is_empty() { &e.def } else { &e.name }, (at - now).max(0.0)))).collect();
        if lying.is_empty() {
            "-".into()
        } else {
            lying.join(",")
        }
    }

    /// Rolls a defeated character's loot table and puts what drops on the ground around
    /// `feet`, as loot left behind (saved; it goes a while later, `corpses.rs`).
    fn drop_loot(&mut self, loot: &[crate::defs::LootEntry], feet: Vec2) {
        let drops = crate::defs::roll_loot(loot, || rand::gen_range(0.0, 1.0), |lo, hi| rand::gen_range(lo, hi + 1));
        let (u, now) = (self.u(), self.world.total_hours());
        // Several different items fan out a little so each can be seen and picked up.
        for (k, (item, count)) in drops.into_iter().enumerate() {
            self.place_pile(crate::inventory::ItemStack::new(&item, count), feet + super::corpses::loot_spot(k % 6) * u, Some(now));
        }
    }

    pub(super) fn hurt_player(&mut self, dmg: i32) {
        self.hurt_player_by(dmg, None);
    }

    /// [`Self::hurt_player`] with a damage type: the hero's resistances halve it (an immunity:
    /// nothing). Outside a fight the fight's rules hold too (SRD 5.2.1, *Dropping to 0 Hit Points*): no armour taken off
    /// the damage (armour is the AC an attack roll has to reach), temporary hit points first; at 0 HP the hero falls
    /// unconscious and rolls death saving throws ([`Game::falls_outside_fight`]; a hit there already is a failed one), massive
    /// damage kills at once.
    pub(super) fn hurt_player_by(&mut self, dmg: i32, damage_type: Option<crate::srd::DamageType>) {
        if !self.combat.enabled() || self.game_over.is_some() {
            return;
        }
        // In a fight: the turns' damage (0 HP = unconscious and death saves).
        if self.fight.is_some() {
            self.combat_damage(Who::HERO, dmg, damage_type, false, None);
            return;
        }
        let mut taken = self.fight_defenses(Who::HERO).apply(dmg, damage_type);
        if taken <= 0 {
            return;
        }
        // Script hook: the damage can change (0 = none).
        if self.hooked("damage") {
            let m = self.hook("damage", hooks::map([("attacker", "".into()), ("target", "player".into()), ("target_def", "".into()), ("amount", (taken as i64).into()), ("crit", false.into())]));
            taken = hooks::int(&m, "amount", taken as i64).clamp(0, i32::MAX as i64) as i32;
            if taken == 0 {
                return;
            }
        }
        // (Temporary hit points go first.)
        let whole = taken;
        // (What damage ends is over, as in a fight, whoever's hit points take it.)
        self.wake_poisoned(Who::HERO);
        self.hurt_ends(Who::HERO);
        let taken = self.soak_temp_hp(Who::HERO, taken);
        if taken <= 0 {
            self.loaded.entities.hero.fighter.invuln = HURT_INVULN;
            self.disease_fit(Who::HERO, &[damage_type]);
            self.damage_taken(Who::HERO, whole);
            return;
        }
        let before = self.hp();
        let mut hp = (before - taken).max(0);
        // (At 0 HP a beast's shape ends: the hero falls as themselves.)
        if hp == 0 {
            self.hero_falls_as_self();
        }
        // (Death Ward, Relentless Endurance: 1 HP instead of 0, as in a fight.)
        if before > 0 && hp == 0 && (self.death_ward(Who::HERO) || self.relentless(Who::HERO)) {
            hp = 1;
        }
        self.world.hero.hp = Some(hp);
        // (The hero blinks a moment: only the look, it doesn't protect.)
        self.loaded.entities.hero.fighter.invuln = HURT_INVULN;
        self.audio.play(&self.project.config.sfx.hurt);
        self.hurt_feedback();
        let head = (self.player().pos, self.ts() * 1.1);
        self.damage_number(head, taken, NumberKind::Hurt);
        if hp == 0 && crate::srd::combat::massive_damage(before, taken, self.player_max_hp()) {
            self.ui.toast(crate::lang::tr_ui("massive damage").into_owned());
            self.player_defeated();
        } else if hp == 0 {
            self.falls_outside_fight(Who::HERO);
        } else {
            // (Hurt and sick: a contagion's fit, Cackle Fever's laughter.)
            self.disease_fit(Who::HERO, &[damage_type]);
        }
        self.damage_taken(Who::HERO, whole);
    }

    /// The player's HP reached 0: the game-over screen, then the defeat menu.
    pub(super) fn player_defeated(&mut self) {
        self.fight = None;
        // (The hero's fall plays first: `bodies.rs`.)
        // (A killing blow lands first: `shown.rs`.)
        let blow = self.shown.hold.map_or(0.0, |h| h.land);
        self.game_over = Some(-self.game_over_wait() - blow);
        self.events.runner.clear();
        // (With its event goes the line being read: the defeat menu takes the keys.)
        self.ui.take_dialog();
        self.audio.stop_music();
    }

    /// Positive amounts heal, negative amounts hurt (without knockback).
    pub(super) fn heal(&mut self, amount: i32) {
        if !self.combat.enabled() {
            return;
        }
        if amount < 0 {
            self.hurt_player(-amount);
            return;
        }
        let amount = self.heal_hook("player", amount);
        if amount <= 0 {
            return;
        }
        // (A mummy's curse: none comes back.)
        if self.cant_regain_hp(Who::HERO) {
            return self.says_no_healing(Who::HERO);
        }
        if self.fight.is_some() {
            self.combat_heal(Who::HERO, amount);
            self.ui.toast(format!("+{amount} HP"));
            return;
        }
        let hp = (self.hp() + amount).min(self.player_max_hp());
        self.world.hero.hp = Some(hp);
        self.ui.toast(format!("+{amount} HP"));
    }

    // ------------------------------------------------------------ drawing

    /// Starts the player's attack animation for a weapon with `cooldown` seconds between attacks.
    pub(super) fn start_strike(&mut self, cooldown: f32) {
        let len = cooldown.clamp(0.3, 0.6);
        (self.loaded.entities.hero.fighter.strike, self.loaded.entities.hero.fighter.strike_len, self.combat.strike_whole) = (len, len, false);
    }

    /// Starts `who`'s attack animation for an attack roll in a fight (once): its whole clip, the blow at the clip's
    /// hit share, when what the attack does is shown ([`Game::blow_hold`], `shown.rs`). The hero's lasts as their
    /// weapon's swing (0.3 to 0.6 s), a character's [`FIGHT_STRIKE`].
    pub(super) fn start_fight_strike(&mut self, who: Who) {
        if who.is_hero() {
            self.start_strike(self.attack_weapon().swing_time());
            self.combat.strike_whole = true;
        } else if let Some(e) = self.loaded.entities.who_mut(who) {
            (e.fighter.strike, e.fighter.strike_len) = (FIGHT_STRIKE, FIGHT_STRIKE);
        }
    }

    /// Stops `who`'s attack clip in a fight before its swing (a question about the attack is asked first:
    /// `shown.rs`); it stands in its fighting stance meanwhile.
    pub(super) fn stop_fight_strike(&mut self, who: Who) {
        if let Some(e) = self.loaded.entities.who_mut(who) {
            e.fighter.strike = 0.0;
        }
        if who.is_hero() {
            self.combat.strike_whole = false;
        }
    }

    /// How long what is seen of `who`'s attack on `target` waits ([`super::shown::Hold`]), right after its attack
    /// clip started: its release at the clip's blow (its hit share of the clip's length), and a shot's arrival after
    /// its flight. None with `turn fast` (shown at once) and outside fights.
    pub(super) fn blow_hold(&self, who: Who, target: Who, spec: &super::turns::AttackSpec) -> Option<super::shown::Hold> {
        if self.fight.as_ref().is_none_or(|c| c.fast) {
            return None;
        }
        let release = self.strike_left(who) * self.hit_share(who);
        let flight = spec.projectile.as_ref().map_or(0.0, |_| {
            let (hand, _) = self.body_points(who, spec.offhand);
            let (_, chest) = self.body_points(target, false);
            (chest.ground - hand.ground).length() / (SHOT_SPEED * self.ts())
        });
        Some(super::shown::Hold { release, land: release + flight, from: self.shown_queued(), leap: false })
    }

    /// Seconds until the blow of `who`'s attack clip playing in a fight (None: it has come, or `turn fast`).
    pub(super) fn blow_left(&self, who: Who) -> Option<f32> {
        let left = self.strike_left(who);
        if left <= 0.0 || self.fight.as_ref().is_none_or(|c| c.fast) {
            return None;
        }
        let len = self.loaded.entities.who(who).map_or(0.0, |e| e.fighter.strike_len);
        Some(self.hit_share(who) * len - (len - left)).filter(|t| *t > 0.0)
    }

    /// Seconds left of `who`'s attack animation.
    pub(super) fn strike_left(&self, who: Who) -> f32 {
        self.loaded.entities.who(who).map_or(0.0, |e| e.fighter.strike)
    }

    /// World-space combat visuals: sword swing, enemy health bars, defeat puffs.
    pub(super) fn draw_combat_world(&self) {
        let ts = self.ts();
        let u = self.u();
        // (All of it stands upright at the feet it belongs to: `render::iso`.)
        if self.combat.swing > 0.0 {
            self.upright(self.player().pos, || self.draw_swing());
        }
        let shown = |e: &super::RtEntity| self.shown_hp(e.who()).0;
        // (Nothing of one inside a creature: `swallow.rs`.)
        let inside = |e: &super::RtEntity| crate::srd::conditions::swallowed_by(self.effects_of(e)).is_some();
        for e in self.loaded.entities.iter().filter(|e| e.active && e.max_hp > 0 && shown(e) > 0 && e.fighter.bar > 0.0 && !super::companions::down_in(&self.world, e) && !inside(e)) {
            self.upright(e.body.pos, || {
                // Health bars of characters hurt in the last few seconds (fading out), the lost
                // part draining in white.
                let a = (e.fighter.bar / 0.5).min(1.0);
                let w = 14.0 * u;
                let (x, y) = (e.body.pos.x - w / 2.0, e.body.pos.y - ts - 6.0 * u);
                let frac = shown(e) as f32 / e.max_hp as f32;
                draw_rectangle(x - u, y - u, w + 2.0 * u, 4.0 * u, Color::new(0.0, 0.0, 0.0, 0.7 * a));
                draw_rectangle(x, y, w * e.fighter.bar_lag.min(1.0), 2.0 * u, Color::new(1.0, 1.0, 1.0, 0.85 * a));
                draw_rectangle(x, y, w * frac, 2.0 * u, Color::new(0.9, 0.2, 0.2, a));
            });
        }
        // Flames on whoever burns (`Buff::Burning`).
        for e in self.loaded.entities.iter().filter(|e| e.active && crate::srd::conditions::burning(self.effects_of(e)) && !inside(e)) {
            let lying = crate::srd::conditions::rules(self.effects_of(e)).lying;
            self.upright(e.body.pos, || self.draw_flames(e.body.pos, self.who_look_scale(e.who()), flames_on(lying), e.uid));
        }
        if crate::srd::conditions::burning(&self.world.hero.effects) && !self.swallowed(Who::HERO) {
            let lying = crate::srd::conditions::rules(&self.world.hero.effects).lying;
            self.upright(self.player().pos, || self.draw_flames(self.player().pos, self.who_look_scale(Who::HERO), flames_on(lying), 0));
        }
        self.draw_object_fires();
        // Status effects: small colored squares over the head (lower for one lying down).
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            let sick = e.companion.is_some() && !self.member_sick_with(e.uid).is_empty();
            let effects = self.effects_of(e);
            if (effects.is_empty() && !sick) || inside(e) {
                continue;
            }
            let lying = crate::srd::conditions::rules(effects).lying;
            self.upright(e.body.pos, || self.draw_npc_effects(e.body.pos.x, e.body.pos.y - if lying { ts * 0.8 } else { ts * 1.5 + 2.0 * u }, effects, sick));
        }
        for (pos, age) in &self.effects.puffs {
            self.upright(*pos, || {
                let t = age / EFFECT_TIME;
                let c = Color::new(1.0, 1.0, 1.0, 1.0 - t);
                draw_circle_lines(pos.x, pos.y, (3.0 + t * 10.0) * u, 1.5 * u, c);
                for k in 0..6 {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    let d = (4.0 + t * 12.0) * u;
                    draw_rectangle(pos.x + a.cos() * d - u, pos.y + a.sin() * d - u, 2.0 * u, 2.0 * u, c);
                }
            });
        }
    }

    /// Tongues of fire on something with its feet at `at`, drawn `size` times a person's, as far to its sides and as high up as `(side,
    /// up)` says ([`flames_on`]): each rises, thins and goes out, and another follows.
    pub(super) fn draw_flames(&self, at: Vec2, size: f32, (wide, up): (f32, f32), seed: u32) {
        let u = self.u() * size;
        let t = get_time() as f32;
        for k in 0..11u32 {
            let phase = (seed.wrapping_mul(7).wrapping_add(k * 37) % 100) as f32 / 100.0;
            let life = (t * (0.9 + phase * 0.5) + phase).fract();
            let side = ((k as f32 * 2.4 + phase * 6.0).sin() * wide + (t * 5.0 + k as f32).sin() * 0.8) * u;
            let from = (1.0 + (k % 4) as f32 * up) * u;
            let (x, y) = (at.x + side, at.y - from - life * 8.0 * u);
            let (w, h) = ((1.0 - life) * 2.6 * u + 0.4 * u, (1.0 - life * 0.6) * 6.5 * u);
            let alpha = (1.0 - life).min(life * 6.0).clamp(0.0, 1.0);
            for (s, c) in [(1.0, Color::new(1.0, 0.36, 0.08, 0.6 * alpha)), (0.55, Color::new(1.0, 0.82, 0.3, 0.8 * alpha))] {
                draw_circle(x, y, w * s, c);
                draw_triangle(vec2(x - w * s, y), vec2(x + w * s, y), vec2(x + (t * 7.0 + phase * 9.0).sin() * u, y - h * s), c);
            }
        }
    }

    /// The swing's arc and the weapon sweeping along it (upright at the player).
    fn draw_swing(&self) {
        let ts = self.ts();
        let u = self.u();
        {
            // The swing shows the weapon's real reach and arc (turned as the screen shows its
            // direction).
            let d = crate::render::iso::world_dir_to_screen(self.combat.swing_dir);
            let base = d.y.atan2(d.x);
            let arc = self.combat.swing_arc.min(1.4);
            let center = self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0 + 2.0 * u);
            let p = 1.0 - self.combat.swing / SWING_TIME;
            let (a0, a1) = (base - arc, base - arc + 2.0 * arc * p);
            let steps = 8;
            let r = self.combat.swing_reach.max(ts * 0.6);
            for k in 0..steps {
                let t0 = a0 + (a1 - a0) * k as f32 / steps as f32;
                let t1 = a0 + (a1 - a0) * (k + 1) as f32 / steps as f32;
                let alpha = 0.3 + 0.7 * (k as f32 / steps as f32);
                draw_line(
                    center.x + t0.cos() * r,
                    center.y + t0.sin() * r,
                    center.x + t1.cos() * r,
                    center.y + t1.sin() * r,
                    2.0 * u,
                    Color::new(1.0, 1.0, 0.85, alpha),
                );
            }
            // The weapon itself (out of the hand meanwhile) sweeps along the arc. Item icons
            // point up-right, so they are turned by the arc's angle + 45 degrees.
            let icon = self.world.hero.equipment.item(crate::defs::EquipSlot::Weapon).and_then(|id| self.project.db.item(id)).map(|d| d.icon.clone());
            let painted = self.player_appearance().is_some_and(|a| self.figure_animates(&a));
            if let Some(icon) = icon.filter(|_| !painted) {
                let at = center + vec2(a1.cos(), a1.sin()) * (r * 0.5).max(ts * 0.45);
                self.assets.draw_picture_rotated(&icon, at, a1 + std::f32::consts::FRAC_PI_4, 1.0, WHITE);
            }
        }
    }

    /// Draws projectile `k` (in the depth-sorted world drawing, see `Game::draw`).
    pub(super) fn draw_projectile(&self, k: usize) {
        let Some(p) = self.effects.projectiles.get(k).filter(|p| p.wait <= 0.0) else { return };
        // Drawn standing at the ground point under it (the upright camera there): its height over that.
        let h = crate::render::iso::HEIGHT;
        let at = p.pos - vec2(0.0, p.height() * h);
        // (Pointing where it flies on the screen: along the ground as the view shows it, and up or down.)
        let d = crate::render::iso::lay(p.vel) - vec2(0.0, p.climb() * p.vel.length() * h);
        let angle = d.y.atan2(d.x);
        let drawn = match &p.sprite {
            ShotLook::Frames(s) => self.assets.draw_frame_rotated(&s.texture, s.frame, at, angle, WHITE),
            // (A shot's own picture is drawn as it is; a thrown weapon flies as its icon, a whole tile's square: that one is
            // drawn at a weapon's size in the hand.)
            ShotLook::Picture(f) => {
                let scale = self.assets.picture_size(f).filter(|s| s.min_element() > 12.0).map_or(1.0, |s| THROWN_SIDE / s.max_element());
                self.assets.draw_picture_rotated(f, at, angle, scale, WHITE)
            }
        };
        if !drawn {
            let u = self.u();
            draw_line(at.x, at.y, at.x - d.x * 0.03, at.y - d.y * 0.03, 1.5 * u, WHITE);
        }
    }

    /// `shots=`: the shots flying, each `NAME:X,Y+H>X,Y+H@P` (its sheet's or picture's name; where it started and where it ends: the ground
    /// point in tiles, the height over it in world pixels; P how much of the way it has flown); `-` without any.
    pub(super) fn shots_status(&self) -> String {
        if self.effects.projectiles.is_empty() {
            return "-".into();
        }
        let ts = self.ts();
        let list: Vec<String> = self
            .effects.projectiles
            .iter()
            .map(|p| {
                let dir = p.vel.normalize_or_zero();
                let (a, b) = (p.pos - dir * p.traveled, p.pos + dir * p.dist_left);
                let done = p.traveled / (p.traveled + p.dist_left).max(1e-3);
                format!("{}:{:.2},{:.2}+{:.1}>{:.2},{:.2}+{:.1}@{done:.2}", p.sprite.name(), a.x / ts, a.y / ts, p.heights.0, b.x / ts, b.y / ts, p.heights.1)
            })
            .collect();
        format!("[{}]", list.join(" "))
    }

    /// The player status in the top-left corner: a framed panel with a small portrait, the
    /// hero's name, the HP bar with its numbers, the spell slots (a caster's), the level and the ammo of a
    /// ranged weapon.
    pub(super) fn draw_hud(&self) {
        let _font = super::text::role(super::text::Role::Hud);
        if !self.combat.enabled() {
            return;
        }
        const HEART: f32 = 18.0;
        const PAD: f32 = 8.0;
        let (x0, y0) = (10.0, 10.0);
        // (As shown: a blow still to land hasn't taken its hit points yet, `shown.rs`.)
        let hp = self.shown_hp(Who::HERO).0;
        let max_hp = self.player_max_hp().max(1);
        // (Temporary hit points after them: "34 / 44 +8".)
        let temp = self.world.hero.temp_hp;
        let hp_text = if temp > 0 { format!("{} / {max_hp} +{temp}", hp.max(0)) } else { format!("{} / {max_hp}", hp.max(0)) };
        let name = self.world.person.name.trim().to_string();
        let magic = self.magic_on();
        let levels = self.progression_on();
        let level_text = format!("Lv {}", self.world.player_level());
        let ammo = self.hud_ammo();
        // Sizes: the text column is as wide as its widest line.
        let portrait = Rect::new(x0 + PAD, y0 + PAD, 44.0, 60.0);
        let tx = portrait.right() + 10.0;
        let name_w = measure_text(&name, None, 22, 1.0).width;
        // The Armor Class right of the name, as the Character tab counts it.
        let ac_text = format!("{} {}", crate::lang::tr_ui("AC"), self.armor_class());
        let ac_w = measure_text(&ac_text, None, 16, 1.0).width + 14.0;
        // The HP bar: wide enough for its numbers, the dodge pip and the shield after it.
        let hp_w = (measure_text(&hp_text, None, 16, 1.0).width + 24.0).max(150.0);
        let hearts_w = hp_w + 40.0;
        let bar_w = hp_w.max(120.0);
        let level_w = measure_text(&level_text, None, 15, 1.0).width + 6.0;
        let badges_w = self.effect_badges_width();
        let col_w = (name_w + ac_w)
            .max(hearts_w)
            .max(badges_w)
            .max(if magic { bar_w + 34.0 } else { 0.0 })
            .max(if levels { bar_w + level_w } else { 0.0 })
            .max(if ammo.is_some() { 80.0 } else { 0.0 });
        let mut h = 24.0 + HEART + 6.0;
        // (Spell slots: a row of pips per level group that fits the column; a high-level caster's take two rows.)
        let pip_rows = if magic && self.spellcasting(Who::HERO).is_some() { slot_pip_rows(&self.slot_max(Who::HERO), col_w) } else { Vec::new() };
        if magic {
            h += 16.0 * pip_rows.len().max(1) as f32;
        }
        if levels {
            h += 14.0;
        }
        if !self.effect_badges().is_empty() {
            h += 20.0;
        }
        if ammo.is_some() {
            h += 22.0;
        }
        let frame = Rect::new(x0, y0, tx + col_w + PAD + 2.0 - x0, h.max(portrait.h) + 2.0 * PAD);
        self.hud.bottom.set(frame.bottom());
        self.hud.right.set(frame.right());
        self.hud_part(frame);
        // "Sneaking" under the panel (companions' rows go below it); inside a creature, which one (`swallow.rs`).
        if let Some(by) = self.swallower(Who::HERO) {
            let line = crate::lang::tr_ui("Swallowed by {}").replacen("{}", &self.who_name(by), 1);
            let (x, y) = (frame.x + 4.0, frame.bottom() + 6.0);
            super::skin::toast_box(Rect::new(x - 4.0, y, super::text::measure_plain(&line, 18.0).width + 12.0, 24.0), 1.0);
            self.hud_text(x + 2.0, y + 18.0, super::text::draw_plain(&line, x + 2.0, y + 18.0, 18.0, super::skin::text(super::skin::Text::Negative, Color::new(1.0, 0.45, 0.35, 1.0))));
            self.hud.bottom.set(y + 24.0);
        } else if self.sneaking() {
            self.draw_sneak_hint(frame.x + 4.0, frame.bottom() + 18.0);
            self.hud.bottom.set(frame.bottom() + 24.0);
        }

        // Frame: the skin's HUD picture, or a dark backing with a gold border, an inner line and
        // corner studs (high contrast: opaque black, a bright yellow border).
        super::skin::hud_frame(frame);
        let dim_gold = super::skin::hud_dim_line();

        // Portrait: the hero as dressed now, on a darker plate.
        draw_rectangle(portrait.x, portrait.y, portrait.w, portrait.h, Color::new(0.0, 0.0, 0.0, 0.45));
        draw_rectangle_lines(portrait.x, portrait.y, portrait.w, portrait.h, 1.5, dim_gold);
        if let Some(a) = self.player_appearance() {
            let (fw, fh) = self.character_frame_size(&a);
            let scale = ((portrait.w - 4.0) / fw).min((portrait.h - 4.0) / fh);
            let (w, hh) = (fw * scale, fh * scale);
            let gear = self.player_gear();
            self.draw_character_in(&a, &gear, Rect::new(portrait.x + (portrait.w - w) / 2.0, portrait.bottom() - 2.0 - hh, w, hh));
        }

        // Name, Armor Class.
        let mut y = y0 + PAD;
        draw_text(&name, tx + 1.0, y + 19.0, 22.0, Color::new(0.0, 0.0, 0.0, 0.7));
        draw_text(&name, tx, y + 18.0, 22.0, super::skin::text(super::skin::Text::Title, Color::new(1.0, 0.86, 0.45, 1.0)));
        let w = measure_text(&ac_text, None, 16, 1.0).width;
        draw_text(&ac_text, tx + col_w - w, y + 17.0, 16.0, super::skin::dim());
        y += 24.0;

        // HP: a bar with "34 / 44" on it (the SRD's hit points outgrew hearts).
        super::skin::bar(super::skin::Bar::Hp, tx, y + 1.0, hp_w, HEART, hp as f32 / max_hp as f32);
        {
            let _numbers = super::text::role(super::text::Role::Number);
            let tw = measure_text(&hp_text, None, 16, 1.0).width;
            draw_text(&hp_text, tx + (hp_w - tw) / 2.0 + 1.0, y + HEART - 1.0, 16.0, Color::new(0.0, 0.0, 0.0, 0.8));
            draw_text(&hp_text, tx + (hp_w - tw) / 2.0, y + HEART - 2.0, 16.0, WHITE);
        }
        y += HEART + 6.0;

        // Status effects: a badge each, with the seconds left.
        y += self.draw_effect_badges(tx, y - 1.0);

        // Spell slots left (a caster's): a pip per slot by level.
        if !pip_rows.is_empty() {
            let (max, left) = (self.slot_max(Who::HERO), self.slots_left(Who::HERO));
            for row in &pip_rows {
                let mut x = tx;
                for &k in row {
                    draw_text(format!("{}", k + 1), x, y + 9.0, 14.0, Color::new(0.75, 0.82, 1.0, 1.0));
                    x += PIP_LABEL;
                    for n in 0..max[k] {
                        let full = n < left[k];
                        super::skin::bar(super::skin::Bar::Mana, x, y + 1.0, 7.0, 8.0, if full { 1.0 } else { 0.0 });
                        x += PIP;
                    }
                    x += PIP_GAP;
                }
                y += 16.0;
            }
        }

        // Level and the experience bar (progress towards the next level).
        if levels {
            let (have, need) = self.xp_progress();
            let (bx, bh) = (tx, 6.0);
            super::skin::bar(super::skin::Bar::Xp, bx, y, bar_w, bh, have as f32 / need.max(1) as f32);
            draw_text(&level_text, bx + bar_w + 6.0, y + 7.0, 15.0, Color::new(1.0, 0.86, 0.45, 1.0));
            y += 14.0;
        }

        // Ammo of an equipped bow / crossbow.
        if let Some((sprite, n)) = ammo {
            if let Some(s) = &sprite {
                self.assets.draw_icon_in(s, Rect::new(tx - 2.0, y - 2.0, 20.0, 20.0), WHITE);
            }
            let col = if n == 0 { super::skin::text(super::skin::Text::Negative, Color::new(1.0, 0.4, 0.4, 1.0)) } else { super::skin::normal() };
            draw_text(format!("x{n}"), tx + 22.0, y + 13.0, 18.0, col);
        }
    }

    /// Icon and count of the ammo the equipped ranged weapon uses (None = no such weapon).
    fn hud_ammo(&self) -> Option<(Option<String>, u32)> {
        let db = &self.project.db;
        let d = self.world.hero.equipment.item(crate::defs::EquipSlot::Weapon).and_then(|id| db.item(id))?;
        let ammo = d.weapon.as_ref()?.ranged.as_ref()?.ammo.clone();
        if ammo.is_empty() {
            return None;
        }
        // (The ammunition the next shot takes, else the weapon's own at 0.)
        let (id, n) = self.next_ammo(Who::HERO, &ammo).map_or((ammo, 0), |(id, n, _)| (id, n));
        Some((db.item(&id).map(|a| a.icon.clone()), n))
    }

    pub(super) fn draw_game_over(&self) {
        // (Not while the hero still falls.)
        let Some(t) = self.game_over.filter(|t| *t >= 0.0) else { return };
        let (w, h) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.25, 0.0, 0.0, (t / 0.8).min(0.75)));
        // The defeat menu shows the message once it is open.
        if self.defeat_menu_open() {
            return;
        }
        let msg = "You were defeated";
        let m = measure_text(msg, None, 48, 1.0);
        draw_text(msg, (w - m.width) / 2.0, h / 2.0, 48.0, WHITE);
    }
}

/// The right half of a heart (drawn in the empty color to show half hearts).
pub(super) fn draw_heart_right_half(x: f32, y: f32, s: f32, c: Color) {
    let r = s * 0.28;
    draw_circle(x + s * 0.7, y + s * 0.32, r, c);
    draw_rectangle(x + s * 0.5, y + s * 0.15, s * 0.2, s * 0.3, c);
    draw_triangle(vec2(x + s * 0.5, y + s * 0.42), vec2(x + s * 0.96, y + s * 0.42), vec2(x + s * 0.5, y + s * 0.92), c);
}

pub(crate) fn draw_heart(x: f32, y: f32, s: f32, c: Color) {
    let r = s * 0.28;
    draw_circle(x + s * 0.3, y + s * 0.32, r, c);
    draw_circle(x + s * 0.7, y + s * 0.32, r, c);
    draw_triangle(vec2(x + s * 0.04, y + s * 0.42), vec2(x + s * 0.96, y + s * 0.42), vec2(x + s * 0.5, y + s * 0.92), c);
}

#[cfg(test)]
mod shot_tests {
    use super::*;

    /// The height a line from `a` to `b` has over ground point `g` (`g` on the line's way over the ground).
    fn height_over(a: Aloft, b: Aloft, g: Vec2) -> f32 {
        let t = (g - a.ground).length() / (b.ground - a.ground).length();
        a.height + (b.height - a.height) * t
    }

    #[test]
    fn a_hit_flies_from_the_hand_to_the_chest_at_any_height() {
        // A hero on a pier's deck (12 px) shoots at a foe on the quay, a tall troll at a halfling, and back.
        let hand_on_deck = Aloft { ground: vec2(1060.0, 548.0), height: 12.0 + 19.0 };
        let chest_on_quay = Aloft { ground: vec2(850.0, 560.0), height: 24.0 };
        assert_eq!(shot_line(hand_on_deck, chest_on_quay, true, 1.0, 64.0, 1.0), (hand_on_deck, chest_on_quay));
        let troll_hand = Aloft { ground: vec2(100.0, 100.0), height: 46.0 };
        let halfling_chest = Aloft { ground: vec2(260.0, 180.0), height: 13.0 };
        let (a, b) = shot_line(troll_hand, halfling_chest, true, -1.0, 64.0, 0.6);
        assert_eq!((a, b), (troll_hand, halfling_chest));
        // Halfway it is halfway down: a straight line, no arc.
        assert!((height_over(a, b, (a.ground + b.ground) / 2.0) - (46.0 + 13.0) / 2.0).abs() < 1e-3);
    }

    /// How far from the chest the line from `a` to `b` passes on the screen.
    fn passes_by(a: Aloft, b: Aloft, chest: Aloft) -> f32 {
        let (p, q, c) = (on_screen(a), on_screen(b), on_screen(chest));
        let d = (q - p).normalize();
        ((c - p) - d * (c - p).dot(d)).length()
    }

    #[test]
    fn a_miss_passes_clear_of_the_target_and_flies_on() {
        let hand = Aloft { ground: vec2(0.0, 0.0), height: 18.0 };
        // Across the screen (the map's east-north-east), up the screen (north-west), down it (south-east).
        for to in [vec2(160.0, -80.0), vec2(-120.0, -120.0), vec2(100.0, 100.0), vec2(160.0, 0.0)] {
            let chest = Aloft { ground: to, height: 24.0 };
            let (a, b) = shot_line(hand, chest, false, 1.0, 64.0, 1.0);
            assert_eq!(a, hand, "it leaves the hand");
            // On past the target, about the way asked further over the ground.
            assert!((b.ground - hand.ground).length() > to.length() + 50.0, "{to}: {b:?}");
            // Clear of the body on the screen: past its shoulder or over its head, never across it.
            let by = passes_by(a, b, chest);
            assert!(by >= MISS_BESIDE.min(MISS_OVER) * 0.9, "{to}: {by}");
            let (p, c) = (on_screen(b), on_screen(chest));
            let across = (on_screen(chest) - on_screen(hand)).normalize();
            if across.x.abs() > 0.5 {
                // (A line across the screen: over the head, at the target's depth.)
                assert!(p.y < c.y, "over it, not in front of its legs: {to}");
            }
            // A larger creature (an ogre: 2) is missed by more, a small one (0.5) by less.
            let (_, big) = shot_line(hand, chest, false, 1.0, 64.0, 2.0);
            let (_, small) = shot_line(hand, chest, false, 1.0, 64.0, 0.5);
            assert!(passes_by(hand, big, chest) > by * 1.7 && passes_by(hand, small, chest) < by * 0.6, "{to}");
        }
        // Up the screen, the two sides are the two shoulders.
        let chest = Aloft { ground: vec2(-120.0, -120.0), height: 24.0 };
        let (_, r) = shot_line(hand, chest, false, 1.0, 64.0, 1.0);
        let (_, l) = shot_line(hand, chest, false, -1.0, 64.0, 1.0);
        assert!((on_screen(r).x - on_screen(chest).x) * (on_screen(l).x - on_screen(chest).x) < 0.0);
        // A target where the shooter stands: no way to miss it by.
        assert_eq!(shot_line(hand, hand, false, 1.0, 64.0, 1.0), (hand, hand));
    }
}

/// A spell slot pip's step, a level's number before its pips, the gap after them (HUD pixels).
const PIP: f32 = 9.0;
const PIP_LABEL: f32 = 10.0;
const PIP_GAP: f32 = 6.0;

/// The spell slot levels (indices) of each row of the HUD's pips: the levels with slots in order, a new row when
/// the next level's number and pips don't fit `width` any more (a level-20 full caster's take two rows).
pub(super) fn slot_pip_rows(max: &[u32; 9], width: f32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for k in (0..9).filter(|k| max[*k] > 0) {
        let w = PIP_LABEL + PIP * max[k] as f32;
        match rows.last_mut() {
            Some(row) if used + w <= width => {
                row.push(k);
                used += w + PIP_GAP;
            }
            _ => {
                rows.push(vec![k]);
                used = w + PIP_GAP;
            }
        }
    }
    rows
}

#[cfg(test)]
mod pip_tests {
    use super::*;

    /// A level-20 full caster's slots (4, 3, 3, 3, 3, 2, 2, 1, 1) wrap into rows that stay inside the frame's
    /// column; a level-1 caster's two slots take one.
    #[test]
    fn spell_slot_pips_wrap_inside_the_frame() {
        let full = [4, 3, 3, 3, 3, 2, 2, 1, 1];
        let rows = slot_pip_rows(&full, 190.0);
        assert!(rows.len() >= 2, "{rows:?}");
        assert_eq!(rows.iter().flatten().count(), 9, "every level shown once");
        for row in &rows {
            let w: f32 = row.iter().map(|k| PIP_LABEL + PIP * full[*k] as f32).sum::<f32>() + PIP_GAP * (row.len() - 1) as f32;
            assert!(w <= 190.0, "{row:?}: {w}");
        }
        assert_eq!(slot_pip_rows(&[2, 0, 0, 0, 0, 0, 0, 0, 0], 190.0), vec![vec![0]]);
        assert!(slot_pip_rows(&[0; 9], 190.0).is_empty());
    }
}
