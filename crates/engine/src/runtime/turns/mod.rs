//! Turn-based combat (the SRD's): a fight starts where hostiles notice the party or the hero
//! attacks, everyone near rolls initiative and acts in turns on the tile grid (5 ft a tile):
//! movement up to the speed, one action, one bonus action, one reaction a round. Attacks roll
//! against armor class ([`crate::srd::combat`]), creatures at 0 HP die, the hero and party
//! members fall unconscious and make death saving throws. Exploration (free movement) resumes
//! when no enemy is left. `ai.rs` plays the characters' turns, `ui.rs` draws the bars, overlays
//! and the log and reads the player's input.

mod actions;
mod ai;
mod ai_cast;
pub(in crate::runtime) mod casting;
mod features;
mod mastery;
mod monster_actions;
mod reactions;
pub(in crate::runtime) mod menu;
mod throwing;
mod ui;
pub(in crate::runtime) mod vision;

pub(super) use actions::TurnAct;
pub(super) use casting::CastAt;

use gfx::prelude::*;

use super::combat::ShotLook;
use super::juice::NumberKind;
use super::shown::Show;
use super::Game;
use crate::entity::{EntityKind, Facing};
use crate::grid::{feet_spot, feet_tile, TilePos};
use crate::srd::combat::{self as rules, AttackSituation, Cover, DeathOutcome, DeathSaves};
use crate::srd::conditions::{self, Condition, ConditionSpec};
use crate::srd::{Ability, DamageType, Mode};

/// How far (tiles) from where it starts a fight draws everyone in.
pub(super) const JOIN_TILES: f32 = 12.0;
/// A fleeing enemy this far (tiles) from every foe has left the fight.
pub(super) const FLED_TILES: f32 = 15.0;
/// How far (steps) a foe's way to the party is looked for when deciding whether it can get at it.
const REACH_STEPS: i32 = 40;
/// Seconds between the death saves of the party's turns without foes ([`Game::falls_outside_fight`]): each is seen.
const SAVE_PAUSE: f32 = 1.2;

/// Who a combatant is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Who {
    Player,
    Npc(u32),
}

impl Who {
    /// The runtime uid of anyone but the hero.
    pub(super) fn uid(self) -> Option<u32> {
        match self {
            Who::Player => None,
            Who::Npc(uid) => Some(uid),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Party,
    Enemy,
}

/// One combatant in the turn order.
#[derive(Clone, Debug)]
pub(super) struct Fighter {
    pub who: Who,
    /// Its name ("player", a character's name or definition id), kept for when it is gone.
    pub key: String,
    pub side: Side,
    pub init: i32,
    pub dex: i32,
    /// Skips its first turn (round 1).
    pub surprised: bool,
    /// Its turns are played by the AI (enemies, allies, party members left to it).
    pub ai: bool,
    /// The hero and party members at 0 HP.
    pub saves: DeathSaves,
    pub down: bool,
    /// Out of the fight (dead, fled).
    pub out: bool,
    /// Took the Dodge action (until its next turn).
    pub dodging: bool,
    /// Can't be seen (Hide, until it attacks or casts a spell with words, or a foe finds it).
    pub hidden: bool,
    /// Its Stealth total when it hid: the DC to find it with Perception (SRD 5.2.1, *Hide*).
    pub hide_total: i32,
    /// Its reaction is spent until its next turn.
    pub reacted: bool,
    /// Readied an attack (Ready): the next foe entering its reach.
    pub readied: bool,
    /// A readied spell (its id and slot, paid): cast at the first foe that comes within its
    /// range, while its concentration holds.
    pub readied_spell: Option<(String, u32)>,
    /// Who it is grappling.
    pub grappling: Option<Who>,
    /// What its class features keep going (rage, inspiration, temporary hit points…).
    pub fx: features::ClassFx,
    /// The weapons it threw and hasn't picked up again.
    pub thrown: Vec<throwing::Thrown>,
    /// A monster's recharge, uses, legendary points, regeneration (`monster_actions.rs`).
    pub mon: monster_actions::MonsterFx,
}

/// What the player-controlled turn's cursor does on Confirm.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Aim {
    /// Walk to a reachable tile (an enemy in reach is attacked).
    Move,
    Attack,
    /// Two-weapon fighting: the off-hand's attack (a bonus action).
    OffHand,
    Help,
    Grapple,
    Shove,
    /// A spell at a slot level (0 = a cantrip).
    Cast(String, u32),
    /// A class action (its id).
    Feature(String),
}

/// The current turn's economy.
#[derive(Clone, Debug, Default)]
pub(super) struct Turn {
    /// Feet moved and the speed (doubled by Dash).
    pub moved: u32,
    pub speed: u32,
    pub action: bool,
    pub bonus: bool,
    pub disengaged: bool,
    /// Attacks left of the Attack action (Multiattack).
    pub attacks_left: u32,
    /// It took the Attack action (the off-hand's bonus attack may follow).
    pub attacked: bool,
    /// An attack of its Attack action was made with a light weapon in the right hand (the
    /// off-hand's bonus attack may follow, also when that one was thrown).
    pub light: bool,
    /// The AI walked already this turn.
    pub ai_walked: bool,
    /// The AI teleported already this turn (`Game::ai_hop_step`).
    pub hopped: bool,
    /// The free object interaction is used (drawing or stowing a weapon): the next takes the
    /// action.
    pub interacted: bool,
    /// A spell slot was spent on this turn (SRD 5.2.1: one spell with a spell slot a turn).
    pub slot_spent: bool,
    /// The turn of one down in the party's turns without foes: its death save comes after a moment
    /// ([`Combat::ai_t`]), so that it is seen ([`Game::falls_outside_fight`]).
    pub save_due: bool,
}

/// An attack, ready to roll.
#[derive(Clone, Debug, Default)]
pub(super) struct AttackSpec {
    pub name: String,
    /// The poison item coating the weapon or ammunition (`poisons.rs`; "" = none).
    pub poison: String,
    pub bonus: i32,
    /// Damage dice with the modifier ("1d8+3").
    pub dice: String,
    pub damage_type: Option<DamageType>,
    pub ranged: bool,
    /// Melee reach / ranged normal and long range, in tiles.
    pub reach: i32,
    pub range: i32,
    pub long: i32,
    /// The lowest natural d20 that is critical (20; 19 for a keen blade).
    pub crit_on: u32,
    /// A condition a hit gives (a weapon's, a touch's).
    pub effect: Option<ConditionSpec>,
    pub projectile: Option<crate::runtime::combat::ShotLook>,
    /// Brutal Critical: more weapon dice on a critical melee hit.
    pub brutal: u32,
    /// Great Weapon Fighting: damage dice of 1 or 2 count as 3.
    pub reroll_low: bool,
    /// The ability it uses (rage's damage: STR); `None` = unknown (a monster's).
    pub ability: Option<Ability>,
    /// A spell attack (no weapon riders).
    pub spell: bool,
    /// One of Flurry of Blows' strikes (Open Hand Technique).
    pub flurry: bool,
    /// A finesse weapon (Sneak Attack).
    pub finesse: bool,
    /// A loading weapon: one attack with it per action.
    pub loading: bool,
    /// Rolled with disadvantage (a heavy weapon in Small hands).
    pub disadvantage: bool,
    /// A melee weapon thrown (a spear, a dagger, a javelin): the AI walks up and strikes instead
    /// when it can reach a foe this turn.
    pub thrown: bool,
    /// More damage of other types on a hit (a monster's: a dragon's bite's fire).
    pub extra: Vec<crate::srd::DamagePart>,
    /// What a hit does besides damage (a monster's: a wolf's bite knocks prone).
    pub riders: Vec<crate::srd::HitRider>,
    /// What makes the hit: a plain weapon, a silvered one, magic (resistances to nonmagical
    /// attacks).
    pub hit: crate::srd::HitKind,
    /// A net (SRD 5.2.1): no attack roll but a Dexterity save, restrained on a failure (escape DC
    /// 10; Huge or larger: no effect), no damage (`throwing.rs`).
    pub net: bool,
    /// The animation its hits play on the target (a weapon's, an attack's; "" = none).
    pub anim: String,
    /// The bonus attack with the weapon in the left hand (two-weapon fighting): a throw throws
    /// that one.
    pub offhand: bool,
    /// The weapon's mastery property, when the attacker's Weapon Mastery covers it (`mastery.rs`).
    pub mastery: Option<crate::defs::Mastery>,
    /// The ability modifier the attack uses (Graze's damage, Topple's DC, what Cleave leaves out).
    pub ability_mod: i32,
}

/// A hit that would drop a foe to 0 HP, held while the player chooses: kill or knock out.
#[derive(Clone, Debug)]
pub(super) struct PendingBlow {
    pub who: Who,
    pub target: Who,
    /// Its damage parts (rolled), before the target's defenses.
    pub parts: Vec<(i32, Option<DamageType>)>,
    pub crit: bool,
    pub hit: crate::srd::HitKind,
}

/// Where a creature can walk this turn: the tiles it may end on (tile -> feet it costs, the tile
/// before it; the map the overlay, clicks and the AI read) and the allies' tiles it only passes.
/// (Until 0.31 a path through an ally's tile was lost: the walk didn't happen.) Kept in the tiles' order: of tiles as good
/// as one another the AI takes the first, so the same seed gives the same fight (a hash map's order differs every run).
#[derive(Clone, Debug, Default)]
pub(super) struct Reach {
    pub tiles: std::collections::BTreeMap<TilePos, (u32, TilePos)>,
    pub passed: std::collections::BTreeMap<TilePos, (u32, TilePos)>,
}

impl std::ops::Deref for Reach {
    type Target = std::collections::BTreeMap<TilePos, (u32, TilePos)>;
    fn deref(&self) -> &Self::Target {
        &self.tiles
    }
}

pub(super) struct Combat {
    pub round: u32,
    /// A turn of the current round has begun: the round counts on the clock when the fight
    /// ends in it (`Game::round_passed`).
    pub begun: bool,
    pub order: Vec<Fighter>,
    /// Index into `order`.
    pub current: usize,
    pub turn: Turn,
    /// An ally helped against this target (the next attack against it has advantage).
    pub helped: Vec<Who>,
    pub cursor: TilePos,
    pub aim: Aim,
    /// A walk on screen: the tiles left, and the seconds to the next one.
    pub walking: Vec<TilePos>,
    /// Seconds before the AI's next step (its pace).
    pub ai_t: f32,
    /// Readable lines of what happened (the newest last).
    pub log: Vec<String>,
    /// The AI acts without pausing (autoplay `turn fast`).
    pub fast: bool,
    /// The fight is decided: ends after the current animation.
    pub over: bool,
    /// Shove pushes a tile away instead of knocking prone.
    pub shove_push: bool,
    /// The action bar's selected entry (the keys).
    pub selected: usize,
    /// An attack to make once the walk there ends (a click on a foe out of reach).
    pub then_attack: Option<Who>,
    /// Items to pick up once the walk next to them ends (a right-click on a pile out of reach).
    pub then_pick_up: Option<TilePos>,
    /// The current fighter's reachable tiles (the overlay, clicks), and what they were for.
    pub reach: Reach,
    /// The choice window over the action bar (Cast, Class, Attack: strike or throw).
    pub menu: Option<menu::FightMenu>,
    /// How the aimed Attack uses a weapon that can be thrown too: Some(true) = throw it,
    /// Some(false) or None = strike.
    pub attack_mode: Option<bool>,
    pub reach_key: Option<(usize, u32, u32, u32, TilePos, u64)>,
    /// The mouse's last screen position (the cursor follows it when it moves).
    pub mouse_last: Vec2,
    /// Once-per-turn features used in the current turn (Sneak Attack…), by whom.
    pub once: Vec<(Who, &'static str)>,
    /// A scroll being read: its spell is aimed (used up when cast).
    pub scroll: Option<String>,
    /// A spell cast from an item being aimed (its charges are spent when cast).
    pub item_cast: Option<crate::runtime::magic_items::ItemCast>,
    /// A finishing blow waiting for the player's Kill / Knock out.
    pub pending_blow: Option<PendingBlow>,
    /// An attack held for the hero's reaction (the Reaction window).
    pub pending_react: Option<reactions::PendingReact>,
    /// The hero's answer about Divine Smite for the hit being landed.
    pub smite_decided: Option<reactions::ReactChoice>,
    /// The smite spells (`SpellCast::AfterHit`) and slots offered for the hit being landed (slot 0:
    /// without a slot, Paladin's Smite); `ReactChoice::SmiteSpell(k)` is the `k`th.
    pub smite_spells: Vec<(String, u32)>,
    /// The damage being dealt knocks out instead of killing.
    pub knocking: bool,
    /// The hero's ammunition shot in this fight (item, count): half is found again after it.
    pub shot: Vec<(String, u32)>,
    /// The AI shoved or grappled these (target, round): once per target and round.
    pub ai_wrestled: Vec<(Who, u32)>,
    /// The move the hero started the fight with and its target: aimed when the hero's first
    /// turn comes (the SRD's initiative decides when that is).
    pub opening: Option<(Aim, Option<u32>, Who)>,
    /// The enemies that hadn't noticed the hero when the hero started the fight (uids).
    pub unnoticed: Vec<u32>,
    /// The marks of weapon masteries (Sap, Slow, Vex) until they lapse.
    pub mastery: mastery::MasteryFx,
    /// Time stopped (`SpellPart::ExtraTurns`: Time Stop): whose it is and the turns in a row it has left.
    pub stopped: Option<(Who, u32)>,
    /// The spell of a minute or more the hero opened the fight with from the action bar (Tsunami): cast on the
    /// hero's first turn, before the foes act, as the casting began before they noticed. Gone after that turn.
    pub long_cast: Option<String>,
}

/// What a fight log keeps.
const LOG_LEN: usize = 40;

impl Combat {
    pub(super) fn current(&self) -> &Fighter {
        &self.order[self.current]
    }

    pub(in crate::runtime) fn fighter(&self, who: Who) -> Option<&Fighter> {
        self.order.iter().find(|f| f.who == who)
    }

    pub(in crate::runtime) fn fighter_mut(&mut self, who: Who) -> Option<&mut Fighter> {
        self.order.iter_mut().find(|f| f.who == who)
    }

    pub(super) fn log(&mut self, line: String) {
        self.log.push(line);
        let extra = self.log.len().saturating_sub(LOG_LEN);
        self.log.drain(..extra);
    }
}

impl Game {
    // ------------------------------------------------------------------------- who is who

    pub(super) fn who_index(&self, who: Who) -> Option<usize> {
        match who {
            Who::Player => None,
            // (Not a summoned creature that vanished this frame: it is gone for the fight.)
            Who::Npc(uid) => self.loaded.entities.iter().position(|e| e.uid == uid && !e.gone),
        }
    }

    pub(super) fn who_pos(&self, who: Who) -> Vec2 {
        match who {
            Who::Player => self.player().pos,
            Who::Npc(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map_or(Vec2::ZERO, |e| e.body.pos),
        }
    }

    pub(super) fn who_tile(&self, who: Who) -> TilePos {
        feet_tile(self.who_pos(who), self.ts())
    }

    /// How many tiles across `who` takes (1; Large 2, Huge 3, Gargantuan 4).
    pub(super) fn space_n(&self, who: Who) -> i32 {
        rules::space_tiles(self.who_size(who))
    }

    /// The top-left tile of `who`'s space.
    pub(super) fn space_anchor(&self, who: Who) -> TilePos {
        rules::space_anchor(self.who_tile(who), self.space_n(who))
    }

    /// Every tile of `who`'s space.
    pub(super) fn who_space(&self, who: Who) -> Vec<TilePos> {
        rules::footprint(self.space_anchor(who), self.space_n(who))
    }

    /// The distance in tiles between two fighters' spaces (1 = next to each other).
    pub(super) fn who_dist(&self, a: Who, b: Who) -> i32 {
        rules::space_dist(self.space_anchor(a), self.space_n(a), self.space_anchor(b), self.space_n(b))
    }

    /// The distance in tiles from `who`'s space to tile `t`.
    pub(super) fn dist_to(&self, who: Who, t: TilePos) -> i32 {
        rules::space_dist(self.space_anchor(who), self.space_n(who), t, 1)
    }

    /// Where the feet of an `n`-tile creature stand when its space's top-left tile is `anchor`.
    pub(super) fn space_feet(&self, anchor: TilePos, n: i32) -> Vec2 {
        let feet = feet_spot(rules::space_feet_tile(anchor, n), self.ts());
        // (An even width: the feet on the line between the two middle columns.)
        if n % 2 == 0 {
            feet - vec2(self.ts() * 0.5, 0.0)
        } else {
            feet
        }
    }

    pub(super) fn who_name(&self, who: Who) -> String {
        match who {
            Who::Player => self.world.player_name.clone(),
            Who::Npc(uid) => self.entity_display_name(uid).unwrap_or_else(|| "?".into()),
        }
    }

    pub(super) fn who_hp(&self, who: Who) -> (i32, i32) {
        match who {
            Who::Player => (self.hp(), self.player_max_hp()),
            Who::Npc(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map_or((0, 0), |e| (e.hp, e.max_hp)),
        }
    }

    pub(super) fn who_conditions(&self, who: Who) -> &[crate::srd::ActiveCondition] {
        match who {
            Who::Player => &self.world.hero.effects,
            Who::Npc(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map_or(&[], |e| &e.effects),
        }
    }

    pub(super) fn who_conditions_mut(&mut self, who: Who) -> Option<&mut Vec<crate::srd::ActiveCondition>> {
        match who {
            Who::Player => Some(&mut self.world.hero.effects),
            Who::Npc(uid) => self.loaded.entities.iter_mut().find(|e| e.uid == uid).map(|e| &mut e.effects),
        }
    }

    /// A character's stat block, or one made from its old real-time values (AC 10 + defense,
    /// HP); a block without attacks gets one with its weapon or its damage.
    pub(super) fn who_block(&self, who: Who) -> Option<crate::srd::StatBlock> {
        // The hero has none, but in a beast's shape (Wild Shape, Polymorph).
        if who == Who::Player {
            return self.hero_form_block();
        }
        // A party member in its Wild Shape: the beast's block (0.44); with a class: its class's block.
        if let Some(b) = self.member_form_block(who) {
            return Some(b);
        }
        if let Who::Npc(uid) = who {
            if let Some(b) = self.member_block(uid) {
                return Some(b);
            }
        }
        let i = self.who_index(who)?;
        let e = &self.loaded.entities[i];
        // (A combatant without a stat block fights as the SRD's commoner: the project check says so.)
        let mut block = self.stat_block(e).cloned().unwrap_or_else(crate::srd::commoner);
        if block.attacks.is_empty() {
            // Without attacks of its own: the weapon in its hand, else an unarmed strike.
            let w = e.weapon.clone().unwrap_or_else(crate::defs::Weapon::unarmed);
            let ranged = w.ranged.as_ref().map(|r| (r.range.round() as u32 * 5, if r.long_range > 0.0 { r.long_range } else { r.range * 2.0 }.round() as u32 * 5));
            // The attack bonus and damage a stat block of its strength would have: proficiency + STR or DEX.
            let ability = if ranged.is_some() || (w.has(crate::defs::WeaponProperty::Finesse) && block.abilities.modifier(crate::srd::Ability::Dex) > block.abilities.modifier(crate::srd::Ability::Str)) { crate::srd::Ability::Dex } else { crate::srd::Ability::Str };
            let m = block.abilities.modifier(ability);
            let bonus = crate::srd::abilities::proficiency_bonus(block.proficiency_level()) + m;
            block.attacks.push(crate::srd::StatAttack {
                name: String::new(),
                bonus,
                dice: if m == 0 { w.damage_dice() } else { format!("{}{m:+}", w.damage_dice()) },
                damage_type: w.damage_type,
                reach_ft: if ranged.is_some() { 0 } else { w.reach_tiles().max(1) as u32 * 5 },
                range_ft: ranged.map_or(0, |r| r.0),
                long_ft: ranged.map_or(0, |r| r.1),
                anim: w.hit_anim.clone(),
                ..Default::default()
            });
        }
        if block.speed_ft == 0 {
            block.speed_ft = 30;
        }
        Some(block)
    }

    /// Armor class: the hero's, a stat block's.
    pub(super) fn who_ac(&self, who: Who) -> i32 {
        match who {
            // (The hero's counts the spells' buffs already.)
            Who::Player => self.armor_class(),
            // (Spells: Shield of Faith, Mage Armor, Haste.)
            _ => self.buff_ac(who, self.who_block(who).map_or(10, |b| b.ac)),
        }
    }

    /// Speed in feet, after conditions (0 when it can't move).
    pub(super) fn who_speed(&self, who: Who) -> u32 {
        let base = match who {
            // (The class: Fast Movement, Unarmored Movement without armor and shield.)
            Who::Player => self.hero_speed_ft(),
            // (Fliers fly at their best speed, over water, pits and low obstacles; a party member's own load: over its
            // capacity 5 ft, over twice it none, as the hero's.)
            _ => self.who_load(who).speed(self.who_block(who).map_or(30, |b| b.speed_ft.max(b.speeds.fly))),
        };
        let r = conditions::rules(self.who_conditions(who));
        // Dragging a grappled creature: half speed, unless it is two sizes smaller or more.
        let dragging = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling).is_some_and(|g| rules::dragging_halves(self.who_size(who), self.who_size(g)));
        let drag = if dragging { 0.5 } else { 1.0 };
        // (Exhaustion: 5 ft less a level, SRD 5.2.1; a Slow mastery's 10 ft; then crawling or a drag
        // halves what is left.)
        (self.buff_speed(who, base).saturating_sub(r.speed_less_ft + self.mastery_slow_ft(who)) as f32 * r.speed * drag).round() as u32
    }

    fn who_dex(&self, who: Who) -> i32 {
        match who {
            Who::Player => self.world.abilities.modifier(Ability::Dex),
            _ => self.who_block(who).map_or(0, |b| b.abilities.modifier(Ability::Dex)),
        }
    }

    /// What an initiative roll adds: the Dexterity modifier, a stat block's Initiative entry (SRD 5.2.1) for others.
    pub(in crate::runtime) fn who_initiative(&self, who: Who) -> i32 {
        match who {
            Who::Player => self.who_dex(who),
            _ => self.who_block(who).map_or(0, |b| b.initiative_bonus()),
        }
    }

    /// The fighters' tiles (the living ones), but `except`.
    pub(super) fn fighter_tiles(&self, except: Who) -> Vec<(Who, Side, TilePos)> {
        let Some(c) = &self.fight else { return Vec::new() };
        // (Every tile of a big creature's space.)
        c.order.iter().filter(|f| f.who != except && !f.out).flat_map(|f| self.who_space(f.who).into_iter().map(move |t| (f.who, f.side, t))).collect()
    }

    // --------------------------------------------------------------------- start and end

    /// Starts a fight: everyone hostile to the party within reach of it, the party and its allies.
    /// `surprise`: the hero struck first, so enemies that hadn't noticed them lose round 1.
    /// `aware`: only enemies that know of the party take part (those that notice it, and with
    /// `surprise` those the hero sees); the others join later when they notice it. Without it
    /// (*Start fight*) every hostile character near joins.
    pub(super) fn start_combat(&mut self, surprise: bool, aware: bool) -> bool {
        if self.fight.is_some() {
            return self.join_fight(aware);
        }
        if !self.combat_on() || self.game_over.is_some() || self.on_title() {
            return false;
        }
        // (In the air over a gap: it starts once the hero has landed.)
        if self.hero_jumping() {
            return false;
        }
        let ts = self.ts();
        // (Near the hero, or near a member walked alone (`walking.rs`): the fight starts where it is.)
        let (here, walker) = (self.player().pos, self.walked_body().pos);
        let near = |p: Vec2| p.distance(here) <= JOIN_TILES * ts || p.distance(walker) <= JOIN_TILES * ts;
        let mut order: Vec<Fighter> = Vec::new();
        let fighter = new_fighter;
        order.push(fighter(Who::Player, Side::Party, false));
        let mut enemies = Vec::new();
        let mut unnoticed = Vec::new();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            // (Every party member on the map joins, however far: they tell each other as a free action, 0.44;
            // summoned creatures only near.)
            let member = e.companion.is_some() && e.summon.is_none();
            if !e.active || e.kind != EntityKind::Character || e.max_hp <= 0 || e.hp <= 0 || !(member || near(e.body.pos)) {
                continue;
            }
            if e.companion.is_some() {
                let ai = e.companion.as_ref().is_some_and(|l| l.ai);
                order.push(fighter(Who::Npc(e.uid), Side::Party, ai));
            } else if e.hostile {
                if aware && !self.takes_part(i, surprise) {
                    continue;
                }
                // (Noticed across a chasm it can't cross and with nothing to shoot: no fight.)
                if aware && !surprise && !self.can_get_at_party(Who::Npc(e.uid)) {
                    continue;
                }
                // (The hero started it: who hadn't noticed them yet.)
                if surprise && !self.aware_of_party(i) {
                    unnoticed.push(e.uid);
                }
                // (Who is surprised is decided once the fight is set up: Stealth rolls.)
                order.push(fighter(Who::Npc(e.uid), Side::Enemy, true));
                enemies.push(e.faction);
            }
        }
        if enemies.is_empty() {
            return false;
        }
        // Characters of factions hostile to the enemies fight beside the party (the guards).
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if !e.active || e.kind != EntityKind::Character || e.max_hp <= 0 || e.hp <= 0 || e.hostile || e.companion.is_some() || !near(e.body.pos) {
                continue;
            }
            if e.faction.is_some() && enemies.iter().any(|f| self.factions.hostile(e.faction, *f)) {
                order.push(fighter(Who::Npc(e.uid), Side::Party, true));
            }
        }
        // (Initiative is rolled once surprise is known: `roll_initiative`.)
        self.onto_grid(&mut order);
        let c = self.fresh_combat(order, unnoticed);
        self.fight = Some(Box::new(c));
        if crate::perf::on() {
            self.perf.borrow_mut().round_began = crate::perf::since_start_ms();
        }
        self.ui.toast(crate::lang::tr_ui("Fight!").into_owned());
        // Surprise (the SRD's): the hero's side struck first while sneaking, or monsters
        // started it out of the hero's sight.
        self.roll_surprise(surprise, aware && !surprise);
        self.roll_initiative();
        self.fire(crate::events::GameEvent::CombatStart, super::Source::Map);
        // (And the fighters' own triggers: a boss's words when its fight starts.)
        let uids: Vec<u32> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter_map(|f| if let Who::Npc(u) = f.who { Some(u) } else { None }).collect());
        for uid in uids {
            self.fire(crate::events::GameEvent::CombatStart, super::Source::Entity(uid));
        }
        self.begin_turn();
        true
    }

    /// The fighters' Dexterity and keys, and everyone onto the grid (tile centres; the hero never on a pit's or a
    /// ledge's tile).
    fn onto_grid(&mut self, order: &mut [Fighter]) {
        let ts = self.ts();
        for f in order.iter_mut() {
            f.dex = self.who_dex(f.who);
            f.key = self.who_key(f.who);
        }
        self.player_mut().move_target = None;
        self.player_mut().moving = false;
        // (What was clicked before the fight is forgotten: a talk or a walk pending would be carried out after it.)
        self.order = None;
        // (Never on a pit's or a ledge's tile: walkers can't leave one in a fight. At the bottom of a
        // chasm: on its tile there.)
        let at_bottom = self.in_chasm(Who::Player);
        let p = feet_spot(if at_bottom { feet_tile(self.player().pos, ts) } else { self.open_tile_near(feet_tile(self.player().pos, ts)) }, ts);
        self.player_mut().pos = p;
        for f in order.iter() {
            if let Some(i) = self.who_index(f.who) {
                // (A big creature: its feet at the bottom middle of its square.)
                let n = rules::space_tiles(self.who_block(f.who).map_or(crate::srd::Size::Medium, |b| b.size));
                let feet = feet_tile(self.loaded.entities[i].body.pos, ts);
                // (Its feet over a chasm's tile while it stands at the rim: onto the ground beside it.)
                let feet = if self.chasm_at(feet).is_some() && !self.in_chasm(f.who) && !self.who_flies(f.who) { self.open_tile_near(feet) } else { feet };
                let pos = if n > 1 { self.space_feet(rules::space_anchor(feet, n), n) } else { feet_spot(feet, ts) };
                let e = &mut self.loaded.entities[i];
                e.body.move_target = None;
                e.body.moving = false;
                e.body.pos = pos;
                self.occupy(i);
            }
        }
    }

    /// A fight of `order` at its first round (`unnoticed`: the foes that hadn't noticed the party when the hero struck).
    fn fresh_combat(&mut self, mut order: Vec<Fighter>, unnoticed: Vec<u32>) -> Combat {
        // (Autoplay `turn ai player on`: the AI plays the hero's turns too, a test word for measuring fights.)
        for f in order.iter_mut().filter(|f| f.who == Who::Player) {
            f.ai = self.hero_ai;
        }
        let cursor = feet_tile(self.player().pos, self.ts());
        // (The pointer where it rests now: the cursor follows it only once it moves, from the hero's
        // first turn on as at every later one.)
        Combat { round: 1, begun: false, order, current: 0, turn: Turn::default(), helped: Vec::new(), cursor, aim: Aim::Move, walking: Vec::new(), ai_t: 0.4, log: Vec::new(), fast: self.fight_fast, over: false, shove_push: false, selected: 0, then_attack: None, then_pick_up: None, reach: Default::default(), menu: None, attack_mode: None, reach_key: None, mouse_last: super::input::mouse_pos(), once: Vec::new(), scroll: None, item_cast: None, pending_blow: None, pending_react: None, smite_decided: None, smite_spells: Vec::new(), knocking: false, shot: Vec::new(), ai_wrestled: Vec::new(), opening: self.opening.take(), unnoticed, mastery: Default::default(), stopped: None, long_cast: None }
    }

    /// Someone of the party drops to 0 HP outside a fight (a trap, a fall, a poison or a contagion, a script's damage):
    /// SRD 5.2.1's *Dropping to 0 Hit Points* holds there as in a fight. The party's turns begin without foes (the hero
    /// and the companions near, the one who fell last): who is down rolls a death saving throw at the start of each of
    /// its turns, a moment apart, into the fight's log and the roll log, and the others may help (first aid, a healing
    /// spell or potion; a script's `heal`). The turns end when nobody is dying any more: up again, stable (coming to
    /// after 1d4 hours, as after a fight), or dead (the hero: game over). Foes that notice the party meanwhile join, and
    /// it is a fight.
    pub(in crate::runtime) fn falls_outside_fight(&mut self, who: Who) {
        let fresh = self.fight.is_none();
        if fresh {
            let ts = self.ts();
            let here = self.player().pos;
            let mut order: Vec<Fighter> = Vec::new();
            if who != Who::Player {
                order.push(new_fighter(Who::Player, Side::Party, false));
            }
            for e in &self.loaded.entities {
                // (Every party member, however far, 0.44; a summoned creature only near.)
                let near = (e.companion.is_some() && e.summon.is_none()) || e.body.pos.distance(here) <= JOIN_TILES * ts;
                if e.active && e.kind == EntityKind::Character && e.hp > 0 && near && Who::Npc(e.uid) != who {
                    if let Some(l) = &e.companion {
                        order.push(new_fighter(Who::Npc(e.uid), Side::Party, l.ai));
                    }
                }
            }
            order.push(new_fighter(who, Side::Party, false));
            self.onto_grid(&mut order);
            let c = self.fresh_combat(order, Vec::new());
            self.fight = Some(Box::new(c));
            self.ui.toast(format!("{} {}", self.who_name(who), crate::lang::tr_ui("falls unconscious")));
        }
        self.falls(who);
        if fresh && self.fight.is_some() {
            self.begin_turn();
        }
    }

    /// Whether the fight going on is the party's turns without foes ([`Game::falls_outside_fight`]).
    pub(super) fn no_foes(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| c.order.iter().all(|f| f.side == Side::Party))
    }

    /// Everyone's initiative (SRD 5.2.1, *Initiative*: a Dexterity check, a stat block's own Initiative modifier, the higher
    /// DEX first on a tie): disadvantage
    /// for the surprised and the incapacitated, advantage for the invisible, the hidden and Feral Instinct (both
    /// cancel out); exhaustion takes 2 a level off. The order sorted, the fight log's "Initiative:" lines.
    fn roll_initiative(&mut self) {
        let Some(c) = &self.fight else { return };
        // (Weapon of Warning: its bearer and the allies near it, `FeatureEffect::Warning`.)
        let warners: Vec<(Who, Side, i32)> = c
            .order
            .iter()
            .filter_map(|f| self.who_traits(f.who).and_then(|t| t.riders.iter().find_map(|e| if let crate::classes::FeatureEffect::Warning { feet } = e { Some((f.who, f.side, (*feet / 5) as i32)) } else { None })))
            .collect();
        let warned: Vec<Who> = c.order.iter().filter(|f| warners.iter().any(|(w, s, n)| *s == f.side && self.who_dist(*w, f.who) <= *n)).map(|f| f.who).collect();
        let rolls: Vec<(Who, i32, i32)> = c
            .order
            .iter()
            .map(|f| {
                let list = self.who_conditions(f.who);
                let r = conditions::rules(list);
                let adv = self.who_traits(f.who).is_some_and(|t| t.initiative_advantage) || r.invisible || f.hidden || warned.contains(&f.who);
                let dis = f.surprised || !r.can_act;
                let mode = match (adv, dis) {
                    (true, false) => crate::srd::Mode::Advantage,
                    (false, true) => crate::srd::Mode::Disadvantage,
                    _ => crate::srd::Mode::Normal,
                };
                // (Alert: the proficiency bonus on initiative.)
                let prof = if self.who_traits(f.who).is_some_and(|t| t.initiative_prof) { self.who_prof(f.who) } else { 0 };
                (f.who, initiative_roll(initiative_dice(mode), mode, self.who_initiative(f.who) + prof, r.d20_penalty), prof)
            })
            .collect();
        let mut alert: Vec<String> = rolls.iter().filter(|r| r.2 > 0).map(|(w, _, p)| format!("{}: {} +{p}", self.who_name(*w), crate::lang::tr_ui("Initiative proficiency"))).collect();
        if !warned.is_empty() {
            let names: Vec<String> = warned.iter().map(|w| self.who_name(*w)).collect();
            alert.push(format!("{}: {}", crate::lang::tr_ui("Warned, advantage on Initiative"), names.join(", ")));
        }
        let rolls: Vec<(Who, i32)> = rolls.into_iter().map(|(w, i, _)| (w, i)).collect();
        let Some(c) = &mut self.fight else { return };
        for (who, init) in rolls {
            if let Some(f) = c.fighter_mut(who) {
                f.init = init;
            }
        }
        c.order.sort_by(|a, b| b.init.cmp(&a.init).then(b.dex.cmp(&a.dex)));
        c.current = 0;
        let first: Vec<(Who, i32, bool)> = c.order.iter().map(|f| (f.who, f.init, f.surprised)).collect();
        let names: Vec<String> = first.iter().map(|(w, init, s)| format!("{}{} {init}", self.who_name(*w), if *s { " ~" } else { "" })).collect();
        if let Some(c) = &mut self.fight {
            c.log(crate::lang::tr_ui("Fight! Initiative:").into_owned());
            c.log(names.join(", "));
            for l in alert {
                c.log(l);
            }
        }
    }

    /// Hostile characters near the player that aren't fighting yet join the fight going on (they
    /// came running, noticed it late): their initiative puts them at the end of the round.
    fn join_fight(&mut self, aware: bool) -> bool {
        let ts = self.ts();
        let here = self.player().pos;
        let new: Vec<usize> = (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && e.kind == EntityKind::Character && e.hostile && e.companion.is_none() && e.max_hp > 0 && e.hp > 0 && e.body.pos.distance(here) <= JOIN_TILES * ts && !self.fighting(e.uid) && (!aware || self.takes_part(i, false))
            })
            .collect();
        if new.is_empty() {
            return false;
        }
        for i in new {
            let uid = self.loaded.entities[i].uid;
            let who = Who::Npc(uid);
            let dex = self.who_dex(who);
            let r = conditions::rules(self.who_conditions(who));
            let mode = match (r.invisible, !r.can_act) {
                (true, false) => crate::srd::Mode::Advantage,
                (false, true) => crate::srd::Mode::Disadvantage,
                _ => crate::srd::Mode::Normal,
            };
            let init = initiative_roll(initiative_dice(mode), mode, self.who_initiative(who), r.d20_penalty);
            let key = self.who_key(who);
            let name = self.who_name(who);
            let e = &mut self.loaded.entities[i];
            e.body.move_target = None;
            e.body.moving = false;
            e.body.pos = feet_spot(feet_tile(e.body.pos, ts), ts);
            self.occupy(i);
            let f = Fighter { key, init, dex, ..new_fighter(who, Side::Enemy, true) };
            if let Some(c) = &mut self.fight {
                c.order.push(f);
                c.log(format!("{name} {} ({init})", crate::lang::tr_ui("joins the fight")));
            }
            self.fire(crate::events::GameEvent::CombatStart, super::Source::Entity(uid));
        }
        true
    }

    /// Whether hostile character `i` takes part in a fight starting now: it knows of the party,
    /// or (`hero_struck`) the hero, striking first, sees it.
    fn takes_part(&self, i: usize, hero_struck: bool) -> bool {
        if self.aware_of_party(i) {
            return true;
        }
        let e = &self.loaded.entities[i];
        let eye = self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0);
        hero_struck && e.body.pos.distance(self.player().pos) <= super::combat::ATTACK_SIGHT * self.ts() && self.line_clear(eye, e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0))
    }

    /// Strength score of a fighter: the hero's (or its beast shape's), a stat block's.
    pub(super) fn who_strength(&self, who: Who) -> i32 {
        match (who, self.who_block(who)) {
            (Who::Player, None) => self.world.abilities.score(crate::srd::Ability::Str),
            (_, Some(b)) => b.abilities.score(crate::srd::Ability::Str),
            _ => 10,
        }
    }

    /// How many times farther a fighter jumps (the *Jump* spell: three).
    pub(super) fn who_jump_times(&self, who: Who) -> f32 {
        conditions::buffs(self.who_conditions(who)).find_map(|b| if let conditions::Buff::Jump { times } = b { Some(*times) } else { None }).unwrap_or(1.0).max(1.0)
    }

    /// Whether `who` can get at the party from where it stands: it flies, has an attack or an
    /// action with a range, or can walk to a party member (a chasm it can't cross: no).
    pub(super) fn can_get_at_party(&self, who: Who) -> bool {
        if self.who_flies(who) {
            return true;
        }
        if self.who_block(who).is_some_and(|b| b.attacks.iter().any(|a| a.range_ft > 0) || b.actions.iter().any(|a| a.range_ft > 0)) {
            return true;
        }
        let mut party = vec![self.who_tile(Who::Player)];
        party.extend(self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some() && e.hp > 0).map(|e| self.tile_of(e.body.pos)));
        let field = self.walk_distances(&party, REACH_STEPS, false);
        self.who_space(who).iter().any(|t| field.contains_key(t)) || self.who_space(who).iter().any(|t| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| field.contains_key(&(t.0 + d.0, t.1 + d.1))))
    }

    /// The nearest tile to `t` a walker can stand on in a fight (not a wall, not a pit or a
    /// ledge's edge): `t` itself when it is one.
    pub(super) fn open_tile_near(&self, t: TilePos) -> TilePos {
        let ok = |p: TilePos| !self.terrain_closed(p);
        if ok(t) {
            return t;
        }
        for r in 1..=4i32 {
            let ring = (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) == r);
            if let Some(p) = ring.map(|(dx, dy)| (t.0 + dx, t.1 + dy)).filter(|p| ok(*p)).min_by_key(|p| (p.0 - t.0).pow(2) + (p.1 - t.1).pow(2)) {
                return p;
            }
        }
        t
    }

    /// At a new round: the party got away (every foe at least [`FLED_TILES`] away from all of
    /// it) or none of the foes can get at it any more (across a chasm, nothing to shoot). The
    /// reason to log, None = the fight goes on.
    fn got_away(&self) -> Option<&'static str> {
        let c = self.fight.as_ref()?;
        let foes: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy && !f.out && !f.down).map(|f| f.who).collect();
        let party: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Party && !f.out && !f.down).map(|f| f.who).collect();
        if foes.is_empty() || party.is_empty() {
            return None;
        }
        let far = foes.iter().all(|f| party.iter().all(|p| self.who_dist(*f, *p) >= FLED_TILES as i32));
        if far {
            return Some("You got away.");
        }
        if foes.iter().all(|f| !self.can_get_at_party(*f)) {
            return Some("Your foes can't reach you.");
        }
        None
    }

    /// The project has combat (the player character has HP).
    pub(super) fn combat_on(&self) -> bool {
        self.fight.is_some() || self.combat_enabled()
    }

    fn combat_enabled(&self) -> bool {
        self.player_max_hp() > 0
    }

    /// Ends the fight: party members still down get up on 1 HP, exploration resumes.
    pub(super) fn end_combat(&mut self) {
        // The survivors take back what they threw (the hero's lies there).
        self.return_thrown();
        let Some(c) = self.wind_down() else { return };
        // Fliers hovering over water, a pit or a low obstacle land on walkable ground (they walk
        // outside fights).
        for f in c.order.iter().filter(|f| !f.out) {
            let Some(i) = self.who_index(f.who) else { continue };
            if self.who_flies(f.who) && self.terrain_closed(self.who_tile(f.who)) {
                let (body, pos) = (self.loaded.entities[i].body.clone(), self.loaded.entities[i].body.pos);
                self.loaded.entities[i].body.pos = self.free_spot(&body, pos, super::Mover::Npc(self.loaded.entities[i].uid));
                self.occupy(i);
            }
        }
        // Half the ammunition shot is found again (the SRD: a minute's search after the fight).
        for (item, n) in &c.shot {
            let back = crate::srd::combat::recovered_ammo(*n);
            if back > 0 {
                self.world.give_item(item, back);
                let name = self.project.db.item(item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
                self.ui.toast(crate::lang::tr_ui("Recovered {} {}").replacen("{}", &back.to_string(), 1).replacen("{}", &name, 1));
            }
        }
        // (The party's turns without foes were no fight: no *Combat end*.)
        if c.order.iter().any(|f| f.side == Side::Enemy) {
            self.fire(crate::events::GameEvent::CombatEnd, super::Source::Map);
            for f in c.order.iter().filter(|f| !f.out) {
                if let Who::Npc(uid) = f.who {
                    self.fire(crate::events::GameEvent::CombatEnd, super::Source::Entity(uid));
                }
            }
        }
        self.autosave_pending = true;
    }

    /// Takes the fight away and undoes what it leaves on the fighters (also when the map is left
    /// during one): rages end (a frenzy's exhaustion), party members still down get up on 1 HP,
    /// and everyone stands up and is let go: prone, a grapple and a net's hold end only on the
    /// fighters' turns, and there are no more turns. The fight, for what else its end does.
    pub(super) fn wind_down(&mut self) -> Option<Box<Combat>> {
        let whos: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| !f.out).map(|f| f.who).collect());
        for w in whos {
            self.end_rage(w);
        }
        let c = self.fight.take()?;
        // The round the fight ended in counts whole on the clock (one begun and not over).
        if c.begun {
            self.round_passed();
        }
        // (SRD 5.2.1, *Stabilizing*: a stable creature regains 1 HP after 1d4 hours. Party members still down when the
        // fight ends lie stable: the hero comes to after its hours, which pass; a companion gets up after its own.)
        let down: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Party && f.down && !f.out).map(|f| f.who).collect();
        for who in down {
            let hours = crate::srd::dice::die(4);
            match (who, self.who_index(who)) {
                (Who::Npc(_), Some(i)) if self.loaded.entities[i].companion.is_some() => self.companion_stable(i, hours as f64),
                _ => {
                    if who == Who::Player {
                        self.advance_time(hours as f32);
                        let said = if hours == 1 { crate::lang::tr_ui("You come to after an hour.").into_owned() } else { crate::lang::tr_ui("You come to after {} hours.").replacen("{}", &hours.to_string(), 1) };
                        self.ui.toast(said);
                    }
                    self.revive(who, 1);
                }
            }
        }
        // (What holds until someone's next turn, Shield's armour, has no turn left to end on; a spell still concentrated on
        // keeps its time.)
        let held: Vec<String> = self.concentrating().into_iter().filter_map(|w| self.concentration_of(w)).collect();
        for f in &c.order {
            if let Some(list) = self.who_conditions_mut(f.who) {
                list.retain(|a| a.remaining.is_none_or(|t| t > conditions::ROUND) || held.contains(&a.source));
            }
            // (A knocked-out foe stays unconscious where it lies.)
            if self.who_index(f.who).is_some_and(|i| self.loaded.entities[i].knocked_out) {
                continue;
            }
            if let Some(list) = self.who_conditions_mut(f.who) {
                conditions::remove(list, Condition::Unconscious);
                conditions::remove(list, Condition::Prone);
                // (A spell's restraint, a web, keeps its own time.)
                list.retain(|a| !(a.condition == Some(Condition::Grappled) || (a.condition == Some(Condition::Restrained) && a.remaining.is_none() && a.source.is_empty())));
            }
        }
        Some(c)
    }

    /// Fighters of the enemy side that are no longer hostile to the player (*Set faction* after
    /// "Spare him", a script) or are gone (defeated by *Defeat all enemies* / `defeat_enemies()`, an
    /// event, removed) leave the fight; the fight ends when no enemy is left.
    pub(in crate::runtime) fn drop_peaceful(&mut self) {
        let Some(c) = &self.fight else { return };
        // (Gone: defeated outside the fight's rules, by `defeat_enemies` or an event, or removed.)
        let gone = |g: &Self, who: Who| g.who_index(who).is_none_or(|i| !g.loaded.entities[i].active);
        let left: Vec<(Who, bool)> = c
            .order
            .iter()
            .filter(|f| f.side == Side::Enemy && !f.out)
            .filter_map(|f| {
                if gone(self, f.who) {
                    Some((f.who, true))
                } else {
                    self.who_index(f.who).filter(|&i| !self.loaded.entities[i].hostile).map(|_| (f.who, false))
                }
            })
            .collect();
        if left.is_empty() {
            return;
        }
        let current = c.current().who;
        for (who, dead) in &left {
            let name = self.who_name(*who);
            if let Some(c) = &mut self.fight {
                if let Some(f) = c.fighter_mut(*who) {
                    (f.out, f.down) = (true, false);
                }
                c.log(format!("{name} {}", crate::lang::tr_ui(if *dead { "dies" } else { "stops fighting" })));
            }
        }
        self.check_over();
        // (Its own turn: over.)
        if left.iter().any(|(w, _)| *w == current) && self.fight.as_ref().is_some_and(|c| !c.over) {
            self.next_turn();
        }
    }

    /// Whether the fight is decided: no enemy can fight on, or the whole party is down.
    pub(in crate::runtime) fn check_over(&mut self) {
        let Some(c) = &self.fight else { return };
        // (The party's turns without foes: over once nobody of it is dying any more.)
        if c.order.iter().all(|f| f.side == Side::Party) {
            let dying = c.order.iter().any(|f| !f.out && f.down && !f.saves.stable);
            if !dying {
                if let Some(c) = &mut self.fight {
                    c.over = true;
                }
            }
            return;
        }
        // (A troll at 0 hit points that will regenerate is still in the fight.)
        let enemies = c.order.iter().any(|f| f.side == Side::Enemy && !f.out && (!f.down || self.regenerating_down(f.who)));
        // (The party lost when nobody stands and those down are stable: their death saves are over.)
        let party = c.order.iter().any(|f| f.side == Side::Party && !f.out && (!f.down || !f.saves.stable));
        if !party {
            if let Some(c) = &mut self.fight {
                c.over = true;
            }
            self.fight = None;
            self.world.player_hp = Some(0);
            self.player_defeated();
            return;
        }
        if !enemies {
            // (One whose regeneration fire stopped dies where it lies.)
            let stopped: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy && !f.out && f.down && f.mon.regen_down).map(|f| f.who).collect();
            for w in stopped {
                self.dies(w);
            }
            if let Some(c) = &mut self.fight {
                c.over = true;
            }
        }
    }

    // ------------------------------------------------------------------------------ turns

    /// The current fighter's turn starts: its economy, conditions per round, death saves.
    fn begin_turn(&mut self) {
        let Some(c) = &mut self.fight else { return };
        c.begun = true;
        let f = c.current().clone();
        c.turn = Turn { attacks_left: 1, ..Default::default() };
        c.aim = Aim::Move;
        (c.menu, c.attack_mode) = (None, None);
        c.helped.retain(|w| *w != f.who);
        let mut held = None;
        if let Some(me) = c.fighter_mut(f.who) {
            me.dodging = false;
            me.reacted = false;
            me.readied = false;
            held = me.readied_spell.take();
        }
        // A readied spell that didn't go off is lost (with its slot), and its concentration.
        if let Some((id, _)) = held {
            if self.concentration_of(f.who).as_deref() == Some(&format!("ready:{id}")) {
                self.end_concentration(f.who);
            }
        }
        if f.out {
            self.next_turn();
            return;
        }
        // (The Sap and Slow it gave lapse.)
        self.mastery_turn_start(f.who);
        self.class_turn_start(f.who);
        // (A monster's recharge, legendary points, regeneration.)
        self.monster_turn_start(f.who);
        // (Concentration's time: a round of the caster's.)
        if let Some((_, t)) = self.concentration_mut(f.who) {
            *t -= conditions::ROUND;
            if *t <= 0.0 {
                self.end_concentration(f.who);
            }
        }
        // (A shape's and a summon's time: a round of theirs; the lasting areas: the caster's round,
        // and those it starts in act on it.)
        self.tick_shapes(conditions::ROUND, Some(f.who));
        self.areas_new_turn(f.who);
        self.tick_areas(conditions::ROUND, Some(f.who));
        // (Tsunami: the caster's moving walls go on.)
        self.areas_move(f.who);
        self.areas_turn(f.who);
        // (SRD 5.2.1: the surprised lose no turn: surprise was their initiative's disadvantage.)
        // Conditions run a round: damage and healing per round fall now.
        let ticks = self.who_conditions_mut(f.who).map(|l| conditions::tick(l, conditions::ROUND)).unwrap_or_default();
        if f.who == Who::Player {
            self.tick_coating(conditions::ROUND);
        } else {
            self.tick_member_coating(f.who, conditions::ROUND);
        }
        for (amount, t) in ticks {
            match t {
                Some(t) => self.combat_damage(f.who, amount, Some(t), false, None),
                None => self.combat_heal(f.who, amount),
            }
        }
        // (Searing Smite: its burning, then the save that ends it.)
        if self.fight.as_ref().and_then(|c| c.fighter(f.who)).is_some_and(|x| !x.out && !x.down) {
            self.repeat_starts(f.who);
        }
        // (Lava at the bottom of a chasm: its fire, `chasms.rs`.)
        if self.fight.as_ref().and_then(|c| c.fighter(f.who)).is_some_and(|x| !x.out && !x.down) {
            self.chasm_turn_burns(f.who);
        }
        if self.fight.is_none() {
            return;
        }
        let Some(c) = &self.fight else { return };
        let me = c.fighter(f.who).cloned().unwrap_or(f);
        if me.out {
            self.next_turn();
            return;
        }
        if me.down {
            // (The party's turns without foes: the save a moment later, seen; `update_turns`.)
            if self.no_foes() {
                if let Some(c) = &mut self.fight {
                    c.turn.save_due = true;
                    c.ai_t = if c.fast { 0.0 } else { SAVE_PAUSE };
                }
                return;
            }
            self.death_save(me.who);
            self.next_turn();
            return;
        }
        // A grapple ends when the grappler isn't next to its target any more.
        let grappled = conditions::has(self.who_conditions(me.who), Condition::Grappled);
        if grappled {
            let held = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|g| g.grappling == Some(me.who) && !g.out && !g.down && conditions::can_act(self.who_conditions(g.who)) && self.who_dist(g.who, me.who) <= 1));
            if !held {
                if let Some(l) = self.who_conditions_mut(me.who) {
                    conditions::remove(l, Condition::Grappled);
                }
            }
        }
        // (A hider whose Stealth total its passive Perception reaches is found: SRD 5.2.1, *Hide*.)
        self.find_hidden_passively(me.who);
        let speed = self.who_speed(me.who);
        // (Extra Attack: the hero's class; Multiattack, a party member's Extra Attack: the block.)
        let multi = self.multiattack_of(me.who);
        let act = conditions::can_act(self.who_conditions(me.who));
        let Some(c) = self.fight.as_mut() else { return };
        c.turn.speed = speed;
        c.turn.attacks_left = multi;
        c.ai_t = if c.fast { 0.0 } else { 0.35 };
        if !act {
            let line = format!("{} {}", self.who_name(me.who), crate::lang::tr_ui("can't act"));
            self.fight_log(line);
            // (Incapacitated but able to move, a stunned one (SRD 5.2.1): a fighter the player plays may still walk;
            // no action, bonus action or reaction. The AI's stay where they are.)
            if speed > 0 && !me.ai {
                if let Some(c) = self.fight.as_mut() {
                    (c.turn.action, c.turn.bonus, c.turn.attacks_left) = (true, true, 0);
                    if let Some(f) = c.fighter_mut(me.who) {
                        f.reacted = true;
                    }
                }
                return;
            }
            self.next_turn();
            return;
        }
        // Standing up from prone costs half the speed: the standing one's (the speed above was a crawler's, halved).
        if conditions::has(self.who_conditions(me.who), Condition::Prone) {
            if let Some(l) = self.who_conditions_mut(me.who) {
                conditions::remove(l, Condition::Prone);
            }
            let speed = self.who_speed(me.who);
            let Some(c) = self.fight.as_mut() else { return };
            c.turn.speed = speed;
            c.turn.moved = speed / 2;
        }
        // (At the bottom of a chasm: the climb out, its movement; `chasms.rs`.)
        self.chasm_turn(me.who, me.ai);
        // (Compulsion, Irresistible Dance: its movement goes first, as the spell wants.)
        self.compelled_turn(me.who);
        let cursor = feet_tile(self.who_pos(me.who), self.ts());
        if let Some(c) = &mut self.fight {
            c.cursor = cursor;
        }
        // The first turn of the one who started the fight (the hero, a member who acts): its move, aimed at its target.
        if self.fight.as_ref().and_then(|c| c.opening.as_ref()).is_some_and(|o| o.2 == me.who) {
            if let Some((aim, target, _)) = self.fight.as_mut().and_then(|c| c.opening.take()) {
                let long = match &aim {
                    Aim::Cast(id, _) => self.project.db.spell(id).filter(|d| matches!(d.casting, crate::skills::SpellCast::Minutes(_))).map(|d| d.id.clone()),
                    _ => None,
                };
                if let Some(c) = &mut self.fight {
                    c.long_cast = long;
                }
                self.aim_opening(aim, target);
            }
        }
    }

    /// Aims the hero's opening move at its target (when it is still in the fight; else at the
    /// nearest foe, as choosing it from the action bar would).
    fn aim_opening(&mut self, aim: Aim, target: Option<u32>) {
        match &aim {
            Aim::Cast(id, slot) => self.aim_spell(id, *slot),
            _ => self.set_aim(aim.clone()),
        }
        let alive = target.map(Who::Npc).filter(|w| self.fight.as_ref().is_some_and(|c| c.fighter(*w).is_some_and(|f| !f.out && !f.down)));
        if let Some(w) = alive {
            let t = self.who_tile(w);
            if let Some(c) = &mut self.fight {
                c.cursor = t;
            }
        }
    }

    /// A round of the fight is over (or the fight ended in it): six seconds of the world's time
    /// pass. The clock goes on by them, and what hangs on it with it (the hour and the light,
    /// regrowing props, crops, hunger, diseases); the world outside the fight (characters not in
    /// it, timers) plays them out over the next moments (spawners count the clock, holding
    /// back who is due until the fight is over). Durations counted in rounds
    /// (conditions, spells) are counted by the turns themselves.
    pub(in crate::runtime) fn round_passed(&mut self) {
        let hours = self.round_clock.round_over(&mut self.world);
        self.world.play_clock += crate::srd::conditions::ROUND as f64;
        self.water_crops(hours);
    }

    /// Ends the current turn: the next one in initiative order (a new round after the last).
    pub(super) fn next_turn(&mut self) {
        if let Some(c) = &mut self.fight {
            c.long_cast = None;
        }
        // A finishing blow still waiting for Kill / Knock out lands as a kill.
        if self.fight.as_ref().is_some_and(|c| c.pending_blow.is_some()) {
            if let Some(c) = &mut self.fight {
                c.menu = None;
            }
            self.finish_blow(false);
        }
        // The turn is over: the spells' saves it repeats (Hold Person), then a legendary monster
        // may take a legendary action.
        if let Some(ended) = self.fight.as_ref().filter(|c| !c.over).map(|c| c.current()).filter(|f| !f.out && !f.down).map(|f| f.who) {
            self.repeat_saves(ended);
        }
        if let Some(ended) = self.fight.as_ref().filter(|c| !c.over).map(|c| c.current().who) {
            self.legendary_step(ended);
            // (A Vex it gave lapses at the end of its next turn.)
            self.mastery_turn_end(ended);
        }
        self.check_over();
        let Some(c) = &mut self.fight else { return };
        if c.over {
            self.end_combat();
            return;
        }
        c.walking.clear();
        // (Time Stop: the caster's next turn in a row, while it has some left and stands.)
        if let Some((who, n)) = c.stopped {
            let here = c.current();
            let again = here.who == who && n > 0 && !here.out && !here.down;
            c.stopped = again.then_some((who, n.saturating_sub(1)));
            if again {
                let name = self.who_name(who);
                self.fight_log(format!("{name}: {} ({})", crate::lang::tr_ui("another turn, time stopped"), n - 1));
                self.begin_turn();
                return;
            }
        }
        let Some(c) = &mut self.fight else { return };
        c.current += 1;
        if c.current >= c.order.len() {
            c.current = 0;
            c.round += 1;
            c.begun = false;
            let (r, fighters) = (c.round, c.order.len());
            c.log(format!("{} {r}", crate::lang::tr_ui("Round")));
            self.perf_round(r - 1, fighters);
            // Six seconds of the world's time: the clock goes on (it stands still meanwhile).
            self.round_passed();
            // Hostile characters near that noticed the party since join now (those without a
            // real-time chase too: a deserter standing guard).
            self.join_fight(true);
            // The party got away, or its foes can't get at it: the fight is over.
            if let Some(why) = self.got_away() {
                // (On an encounter's battle map getting away is a flight: `roadside.rs`.)
                self.roadside.got_away = why == "You got away.";
                self.fight_log(crate::lang::tr_ui(why).into_owned());
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
                self.end_combat();
                return;
            }
        }
        self.begin_turn();
    }

    /// Whether the current turn is the player's to play (the hero, a party member; not while a death save is due).
    pub(in crate::runtime) fn players_turn(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| !c.current().ai && c.walking.is_empty() && !c.over && !c.turn.save_due)
    }

    /// The party member (not the hero) whose turn the player plays now, standing: its uid. The camera follows it, the
    /// fight is seen through its eyes and its own bag is used (0.44). None on the hero's turn and everyone else's.
    pub(in crate::runtime) fn played_member(&self) -> Option<u32> {
        let c = self.fight.as_ref().filter(|c| !c.over)?;
        let f = c.current();
        match f.who {
            Who::Npc(uid) if f.side == Side::Party && !f.ai && !f.out && !f.down => Some(uid),
            _ => None,
        }
    }

    /// Who acts in the turn the player plays: the party member whose turn it is, else the hero (outside fights too).
    pub(in crate::runtime) fn acting(&self) -> Who {
        self.played_member().map_or(Who::Player, Who::Npc)
    }

    /// Once a frame while fighting: walks on screen, the AI's turns, the player's input.
    pub(super) fn update_turns(&mut self, dt: f32, key_consumed: bool) {
        if self.fight.is_none() {
            return;
        }
        // A reaction asked: the fight waits for the hero's answer (its window takes the input).
        if self.fight.as_ref().is_some_and(|c| c.pending_react.is_some()) {
            if self.fight.as_ref().and_then(|c| c.menu.as_ref()).is_some_and(|m| m.kind == menu::MenuKind::Reaction) {
                if !key_consumed {
                    self.fight_menu_input();
                }
            } else {
                self.resume_reaction(reactions::ReactChoice::Pass);
            }
            return;
        }
        if self.update_walk(dt) {
            return;
        }
        // Foes that made peace (spared, a new faction, charmed out of it) or are gone (defeated by
        // a script or event, removed) leave the fight.
        self.drop_peaceful();
        // A click on a foe out of reach: the attack once the walk there is over.
        if let Some(t) = self.fight.as_mut().and_then(|c| c.then_attack.take()) {
            if let Err(why) = self.act_on(&Aim::Attack, t) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
        }
        // A right-click on items out of reach: picked up once next to them.
        if let Some(t) = self.fight.as_mut().and_then(|c| c.then_pick_up.take()) {
            let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return };
            let here = self.who_tile(me);
            if here.0.abs_diff(t.0) <= 1 && here.1.abs_diff(t.1) <= 1 {
                self.pick_up_at(me, t);
            }
        }
        // A figure falling in its `die` clip: the fight's end and the next AI move wait for it, at
        // most `bodies::FIGHT_WAIT` from its fall (not `turn fast`); the hero may go on.
        let wait = !self.fight.as_ref().is_some_and(|c| c.fast) && self.fight_wait() > 0.0;
        let over = self.fight.as_ref().is_some_and(|c| c.over);
        if over {
            if !wait {
                self.end_combat();
            }
            return;
        }
        // (A death save of the party's turns without foes, after its moment.)
        if self.fight.as_ref().is_some_and(|c| c.turn.save_due) {
            let Some(c) = self.fight.as_mut() else { return };
            c.ai_t -= dt;
            if c.ai_t > 0.0 {
                return;
            }
            c.turn.save_due = false;
            let who = c.current().who;
            // (Healed in the moment before: up again, no save.)
            if c.fighter(who).is_some_and(|f| f.down) {
                self.death_save(who);
            }
            if self.fight.as_ref().is_some_and(|c| !c.over) {
                self.next_turn();
            }
            return;
        }
        let ai = self.fight.as_ref().is_some_and(|c| c.current().ai);
        if ai {
            if wait {
                return;
            }
            let Some(c) = self.fight.as_mut() else { return };
            c.ai_t -= dt;
            if c.ai_t > 0.0 {
                return;
            }
            // (Its attack clip plays out before its next attack or step, in the same pause; not `turn fast`.)
            let (fast, me) = (c.fast, c.current().who);
            if !fast && self.strike_left(me) > 0.0 {
                return;
            }
            let Some(c) = self.fight.as_mut() else { return };
            c.ai_t = if c.fast { 0.0 } else { 0.3 };
            self.ai_step();
        } else if !key_consumed {
            self.turn_input();
        }
    }

    // ---------------------------------------------------------------------------- moving

    /// Tiles a creature may not enter: solid tiles, props, and the tiles of its foes (allies may
    /// be passed, not stopped on: `stop`).
    /// A tile no one walks onto, whoever stands where: off the map, blocked ground, a solid prop.
    /// Whether a creature can't step onto `t`: a walker [`Game::terrain_closed`], a flier only
    /// what stops shots too (walls, solid ground, props that aren't low).
    pub(super) fn closed_for(&self, t: TilePos, fly: bool) -> bool {
        if fly {
            // (A cage's bars hold fliers too: Forcecage.)
            self.blocks_shot(t.0, t.1) || self.cage_bars_at(t)
        } else {
            self.terrain_closed(t)
        }
    }

    /// Whether `who` flies (a fly speed in its stat block): it crosses water, pits and low
    /// obstacles in fights.
    pub(super) fn who_flies(&self, who: Who) -> bool {
        self.who_block(who).is_some_and(|b| b.speeds.fly > 0) || conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Fly { .. }))
    }

    pub(super) fn terrain_closed(&self, t: TilePos) -> bool {
        // (A thin wall's tile with a room across too: fights go tile by tile, without the edges route
        // planning cuts, `Occupancy::thin`.)
        !self.loaded.map.in_bounds(t.0, t.1) || self.tile_blocks_npc(t.0, t.1) || self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_PROP) || self.loaded.occupancy.thin(t.0, t.1)
    }

    /// Walking distances (steps) to `goals` over the terrain (creatures don't block), out to
    /// `limit` steps: the AI's way round trees and walls to a foe.
    pub(super) fn walk_distances(&self, goals: &[TilePos], limit: i32, fly: bool) -> std::collections::HashMap<TilePos, i32> {
        distance_field(goals, limit, |t| self.closed_for(t, fly))
    }

    /// Where a creature can walk this turn: tile -> (feet it costs, the tile before it); the
    /// allies' tiles it passes on the way are kept apart (`Reach::passed`).
    pub(super) fn reachable(&self, who: Who) -> Reach {
        let mut out = std::collections::HashMap::new();
        let Some(c) = &self.fight else { return Reach::default() };
        let Some(me) = c.fighter(who) else { return Reach::default() };
        let left = c.turn.speed.saturating_sub(c.turn.moved);
        let start = self.who_tile(who);
        // (At the bottom of a chasm: nowhere but out, by climbing: `chasms.rs`.)
        if self.in_chasm(who) {
            out.insert(start, (0, start));
            return Reach { tiles: out.into_iter().collect(), passed: Default::default() };
        }
        let n = self.space_n(who);
        let my_size = self.who_size(who);
        let fighters = self.fighter_tiles(who);
        let fly = self.who_flies(who);
        // Frightened: no step closer to the source of its fear while it sees it.
        let fear = self.fear_in_sight(who).map(|s| {
            let (at, sn) = (self.space_anchor(s), self.space_n(s));
            (at, sn, rules::space_dist(rules::space_anchor(start, n), n, at, sn))
        });
        // Who stands on a tile: an ally's space can be passed (as difficult terrain), a foe's only
        // when one of the two is two sizes larger or more; nobody ends on another's space.
        // (Halfling Nimbleness: through any larger creature's space.)
        let nimble = self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::Nimble));
        let passable = |w: Who, s: Side| s == me.side || (my_size as i32 - self.who_size(w) as i32).abs() >= 2 || (nimble && self.who_size(w) > my_size);
        // Long jumps over pits and ledges' edges (walkers of one tile): STR feet after a run-up
        // of 10 ft straight at the gap this turn, half from standing; each foot jumped costs one.
        // (A chasm too: jumped as a gap, never walked into.)
        let jumper = (!fly && n == 1).then(|| (self.who_strength(who), self.who_jump_times(who), c.turn.moved));
        let is_drop = |t: TilePos| self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_DROP) || self.chasm_at(t).is_some();
        let kept_in = self.area_keeps_out(start, who);
        out.insert(start, (0, start));
        let mut open = std::collections::BinaryHeap::new();
        open.push(std::cmp::Reverse((0u32, start)));
        while let Some(std::cmp::Reverse((cost, t))) = open.pop() {
            if out.get(&t).is_some_and(|(c, _)| *c < cost) {
                continue;
            }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let f = (t.0 + d.0, t.1 + d.1);
                let Some((space, squeezed)) = self.space_for(f, n, fly) else { continue };
                let mut through = false;
                if fighters.iter().any(|(w, s, p)| space.contains(p) && {
                    through = true;
                    !passable(*w, *s)
                }) {
                    continue;
                }
                if fear.is_some_and(|(at, sn, d0)| rules::space_dist(rules::space_anchor(f, n), n, at, sn) < d0) {
                    continue;
                }
                // (Antilife Shell: not into the area that keeps it out, unless it stood in it already.)
                if !kept_in && space.iter().any(|p| self.area_keeps_out(*p, who)) {
                    continue;
                }
                // A diagonal step, unless both corners are walls (no squeezing through).
                if n == 1 && d.0 != 0 && d.1 != 0 && !diagonal_ok(self.closed_for((t.0 + d.0, t.1), fly), self.closed_for((t.0, t.1 + d.1), fly)) {
                    continue;
                }
                // (Difficult ground under any of its tiles, an opening one size smaller, or another's
                // space: Difficult Terrain, double; SRD 5.2.1.)
                let rough = squeezed || through || space.iter().any(|p| self.difficult_at(*p) || self.area_difficult(*p, who));
                let nc = cost + rules::step_cost(rough);
                if nc > left {
                    continue;
                }
                if out.get(&f).is_none_or(|(c, _)| nc < *c) {
                    out.insert(f, (nc, t));
                    open.push(std::cmp::Reverse((nc, f)));
                }
            }
            let Some((strength, times, moved)) = jumper else { continue };
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let first = (t.0 + d.0, t.1 + d.1);
                if !is_drop(first) || (self.tile_solid(first.0, first.1) && self.chasm_at(first).is_none()) {
                    continue;
                }
                let (gap, land) = crate::runtime::movement::gap_along(first, d, 8, is_drop);
                if self.space_for(land, 1, false).is_none() || fighters.iter().any(|(_, _, p)| *p == land) {
                    continue;
                }
                // The run-up: the two tiles before the gap can be walked straight at it for the
                // same cost (this turn's moves before the path count too).
                let back = |k: i32| (t.0 - d.0 * k, t.1 - d.1 * k);
                let at = |p: TilePos| out.get(&p).map(|(c, _)| *c);
                let step = rules::FEET_PER_TILE;
                let run_up = if t == start {
                    moved >= 2 * step
                } else if at(back(1)) == Some(cost.saturating_sub(step)) && cost >= step {
                    back(1) == start && moved >= step || back(1) != start && at(back(2)) == Some(cost.saturating_sub(2 * step)) && cost >= 2 * step
                } else {
                    false
                };
                let reach_ft = (crate::runtime::movement::long_jump_ft(strength, run_up) as f32 * times) as u32;
                if gap as u32 * rules::FEET_PER_TILE > reach_ft {
                    continue;
                }
                let nc = cost + (gap as u32 + 1) * rules::FEET_PER_TILE;
                if nc <= left && out.get(&land).is_none_or(|(c, _)| nc < *c) {
                    out.insert(land, (nc, t));
                    open.push(std::cmp::Reverse((nc, land)));
                }
            }
        }
        // Spaces with someone on them can be passed, not ended on (kept for the paths through them).
        let (tiles, passed) = out.into_iter().partition(|(f, _)| *f == start || self.space_for(*f, n, fly).is_none_or(|(space, _)| !fighters.iter().any(|(_, _, p)| space.contains(p))));
        Reach { tiles, passed }
    }

    /// The tiles an `n`-tile creature takes with its feet on `feet`, if the terrain lets it stand
    /// there: its whole square, or (squeezing, `true`) the square one size smaller.
    pub(super) fn space_at(&self, feet: TilePos, n: i32) -> Option<(Vec<TilePos>, bool)> {
        self.space_for(feet, n, false)
    }

    /// [`Game::space_at`] for a flier too (`fly`: over water, pits and low obstacles).
    pub(super) fn space_for(&self, feet: TilePos, n: i32, fly: bool) -> Option<(Vec<TilePos>, bool)> {
        let open = |t: &TilePos| !self.closed_for(*t, fly);
        let full = rules::footprint(rules::space_anchor(feet, n), n);
        if full.iter().all(open) {
            return Some((full, false));
        }
        if n > 1 {
            let small = rules::footprint(rules::space_anchor(feet, n - 1), n - 1);
            if small.iter().all(open) {
                return Some((small, true));
            }
        }
        None
    }

    /// Whether `who` stands squeezed into a space smaller than it (a Large creature in a
    /// corridor): only its moves cost more there (SRD 5.2.1, *Difficult Terrain*: a narrow opening
    /// sized for a creature one size smaller); `status` marks it.
    pub(super) fn squeezed(&self, who: Who) -> bool {
        let n = self.space_n(who);
        n > 1 && self.space_at(self.who_tile(who), n).is_some_and(|s| s.1)
    }

    /// A path from the reach map (excludes the start), also through allies' tiles.
    pub(super) fn path_to(reach: &Reach, start: TilePos, goal: TilePos) -> Vec<TilePos> {
        let mut path = Vec::new();
        let mut t = goal;
        while t != start {
            // (A reach map of another start tile leads nowhere: no path.)
            if path.len() > reach.tiles.len() + reach.passed.len() {
                return Vec::new();
            }
            path.push(t);
            match reach.tiles.get(&t).or_else(|| reach.passed.get(&t)) {
                Some((_, prev)) => t = *prev,
                None => return Vec::new(),
            }
        }
        path.reverse();
        path
    }

    /// Difficult terrain: the painted ground's material says so, or a rough decoration
    /// (undergrowth, rubble) stands there.
    pub(super) fn difficult_at(&self, t: TilePos) -> bool {
        if self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_ROUGH) {
            return true;
        }
        let m = &self.loaded.map;
        let per = (crate::project::TILE_SIZE / crate::ground::CELL) as i32;
        let v = m.ground.get(t.0 * per + per / 2, t.1 * per + per / 2);
        m.material_of(v).and_then(|id| self.project.db.material(id)).is_some_and(|d| d.difficult)
    }

    /// Starts walking the current fighter along `path` (paid as it goes). A fighter the player plays
    /// whose way jumps over a chasm is asked first (`chasms.rs`: the walk waits for *Jump across*).
    pub(super) fn walk(&mut self, path: Vec<TilePos>) {
        if self.offer_fight_jump(&path) {
            return;
        }
        if let Some(c) = &mut self.fight {
            c.walking = path;
        }
    }

    /// The walk on screen, a tile at a time (the body's move target walks it there): each step
    /// costs its feet and may draw opportunity attacks. Returns true while walking.
    fn update_walk(&mut self, _dt: f32) -> bool {
        let Some(c) = &self.fight else { return false };
        let who = c.current().who;
        let side = c.current().side;
        let fast = c.fast;
        // Still on the way to the last tile.
        let stepping = match self.who_index(who) {
            None => self.player().move_target.is_some(),
            Some(i) => self.loaded.entities[i].body.move_target.is_some(),
        };
        if stepping {
            return true;
        }
        let Some(c) = &mut self.fight else { return false };
        if c.walking.is_empty() {
            return false;
        }
        let next = c.walking.remove(0);
        let from = self.who_tile(who);
        // (A long jump over a gap: a foot of movement per foot jumped.)
        let span = (next.0 - from.0).abs().max((next.1 - from.1).abs());
        let cost = if span > 1 { span as u32 * rules::FEET_PER_TILE } else { rules::step_cost(self.difficult_at(next) || self.area_difficult(next, who)) };
        if span > 1 {
            let name = self.who_name(who);
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("jumps across")));
        }
        let disengaged = self.fight.as_ref().is_some_and(|c| c.turn.disengaged);
        // Leaving a foe's reach without Disengage: its opportunity attack (a reaction).
        if !disengaged {
            // (Not the creature it drags along: it comes with it.)
            let dragged = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling);
            let foes: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && !f.out && !f.down && !f.reacted && Some(f.who) != dragged).map(|f| f.who).collect());
            for foe in foes {
                let (fa, fnn) = (self.space_anchor(foe), self.space_n(foe));
                // (Its melee reach: a glaive's two tiles; from its whole space to the mover's.)
                let r = self.melee_spec(foe).map_or(1, |s| s.reach.max(1));
                let mn = self.space_n(who);
                let near = |t: TilePos| rules::space_dist(rules::space_anchor(t, mn), mn, fa, fnn) <= r;
                if near(from) && !near(next) && conditions::can_act(self.who_conditions(foe)) && !self.chasm_apart(foe, who) {
                    if let Some(spec) = self.melee_spec(foe) {
                        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(foe)) {
                            f.reacted = true;
                        }
                        let name = self.who_name(foe);
                        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("opportunity attack")));
                        self.opportunity = true;
                        self.make_attack(foe, who, &spec);
                        self.opportunity = false;
                    }
                }
            }
        }
        // (A hit may have put it down.)
        let still = self.fight.as_ref().is_some_and(|c| c.fighter(who).is_some_and(|f| !f.down && !f.out)) && conditions::rules(self.who_conditions(who)).speed > 0.0;
        if !still {
            if let Some(c) = &mut self.fight {
                c.walking.clear();
                c.then_attack = None;
                c.then_pick_up = None;
            }
            return true;
        }
        let ts = self.ts();
        // (A big creature's feet: the bottom middle of its square.)
        let n = self.space_n(who);
        let to = if n > 1 { self.space_feet(rules::space_anchor(next, n), n) } else { feet_spot(next, ts) };
        match self.who_index(who) {
            None if fast => self.player_mut().pos = to,
            None => self.player_mut().move_target = Some(to),
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                if fast {
                    e.body.pos = to;
                } else {
                    e.body.move_target = Some(to);
                }
                self.occupy(i);
            }
        }
        if let Some(c) = &mut self.fight {
            c.turn.moved += cost;
        }
        // A grappler drags the creature it holds into the tile it left.
        self.drag_grappled(who, from, next);
        // Its own thrown weapon lying there: picked up (free); characters the player plays pick up
        // everything lying there.
        self.pick_up_thrown(who, next);
        let played = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| !f.ai && f.side == Side::Party);
        if played {
            self.pick_up_at(who, next);
        }
        // Entering a readied foe's reach: its attack.
        let readied: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && f.readied && !f.reacted && !f.out && !f.down).map(|f| f.who).collect());
        for foe in readied {
            let r = self.melee_spec(foe).map_or(1, |s| s.reach.max(1));
            let mn = self.space_n(who);
            if rules::space_dist(rules::space_anchor(next, mn), mn, self.space_anchor(foe), self.space_n(foe)) <= r && !self.chasm_apart(foe, who) {
                if let Some(spec) = self.melee_spec(foe) {
                    if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(foe)) {
                        f.reacted = true;
                        f.readied = false;
                    }
                    self.make_attack(foe, who, &spec);
                }
            }
        }
        // Coming within range of a foe's readied spell: it is cast at it.
        self.readied_spells(who, side, next);
        // Into a lasting area: Spirit Guardians, Spike Growth, a Moonbeam act.
        self.areas_step(who, next);
        // The hero onto an encounter's way off the battle map: a flight (`roadside.rs`).
        if who == Who::Player && self.road_way_out_at(next) {
            self.roadside.stepped_out = true;
            if let Some(c) = &mut self.fight {
                c.walking.clear();
            }
        }
        true
    }

    /// `mover` ended a step on `at`: a foe's readied spell whose range now reaches it goes off at
    /// it (the reaction; its slot was paid when it was readied).
    fn readied_spells(&mut self, mover: Who, side: Side, at: TilePos) {
        let ready: Vec<(Who, String, u32)> = self.fight.as_ref().map_or(Vec::new(), |c| {
            c.order.iter().filter(|f| f.side != side && !f.reacted && !f.out && !f.down).filter_map(|f| f.readied_spell.clone().map(|(s, l)| (f.who, s, l))).collect()
        });
        for (caster, id, slot) in ready {
            let Some(d) = self.project.db.spell(&id).cloned() else { continue };
            let mn = self.space_n(mover);
            let dist = rules::space_dist(self.space_anchor(caster), self.space_n(caster), rules::space_anchor(at, mn), mn);
            if dist > d.range.tiles().max(1) || self.cover(caster, mover) == Cover::Total {
                continue;
            }
            // (Its concentration broke: the spell is lost.)
            let held = self.concentration_of(caster).as_deref() == Some(&format!("ready:{id}"));
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(caster)) {
                f.readied_spell = None;
                if held {
                    f.reacted = true;
                }
            }
            if !held {
                continue;
            }
            self.end_concentration(caster);
            let Ok((targets, point)) = self.spell_targets(caster, &d, slot, casting::CastAt::On(mover)) else { continue };
            let name = self.who_name(caster);
            self.fight_log(format!("{name}: {} ({})", crate::lang::tr(&d.name), crate::lang::tr_ui("readied")));
            self.resolve_spell(caster, &d, slot, &targets, Some(point));
        }
    }

    /// The creature `who` grapples follows it: into the tile `who` left (`from`) when it isn't
    /// next to `who`'s new tile any more.
    fn drag_grappled(&mut self, who: Who, from: TilePos, to: TilePos) {
        let Some(g) = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling) else { return };
        let n = self.space_n(who);
        if rules::space_dist(self.space_anchor(g), self.space_n(g), rules::space_anchor(to, n), n) <= 1 {
            return;
        }
        let p = feet_spot(from, self.ts());
        match self.who_index(g) {
            None => self.player_mut().pos = p,
            Some(i) => {
                self.loaded.entities[i].body.pos = p;
                self.occupy(i);
            }
        }
    }

    /// Whether character `uid` takes part in the fight (its turns move it).
    pub(super) fn fighting(&self, uid: u32) -> bool {
        self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.who == Who::Npc(uid) && !f.out))
    }

    // --------------------------------------------------------------------------- attacks

    /// The attacks a combatant can make: the hero's weapon, a stat block's attacks.
    pub(super) fn attack_specs(&self, who: Who) -> Vec<AttackSpec> {
        match who {
            // (In a beast's shape: the beast's attacks.)
            Who::Player if self.world.hero.shape.is_none() => {
                let w = self.attack_weapon();
                let mut v = vec![self.hero_spec(&w, false)];
                // A thrown weapon: a ranged attack too (it stays in hand: a simplification).
                if w.has(crate::defs::WeaponProperty::Thrown) && w.thrown_ft.is_some() && w.ranged.is_none() {
                    v.push(self.weapon_spec(&w, false, true));
                }
                v
            }
            _ => {
                let Some(b) = self.who_block(who) else { return Vec::new() };
                let effect = self.who_index(who).and_then(|i| self.touch_effect(i));
                // (A party member in its Wild Shape: the beast's attacks alone, nothing of the weapon in its hand.)
                let shaped = self.member_shape(who).is_some();
                let hand = self.who_index(who).filter(|_| !shaped);
                let projectile = hand.and_then(|i| self.loaded.entities[i].weapon.as_ref().and_then(|w| w.ranged.as_ref().map(|r| ShotLook::Picture(r.projectile.clone()))));
                // (A party member's Improved Critical.)
                let crit_on = self.who_traits(who).map_or(20, |t| t.crit_from);
                // (A party member's weapon: STR in melee, DEX at range; two-handed or not.)
                let classed = !shaped && matches!(who, Who::Npc(uid) if self.member_class(uid).is_some());
                let finesse = hand.is_some_and(|i| self.loaded.entities[i].weapon.as_ref().is_some_and(|w| w.has(crate::defs::WeaponProperty::Finesse)));
                // (A thrown weapon flies as the icon of the weapon in its hand.)
                let gear = hand.map(|i| self.gear_of(&self.loaded.entities[i]));
                let weapon_icon = gear.and_then(|g| g.item(crate::defs::EquipSlot::Weapon)).and_then(|id| self.project.db.item(id)).map(|d| ShotLook::Picture(d.icon.clone()));
                let gone = self.thrown_attacks(who);
                // (Magic Weapons, a magic or silvered weapon in its hand: through resistances to
                // nonmagical attacks.)
                let held = gear.and_then(|g| g.item(crate::defs::EquipSlot::Weapon)).and_then(|id| self.project.db.item(id));
                let hit = if b.features.iter().any(|f| f.name.eq_ignore_ascii_case("Magic Weapons")) || held.is_some_and(|d| d.magic.is_some()) {
                    crate::srd::HitKind::Magical
                } else if held.is_some_and(|d| d.silvered) {
                    crate::srd::HitKind::Silvered
                } else {
                    crate::srd::HitKind::Plain
                };
                // (Both hands free: a versatile weapon's two-handed damage, for a character whose
                // equipment shows it: a weapon in hand, nothing in the left.)
                let two_hands = gear.is_some_and(|eq| eq.item(crate::defs::EquipSlot::Weapon).is_some() && eq.item(crate::defs::EquipSlot::Offhand).is_none());
                let mut specs: Vec<AttackSpec> = b.attacks
                    .iter()
                    .filter(|a| !gone.contains(&a.name))
                    .flat_map(|a| {
                        let mut v = Vec::new();
                        if a.reach_ft > 0 {
                            let dice = if two_hands && !a.versatile.is_empty() { a.versatile.clone() } else { a.dice.clone() };
                            v.push(AttackSpec { name: a.name.clone(), bonus: a.bonus, dice, damage_type: a.damage_type, ranged: false, reach: (a.reach_ft / 5).max(1) as i32, range: 0, long: 0, crit_on, effect: effect.clone(), projectile: None, ability: classed.then_some(Ability::Str), finesse, extra: a.extra.clone(), riders: a.on_hit.clone(), hit, anim: a.anim.clone(), ..Default::default() });
                        }
                        if a.range_ft > 0 {
                            // (Melee or ranged: a thrown weapon.)
                            let thrown = a.reach_ft > 0;
                            let projectile = if thrown { weapon_icon.clone().or_else(|| projectile.clone()) } else { projectile.clone() };
                            v.push(AttackSpec { name: a.name.clone(), bonus: a.bonus, dice: a.dice.clone(), damage_type: a.damage_type, ranged: true, reach: 0, range: (a.range_ft / 5).max(1) as i32, long: (a.long_ft.max(a.range_ft) / 5).max(1) as i32, crit_on, effect: None, projectile, ability: classed.then_some(if thrown { Ability::Str } else { Ability::Dex }), finesse, thrown, extra: a.extra.clone(), riders: a.on_hit.clone(), hit, anim: a.anim.clone(), ..Default::default() });
                        }
                        v
                    })
                    .collect();
                // Its weapons thrown and nothing else left: an unarmed strike (1 + STR).
                if specs.is_empty() && !gone.is_empty() {
                    let m = b.abilities.modifier(Ability::Str);
                    let bonus = crate::srd::abilities::proficiency_bonus(b.proficiency_level()) + m;
                    specs.push(AttackSpec { name: crate::lang::tr_ui("Unarmed strike").into_owned(), bonus, dice: (1 + m).max(1).to_string(), damage_type: Some(DamageType::Bludgeoning), ranged: false, reach: 1, crit_on, ability: Some(Ability::Str), ..Default::default() });
                } else if classed {
                    // (A party member's Weapon Mastery: the weapon in its hand's.)
                    self.member_mastery(who, &mut specs);
                }
                // (A party member's coated weapon or ammunition, 0.44.)
                if hand.is_some_and(|i| self.loaded.entities[i].coating.is_some()) {
                    for s in specs.iter_mut().filter(|s| !s.thrown) {
                        s.poison = self.member_coated(who, s.ranged);
                    }
                }
                specs
            }
        }
    }

    /// The hero's attack with weapon `w` (`offhand`: no ability modifier on the damage).
    pub(super) fn hero_spec(&self, w: &crate::defs::Weapon, offhand: bool) -> AttackSpec {
        self.weapon_spec(w, offhand, false)
    }

    /// The bonus attacks with the weapon in `who`'s left hand (two-weapon fighting): a strike,
    /// and a throw for a thrown weapon. Its damage has no ability modifier unless that is
    /// negative; the fighting style *Two-Weapon Fighting* adds it. The weapon's own +N counts.
    pub(super) fn offhand_specs(&self, who: Who) -> Vec<AttackSpec> {
        let Some(w) = self.offhand_weapon(who) else { return Vec::new() };
        let thrown = w.has(crate::defs::WeaponProperty::Thrown) && w.thrown_ft.is_some() && w.ranged.is_none();
        let mut v = match who {
            Who::Player => {
                let mut v = vec![self.weapon_spec(&w, true, false)];
                if thrown {
                    v.push(self.weapon_spec(&w, true, true));
                }
                v
            }
            Who::Npc(_) => self.npc_offhand_specs(who, &w, thrown),
        };
        let name = self.offhand_item(who).and_then(|id| self.project.db.item(&id).map(|d| crate::lang::tr(&d.name))).unwrap_or_default();
        for s in &mut v {
            s.offhand = true;
            s.name = name.clone();
        }
        v
    }

    /// A character's bonus attacks with weapon `w` in its left hand, from its stat block: the
    /// better of STR and DEX for a finesse weapon (else STR), its proficiency bonus (a party
    /// member's only with proficiency in the weapon), the weapon's +N.
    fn npc_offhand_specs(&self, who: Who, w: &crate::defs::Weapon, thrown: bool) -> Vec<AttackSpec> {
        use crate::classes::FightingStyle as F;
        use crate::defs::WeaponProperty as P;
        let Some(b) = self.who_block(who) else { return Vec::new() };
        let Some(d) = self.offhand_item(who).and_then(|id| self.project.db.item(&id)) else { return Vec::new() };
        let m = |a: Ability| b.abilities.modifier(a);
        let ability = if w.has(P::Finesse) && m(Ability::Dex) > m(Ability::Str) { Ability::Dex } else { Ability::Str };
        let classed = matches!(who, Who::Npc(uid) if self.member_class(uid).is_some());
        let proficient = !classed || crate::srd::equipment::weapon_proficient(|p| b.proficiencies.iter().any(|x| crate::srd::abilities::proficiency_id(x) == p), w, &d.srd);
        let prof = if proficient { crate::srd::abilities::proficiency_bonus(b.proficiency_level()) } else { 0 };
        let t = self.who_traits(who);
        let style = t.as_ref().is_some_and(|t| t.styles.contains(&F::TwoWeaponFighting));
        let magic = self.item_bonus(who, &d.id);
        let md = m(ability);
        let dmg = crate::hands::offhand_damage_mod(md, style) + magic +t.as_ref().map_or(0, |t| t.bonus(crate::classes::BonusTo::Damage));
        let bonus = md + prof + magic + t.as_ref().map_or(0, |t| t.bonus(crate::classes::BonusTo::Attack));
        let dice = if dmg == 0 { w.damage_dice() } else { format!("{}{dmg:+}", w.damage_dice()) };
        let hit = if d.magic.is_some() || b.features.iter().any(|f| f.name.eq_ignore_ascii_case("Magic Weapons")) {
            crate::srd::HitKind::Magical
        } else if d.silvered {
            crate::srd::HitKind::Silvered
        } else {
            crate::srd::HitKind::Plain
        };
        let crit_on = t.as_ref().map_or(20, |t| t.crit_from).min(20);
        let mastery = if classed { self.mastery_for(who, &d.id) } else { None };
        let strike = AttackSpec { bonus, dice, damage_type: w.damage_type, reach: w.reach_tiles(), crit_on, effect: w.effect.clone(), ability: Some(ability), finesse: w.has(P::Finesse), hit, anim: w.hit_anim.clone(), mastery, ability_mod: md, ..Default::default() };
        let mut v = vec![strike.clone()];
        if thrown {
            let (n, l) = w.thrown_ft.unwrap_or((20, 60));
            v.push(AttackSpec { ranged: true, reach: 0, range: (n / 5).max(1) as i32, long: (l / 5).max(1) as i32, projectile: Some(ShotLook::Picture(d.icon.clone())), thrown: true, effect: None, ..strike });
        }
        v
    }

    /// The hero's attack with weapon `w` (`offhand`: no ability modifier on the damage; `thrown`:
    /// a thrown weapon's ranged attack) by the SRD: finesse (STR or DEX, the better), versatile
    /// (its larger die with the off-hand free), reach, heavy (disadvantage for the Small),
    /// loading, the proficiency bonus only with proficiency.
    pub(super) fn weapon_spec(&self, w: &crate::defs::Weapon, offhand: bool, thrown: bool) -> AttackSpec {
        use crate::classes::FightingStyle as F;
        use crate::defs::WeaponProperty as P;
        let t = self.hero_traits().unwrap_or_default();
        let ranged = w.ranged.is_some() || thrown;
        let unarmed = self.current_weapon().is_none() && !offhand;
        let (str_m, dex_m) = (self.world.abilities.modifier(Ability::Str), self.world.abilities.modifier(Ability::Dex));
        let ability = if w.has(P::Finesse) {
            if dex_m > str_m { Ability::Dex } else { Ability::Str }
        } else if w.ranged.is_some() {
            Ability::Dex
        } else {
            Ability::Str
        };
        let mut m = self.world.abilities.modifier(ability);
        // Shillelagh: a melee weapon's new die, the spellcasting ability, magical hits.
        // (The right hand's weapon: the spell names one weapon.)
        let shillelagh = if ranged || unarmed || offhand { None } else { conditions::buffs(&self.world.hero.effects).find_map(|b| if let conditions::Buff::WeaponDie { dice } = b { Some(dice.clone()) } else { None }) };
        if shillelagh.is_some() {
            m = m.max(self.spell_mod(Who::Player));
        }
        let free_hand = self.world.hero.equipment.item(crate::defs::EquipSlot::Offhand).is_none();
        let mut base_dice = if !offhand && !thrown && w.has(P::Versatile) && !w.versatile.is_empty() && free_hand { w.versatile.clone() } else { w.damage_dice() };
        if let Some(d) = &shillelagh {
            base_dice = d.clone();
        }
        // Martial Arts: an unarmed strike with DEX if better, the class's martial arts die.
        if unarmed && t.martial_arts {
            m = m.max(dex_m);
            let die = self.who_number(Who::Player, "martial_arts.dice_value").max(4);
            base_dice = format!("1d{die}");
        }
        // The proficiency bonus with proficiency in the weapon (bare hands always).
        let slot = if offhand { crate::defs::EquipSlot::Offhand } else { crate::defs::EquipSlot::Weapon };
        let srd = self.world.hero.equipment.item(slot).and_then(|id| self.project.db.item(id)).map_or(String::new(), |d| d.srd.clone());
        let proficient = unarmed || crate::srd::equipment::weapon_proficient(|p| self.world.is_proficient(p), w, &srd);
        let prof = if proficient { crate::srd::abilities::proficiency_bonus(self.world.player_level()) } else { 0 };
        // The off-hand adds a positive modifier only with Two-Weapon Fighting.
        let dmg_mod = if offhand { crate::hands::offhand_damage_mod(m, t.styles.contains(&F::TwoWeaponFighting)) } else { m };
        // Magic: the weapon's +N (its ammunition's when shooting), the items' bonuses.
        let mut magic = if unarmed { 0 } else { self.world.hero.equipment.item(slot).map_or(0, |id| self.item_bonus(Who::Player, id)) };
        // What makes the hit: a magic or silvered weapon, or the ammunition shot.
        let mut made_of: Vec<String> = if unarmed { Vec::new() } else { self.world.hero.equipment.item(slot).map(str::to_string).into_iter().collect() };
        if let Some(r) = w.ranged.as_ref().filter(|r| !r.ammo.is_empty() && !thrown) {
            if let Some((ammo, ..)) = self.next_ammo(Who::Player, &r.ammo) {
                magic += self.item_bonus(Who::Player, &ammo);
                made_of.push(ammo);
            }
        }
        let made = |f: &dyn Fn(&crate::defs::ItemDef) -> bool| made_of.iter().any(|id| self.project.db.item(id).is_some_and(f));
        let hit = if shillelagh.is_some() || made(&|d| d.magic.is_some()) {
            crate::srd::HitKind::Magical
        } else if made(&|d| d.silvered) {
            crate::srd::HitKind::Silvered
        } else {
            crate::srd::HitKind::Plain
        };
        let dmg_mod = dmg_mod + magic + t.bonus(crate::classes::BonusTo::Damage);
        // (A net does no damage: no modifier on its 0.)
        let dice = if dmg_mod == 0 || srd == "net" { base_dice } else { format!("{base_dice}{dmg_mod:+}") };
        let (range, long) = match (&w.ranged, thrown) {
            (_, true) => w.thrown_ft.map_or((4, 12), |(n, l)| ((n / 5).max(1) as i32, (l / 5).max(1) as i32)),
            (Some(r), _) => (r.range.round() as i32, if r.long_range > 0.0 { r.long_range } else { r.range * 2.0 }.round() as i32),
            (None, _) => (0, 0),
        };
        // (Heavy, SRD 5.2.1: disadvantage without Strength 13 for a melee weapon, Dexterity 13 for a ranged one.)
        let heavy = w.has(P::Heavy) && self.world.abilities.score(if w.ranged.is_some() { Ability::Dex } else { Ability::Str }) < 13;
        // (Its mastery, when the hero's Weapon Mastery covers it; bare hands have none.)
        let mastery = if unarmed { None } else { self.world.hero.equipment.item(slot).and_then(|id| self.mastery_for(Who::Player, id)) };
        let item_icon = self.world.hero.equipment.item(slot).and_then(|id| self.project.db.item(id)).map(|d| ShotLook::Picture(d.icon.clone()));
        AttackSpec {
            name: String::new(),
            // (Archery: +2 to ranged attacks.)
            bonus: m + prof + magic + t.bonus(crate::classes::BonusTo::Attack) + if w.ranged.is_some() && t.styles.contains(&F::Archery) { 2 } else { 0 },
            dice,
            damage_type: w.damage_type,
            ranged,
            reach: if ranged { 0 } else { w.reach_tiles() },
            range,
            long,
            // (Improved / Superior Critical.)
            crit_on: t.crit_from.min(20),
            effect: w.effect.clone(),
            projectile: if thrown { item_icon } else { w.ranged.as_ref().map(|r| ShotLook::Picture(r.projectile.clone())) },
            thrown,
            brutal: if ranged { 0 } else { t.brutal_dice },
            // (Great Weapon Fighting: a melee weapon in both hands, two-handed or versatile.)
            reroll_low: !ranged && !offhand && (w.has(P::TwoHanded) || (w.has(P::Versatile) && free_hand)) && t.styles.contains(&F::GreatWeaponFighting),
            ability: Some(ability),
            spell: false,
            flurry: false,
            finesse: w.has(P::Finesse),
            loading: w.has(P::Loading),
            disadvantage: heavy,
            hit,
            poison: self.coated_attack(&made_of),
            net: srd == "net",
            anim: w.hit_anim.clone(),
            mastery,
            ability_mod: m,
            ..Default::default()
        }
    }

    /// A combatant's melee attack (opportunity attacks, readied ones).
    pub(in crate::runtime) fn melee_spec(&self, who: Who) -> Option<AttackSpec> {
        self.attack_specs(who).into_iter().find(|s| !s.ranged)
    }

    /// The attack `spec` can make on `target` from where `who` stands, or why not.
    pub(super) fn can_attack(&self, who: Who, target: Who, spec: &AttackSpec) -> Result<(), &'static str> {
        // Charmed: never against the charmer.
        if self.charmed_by(who) == Some(target) {
            return Err("Charmed");
        }
        let dist = self.who_dist(who, target);
        if spec.ranged {
            if dist > spec.long.max(spec.range) {
                return Err("Out of range");
            }
            if self.cover(who, target) == Cover::Total {
                return Err("No line of sight");
            }
        } else if dist > spec.reach.max(1) {
            return Err("Out of reach");
        } else if self.chasm_apart(who, target) {
            // (One at the bottom of a chasm, the other above: `chasms.rs`.)
            return Err("Out of reach: the chasm");
        } else if self.out_of_melee_height(who, target) {
            // (Levitate: up in the air, out of a blade's reach.)
            return Err("Out of reach: it hangs in the air");
        }
        Ok(())
    }

    /// The cheapest tile of `reach` from which `who` can attack `target` with one of its attacks
    /// that aren't throws (what a click on a foe out of reach walks to): next to it for a blade, a
    /// tile in range that sees it for a bow (a foe behind a stall: around the stall, not up to
    /// the foe). On a tie the farther from the target.
    pub(super) fn attack_spot(&self, who: Who, target: Who, reach: &Reach) -> Option<TilePos> {
        let specs: Vec<AttackSpec> = self.attack_specs(who).into_iter().filter(|s| !s.thrown).collect();
        let (mn, ta, tn) = (self.space_n(who), self.space_anchor(target), self.space_n(target));
        let from = |p: TilePos| {
            let dist = rules::space_dist(rules::space_anchor(p, mn), mn, ta, tn);
            // (No attack of its own but throws: next to it, as before.)
            let cover = self.cover_from(p, who, target);
            let high = self.out_of_melee_height(who, target);
            let ok = if specs.is_empty() { dist <= 1 && !high } else { specs.iter().any(|s| if s.ranged { dist <= s.long.max(s.range) && cover != Cover::Total } else { dist <= s.reach.max(1) && !high }) };
            ok.then_some((cover, dist))
        };
        reach.iter().filter_map(|(p, (cost, _))| from(*p).map(|(c, d)| (*p, *cost, c, d))).min_by_key(|(p, cost, c, d)| (*cost, *c, -d, *p)).map(|(p, ..)| p)
    }

    /// The cover `target` has against `who`: lines from the attacker's tile centre to the
    /// target tile's corners, blocked by walls, tall props and other creatures.
    pub(super) fn cover(&self, who: Who, target: Who) -> Cover {
        // (A big attacker: from the tile of its space that sees best.)
        self.who_space(who).into_iter().map(|a| self.cover_from(a, who, target)).min().unwrap_or_default()
    }

    /// The cover `target` would have against `who` standing on tile `a`.
    pub(super) fn cover_from(&self, a: TilePos, who: Who, target: Who) -> Cover {
        let ts = self.ts();
        // (The target's whole space: a big creature's square.)
        let (t, n) = (self.space_anchor(target), self.space_n(target));
        if rules::space_dist(a, 1, t, n) <= 1 {
            return Cover::None;
        }
        let space = rules::footprint(t, n);
        let from = vec2((a.0 as f32 + 0.5) * ts, (a.1 as f32 + 0.5) * ts);
        let creatures: Vec<TilePos> = self.fighter_tiles(who).into_iter().filter(|(w, _, _)| *w != target && *w != who).map(|(_, _, p)| p).collect();
        let inset = 0.15 * ts;
        let size = n as f32 * ts;
        let corners = [(inset, inset), (size - inset, inset), (inset, size - inset), (size - inset, size - inset)];
        // Walls and tall props block lines; creatures in the way give half cover at most (the SRD).
        let (mut walls, mut creature) = (0, false);
        for (dx, dy) in corners {
            let to = vec2(t.0 as f32 * ts + dx, t.1 as f32 * ts + dy);
            let (mut wall, mut body) = (false, false);
            for p in crate::grid::line_tiles(from, to, ts).filter(|p| *p != a && !space.contains(p)) {
                wall |= self.blocks_shot(p.0, p.1) || self.loaded.occupancy.has(p.0, p.1, super::occupancy::OCC_HIGH);
                body |= creatures.contains(&p);
            }
            if wall {
                walls += 1;
            } else if body {
                creature = true;
            }
        }
        let cover = Cover::of_lines(walls, corners.len());
        if creature && cover < Cover::Half {
            Cover::Half
        } else {
            cover
        }
    }

    /// Who charmed `who` (still in the fight), if anyone.
    pub(super) fn charmed_by(&self, who: Who) -> Option<Who> {
        self.who_of_tag(conditions::origin_of(self.who_conditions(who), Condition::Charmed))
    }

    /// The source of `who`'s fear while it can see it (the frightened condition's rules count
    /// only then); None = not frightened, the source unknown or out of sight.
    pub(super) fn fear_in_sight(&self, who: Who) -> Option<Who> {
        let s = self.who_of_tag(conditions::origin_of(self.who_conditions(who), Condition::Frightened))?;
        let gone = self.fight.as_ref().and_then(|c| c.fighter(s)).is_none_or(|f| f.out);
        (!gone && self.cover(who, s) != Cover::Total).then_some(s)
    }

    /// `who`'s condition rules in a fight: frightened counts only while its source is in sight
    /// (an unknown source: always).
    fn fight_rules(&self, who: Who) -> conditions::Rules {
        let list = self.who_conditions(who);
        let fear_by = conditions::origin_of(list, Condition::Frightened);
        if conditions::has(list, Condition::Frightened) && !fear_by.is_empty() && self.fear_in_sight(who).is_none() {
            let calm: Vec<_> = list.iter().filter(|a| a.condition != Some(Condition::Frightened)).cloned().collect();
            return conditions::rules(&calm);
        }
        conditions::rules(list)
    }

    /// The situation of an attack (for advantage and disadvantage).
    fn situation(&self, who: Who, target: Who, spec: &AttackSpec) -> AttackSituation {
        let dist = self.who_dist(who, target);
        let me = self.fight_rules(who);
        let them = conditions::rules(self.who_conditions(target));
        let c = self.fight.as_ref();
        let my_side = c.and_then(|c| c.fighter(who)).map(|f| f.side);
        let enemy_adjacent = c.is_some_and(|c| {
            c.order.iter().any(|f| Some(f.side) != my_side && !f.out && !f.down && self.who_dist(f.who, who) <= 1 && conditions::can_act(self.who_conditions(f.who)))
        });
        AttackSituation {
            ranged: spec.ranged,
            adjacent: dist <= 1,
            enemy_adjacent,
            long_range: spec.ranged && dist > spec.range,
            attacker_disadvantage: me.attack_disadvantage || spec.disadvantage || (!spec.spell && self.who_armor_untrained(who)) || self.grappled_elsewhere(who, target),
            // (Unseen: invisible, hidden, or the target can't see it: darkness, fog.)
            // (Truesight, blindsight, See Invisibility: the invisible are seen; can_see knows.)
            attacker_unseen: c.and_then(|c| c.fighter(who)).is_some_and(|f| f.hidden && !self.perceives(target, who)) || !self.can_see(target, who),
            target_prone: conditions::has(self.who_conditions(target), Condition::Prone),
            target_helpless: conditions::has(self.who_conditions(target), Condition::Restrained) || them.str_dex_saves_fail || them.blinded,
            target_unseen: !self.can_see(who, target),
            // (Dodge: only against an attacker it can see; lost when incapacitated or at speed 0. SRD 5.2.1.)
            target_dodging: self.dodge_holds(target) && self.can_see(target, who),
            // The Grappler feat: advantage against the creature it grapples (counted as a helping hand).
            // (And Reckless Attack: the attacker's on its STR melee attacks, the target's on all.)
            // (Pack Tactics: an ally of the attacker's next to the target.)
            helped: c.is_some_and(|c| c.helped.contains(&target)) || (c.and_then(|c| c.fighter(who)).is_some_and(|f| f.grappling == Some(target)) && self.has_grapple_advantage(who)) || self.reckless_edge(who, target, spec) || self.pack_tactics(who, target),
        }
    }

    /// Whether `who`'s Dodge holds: it took the action, can act and can move (SRD 5.2.1, *Dodge*).
    pub(super) fn dodge_holds(&self, who: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.dodging) && conditions::can_act(self.who_conditions(who)) && self.who_speed(who) > 0
    }

    /// Whether `who` is grappled by someone other than `target` (SRD 5.2.1, *Grappled*: disadvantage on attacks against
    /// any target but the grappler). A grapple whose grappler is unknown counts for nobody.
    pub(super) fn grappled_elsewhere(&self, who: Who, target: Who) -> bool {
        let list = self.who_conditions(who);
        let by = conditions::origin_of(list, Condition::Grappled);
        conditions::has(list, Condition::Grappled) && grappled_disadvantage(by, &self.who_tag(target))
    }

    /// The chance (0-1) `spec` hits `target` (the UI).
    pub(super) fn hit_chance(&self, who: Who, target: Who, spec: &AttackSpec) -> f32 {
        let spec = &self.buffed(who, spec);
        let mode = rules::odds(&self.situation(who, target, spec)).mode();
        let ac = self.who_ac(target) + self.cover(who, target).ac_bonus();
        rules::AttackRoll::chance(spec.bonus, ac, mode)
    }

    /// Rolls an attack of `who` on `target` and applies its damage and condition (the
    /// reactions to it in between, `reactions.rs`: an asked one holds the attack).
    pub(super) fn make_attack(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        // (What is seen of it waits for its blow while it is made; an attack it makes in turn, Cleave's, has its own.)
        let outer = self.shown.hold.take();
        let made = self.attack_roll(who, target, spec);
        self.shown.hold = outer;
        made
    }

    /// [`Self::make_attack`]: the roll and what follows.
    fn attack_roll(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        // (Time Stop ends when its caster attacks another.)
        self.time_stop_broken(who, target);
        // Sanctuary, Mirror Image: the attack may be over before its roll.
        if self.defences_before(who, target, spec) {
            return false;
        }
        // A net (SRD 5.2.1, gear): no attack roll, a Dexterity save (`throwing.rs`).
        if spec.net {
            return self.throw_net(who, target, spec);
        }
        let mut spec = self.buffed(who, spec);
        // (Bless / Bane: a die on the attack roll.)
        spec.bonus += self.buff_roll(who, true);
        let spec = &spec;
        let sit = self.situation(who, target, spec);
        let mut odds = rules::odds(&sit);
        // (A buff's advantage on the next attack, spent by it; attacks at an exposed target:
        // Guiding Bolt's once, Shining Smite's; Blur, Protection from Evil and Good.)
        odds.advantage |= self.take_next_attack(who, target);
        odds.advantage |= self.take_exposed(target);
        // (Foresight: advantage on its attack rolls.)
        odds.advantage |= conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Advantage { attacks: true, .. }));
        odds.disadvantage |= self.defence_disadvantage(who, target);
        // (Escape the Horde: opportunity attacks at it have disadvantage.)
        odds.disadvantage |= self.opportunity && self.who_traits(target).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::EscapeTheHorde));
        // (Weapon mastery: its Vex on the target, a Sap on it; spent by this roll.)
        let (vex, sap) = self.mastery_odds(who, target);
        (odds.advantage, odds.disadvantage) = (odds.advantage || vex, odds.disadvantage || sap);
        let mode = odds.mode();
        let cover = self.cover(who, target);
        let ac = self.who_ac(target) + cover.ac_bonus();
        let auto_crit = sit.adjacent && conditions::rules(self.who_conditions(target)).hits_crit;
        let mut roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
        // (Lucky: a natural 1 is rolled again.)
        if roll.d20 == 1 && self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::Lucky)) {
            roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
        }
        let attack_rec = |label: &str, roll: &rules::AttackRoll| crate::srd::RollRecord { label: label.to_string(), id: "attack".into(), dice: format!("d20 ({})", roll.other.map_or(roll.d20.to_string(), |o| format!("{}/{o}", roll.d20))), modifier: spec.bonus as i64, total: roll.total as i64, dc: ac, success: Some(roll.hit), natural: if roll.d20 == 20 || roll.d20 == 1 { roll.d20 as u8 } else { 0 }, mode };
        let mut label = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("attack"));
        // (Heroic Inspiration: the hero's (a party member's) missed attack is rolled again, SRD 5.2.1; the miss stays in the log.)
        if !roll.hit && self.holds_inspiration(who) && self.spend_heroic(who) {
            self.world.log_roll(attack_rec(&label, &roll));
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("heroic inspiration"));
            if let Some(c) = &mut self.fight {
                c.log(line);
            }
            roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
            label = format!("{label} ({})", crate::state::HEROIC_REROLL);
        }
        // Boon of Combat Prowess: a miss hits instead, once until its next turn.
        if !roll.hit && self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::HitOnMiss).then_some(())).is_some() && self.once(who, "hit-on-miss") {
            roll.hit = true;
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Peerless Aim"));
            if let Some(c) = &mut self.fight {
                c.log(line);
            }
        }
        // Autoplay `crit always|never`: the hits of the player's side.
        let party = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.side == Side::Party);
        if let (true, Some(always)) = (party && roll.hit, self.juice.crit_mode) {
            roll.crit = always;
        }
        // Bardic Inspiration; attacking keeps a rage going.
        self.inspire_attack(who, &mut roll);
        if let Some(fx) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)).map(|f| &mut f.fx) {
            fx.rage_kept = true;
        }
        // Attacking gives a hidden attacker away; Help is used up.
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.hidden = false;
            }
            c.helped.retain(|w| *w != target);
        }
        let (aname, tname) = (self.who_name(who), self.who_name(target));
        let weapon = if spec.name.is_empty() { String::new() } else { format!(" ({})", spec.name) };
        let result = if roll.crit {
            crate::lang::tr_ui("critical hit").into_owned()
        } else if roll.hit {
            crate::lang::tr_ui("hit").into_owned()
        } else {
            crate::lang::tr_ui("miss").into_owned()
        };
        let cover_text = if cover == Cover::None { String::new() } else { format!(" [{}]", crate::lang::tr_ui(cover.id())) };
        let line = format!("{aname} > {tname}{weapon}: {}{cover_text}: {result}", roll.text());
        self.world.log_roll(attack_rec(&label, &roll));
        let logged = line.clone();
        if let Some(c) = &mut self.fight {
            c.log(line);
        }
        // Face the target; a ranged attack flies.
        let (from, to) = (self.who_pos(who), self.who_pos(target));
        let d = to - from;
        if let Some(f) = Facing::from_vec(d.x, d.y) {
            match self.who_index(who) {
                None => self.player_mut().facing = f,
                Some(i) => self.loaded.entities[i].body.facing = f,
            }
        }
        // Its attack clip, once (a spell's attack: none, casting has no clip of its own). What is seen and heard of
        // the attack waits for the clip's blow, a shot's for its arrival (`shown.rs`): the rules are decided now.
        if !spec.spell {
            if let Some(i) = self.who_index(who) {
                self.loaded.entities[i].strike_melee = !spec.ranged;
            }
            self.start_fight_strike(who);
            self.shown.hold = self.blow_hold(who, target, spec);
            if self.holding() {
                let hp = self.who_hp(target).0;
                self.show(Show::Target(target, hp));
            }
        }
        // (From the hand that shoots or throws to the target's chest; past it on a miss; it leaves the hand at the blow.)
        if let Some(p) = &spec.projectile {
            let (hand, _) = self.body_points(who, spec.offhand);
            let (_, chest) = self.body_points(target, false);
            self.show(Show::Shot(hand, chest, roll.hit, self.who_look_scale(target), p.clone()));
        }
        self.show(Show::Sound(self.project.config.sfx.attack.clone()));
        // A thrown weapon leaves the hand and lands next to the target (hit or miss).
        if spec.thrown {
            self.after_throw(who, target, spec);
        }
        if !roll.hit {
            let head = (to, self.ts() * 1.1);
            self.miss_number(head);
            // (Graze: damage on a miss.)
            self.mastery_miss(who, target, spec);
            return false;
        }
        // The target's reaction to the hit (Shield, Parry, Uncanny Dodge…).
        let react = match self.hit_reaction(who, target, spec, &roll, &logged) {
            reactions::ReactNow::Wait => return true,
            reactions::ReactNow::Use(c) => c,
            reactions::ReactNow::None => reactions::ReactChoice::Pass,
        };
        self.land_attack(who, target, spec, roll, logged, react)
    }

    /// A hit's damage and what comes with it, after the target's reaction `react`: a Shield or
    /// Parry that raises the AC above the roll turns it into a miss.
    fn land_attack(&mut self, who: Who, target: Who, spec: &AttackSpec, roll: rules::AttackRoll, logged: String, react: reactions::ReactChoice) -> bool {
        let mode = roll.mode;
        let to = self.who_pos(target);
        if self.ac_reaction(target, react, &roll) {
            // (Its shot, flying at the chest, passes by instead.)
            self.shot_turns_to_miss();
            if let Some(l) = self.fight.as_mut().and_then(|c| c.log.iter_mut().rev().find(|l| **l == logged)) {
                l.push_str(&format!(" > {}", crate::lang::tr_ui("miss")));
            }
            let head = (to, self.ts() * 1.1);
            self.miss_number(head);
            self.mastery_miss(who, target, spec);
            return false;
        }
        // Divine Smite: the hero is asked (by rule a critical hit).
        let (smite, smite_spell) = match self.smite_check(who, target, spec, &roll, &logged, react) {
            reactions::SmiteNow::Wait => return true,
            reactions::SmiteNow::Yes(slot) => (Some(slot), None),
            reactions::SmiteNow::Spell(id, slot) => (None, Some((id, slot))),
            reactions::SmiteNow::No => (None, None),
        };
        let dice = if roll.crit { rules::crit_dice(&spec.dice) } else { spec.dice.clone() };
        // (A net does no damage: it restrains.)
        let mut amount = if spec.net { 0 } else { roll_damage(&dice, spec.reroll_low) };
        // Savage Attacker: once per turn a weapon's damage dice are rolled twice, the better counts.
        if !spec.net && !spec.spell && self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::SavageAttacker).then_some(())).is_some() && self.once(who, "savage") {
            let again = roll_damage(&dice, spec.reroll_low);
            self.fight_log(format!("{}: {} {amount} / {again}", self.who_name(who), crate::lang::tr_ui("Savage Attacker")));
            amount = amount.max(again);
        }
        // Brutal Critical: one more weapon die per step on a critical melee hit.
        if roll.crit && spec.brutal > 0 {
            if let Some((n, sides)) = first_dice(&spec.dice) {
                let _ = n;
                amount += roll_damage(&format!("{}d{sides}", spec.brutal), spec.reroll_low);
            }
        }
        // The attacker's riders (Sneak Attack…), the target's reaction (Uncanny Dodge…).
        amount += self.rider_damage(who, target, spec, mode, roll.crit);
        // (A die on its weapon's damage: Ray of Enfeeblement's 1d8 off.)
        if !spec.spell {
            amount = (amount + self.damage_die(who)).max(0);
        }
        let amount = self.react_to_hit(who, target, spec, amount, react);
        // More damage of other types (a dragon's bite's fire), doubled on a critical hit.
        let mut parts = vec![(amount, spec.damage_type)];
        for x in &spec.extra {
            let dice = if roll.crit { rules::crit_dice(&x.dice) } else { x.dice.clone() };
            parts.push((roll_damage(&dice, false), x.damage_type));
        }
        // Improved Divine Smite; Divine Smite's slot.
        parts.extend(self.melee_riders(who, spec, roll.crit));
        if let Some(slot) = smite {
            parts.push(self.smite_part(who, target, slot, roll.crit));
        }
        // (A smite spell, Shining Smite: its slot and bonus action, its damage with the hit's.)
        if let Some((id, slot)) = &smite_spell {
            parts.extend(self.smite_spell_damage(who, target, id, *slot, roll.crit));
        }
        // The buffs' damage on weapon hits (Divine Favor, Hunter's Mark, a smite).
        if !spec.spell {
            for (dice, t) in self.hit_buffs(who, target) {
                let dice = if roll.crit { rules::crit_dice(&dice) } else { dice };
                parts.push((roll_damage(&dice, false), t.or(spec.damage_type)));
            }
        }
        let total: i32 = parts.iter().map(|p| p.0).sum();
        // The damage onto the attack's line ("hit, 7"; before resistances).
        if let Some(l) = self.fight.as_mut().and_then(|c| c.log.iter_mut().rev().find(|l| **l == logged)) {
            l.push_str(&format!(", {total}"));
        }
        // The hit's animation on the target.
        if !spec.anim.is_empty() {
            self.show(Show::Anim(spec.anim.clone(), target));
        }
        // A finishing blow of the player's in melee: Kill or Knock out? (held until chosen)
        if self.asks_knock_out(who, target, spec, &parts) {
            // (The blow lands: a coating's dose is spent on it.)
            if !spec.poison.is_empty() {
                let poison = spec.poison.clone();
                self.spend_coating_of(who, &poison);
            }
            if let Some(c) = &mut self.fight {
                c.pending_blow = Some(PendingBlow { who, target, parts, crit: roll.crit, hit: spec.hit });
            }
            // (Asked before the swing: the clip starts on the answer, `shown.rs`.)
            self.ask_before_blow(who);
            self.open_fight_menu(menu::MenuKind::Finish, menu::finish_rows());
            return true;
        }
        self.combat_damage_parts(target, &parts, roll.crit, Some(who), spec.hit);
        if let Some((id, slot)) = &smite_spell {
            self.smite_spell_rest(who, target, id, *slot);
        }
        // (Fire Shield: a melee hit from next to it burns the attacker.)
        if !spec.ranged {
            self.retaliate(who, target);
        }
        self.on_hit_saves(who, target, spec);
        self.hit_riders(who, target, spec);
        // The weapon's mastery (Cleave, Push, Sap, Slow, Topple, Vex).
        self.mastery_hit(who, target, spec, total);
        // A coated weapon or arrow: the poison's dose.
        if !spec.poison.is_empty() {
            self.deliver_coating(who, target, &spec.poison);
        }
        if let Some(fx) = &spec.effect {
            match target {
                Who::Player => self.apply_player_effect(fx),
                Who::Npc(_) => {
                    if let Some(i) = self.who_index(target) {
                        self.apply_entity_effect(i, fx);
                    }
                }
            }
        }
        // Hurt: the hero's Hellish Rebuke at the attacker.
        if total > 0 {
            self.hurt_reaction(who, target);
        }
        true
    }

    // ----------------------------------------------------------------------- damage, 0 HP

    /// Damage in a fight: through the target's resistances; the hero and party members fall
    /// at 0 HP (death saves), others die.
    pub(super) fn combat_damage(&mut self, target: Who, amount: i32, t: Option<DamageType>, crit: bool, by: Option<Who>) {
        self.combat_damage_parts(target, &[(amount, t)], crit, by, crate::srd::HitKind::Plain);
    }

    /// [`Self::combat_damage`] of a magic source (a spell): through resistances to nonmagical
    /// attacks.
    pub(super) fn combat_damage_magic(&mut self, target: Who, amount: i32, t: Option<DamageType>, by: Option<Who>) {
        self.combat_damage_parts(target, &[(amount, t)], false, by, crate::srd::HitKind::Magical);
    }

    /// The target's defenses in a fight: its own (the hero's race and items, a stat block's: a party member's with its
    /// class, race and items, a beast's shape's) and its buffs' resistances.
    fn fight_defenses(&self, target: Who) -> crate::srd::Defenses {
        let mut defenses = match target {
            Who::Player => self.player_defenses(),
            _ if self.member_shape(target).is_some() || self.who_index(target).is_some_and(|i| self.loaded.entities[i].companion.is_some()) => self.who_block(target).map(|b| b.defenses()).unwrap_or_default(),
            _ => self.who_index(target).and_then(|i| self.stat_block(&self.loaded.entities[i]).map(|s| s.defenses())).unwrap_or_default(),
        };
        defenses.resistances.extend(self.buff_resistances(target));
        defenses
    }

    /// Whether the player chooses what a hit does that drops `target` to 0 HP: a melee hit by the
    /// fighter whose turn the player plays on a fighter of the other side.
    fn asks_knock_out(&self, who: Who, target: Who, spec: &AttackSpec, parts: &[(i32, Option<DamageType>)]) -> bool {
        let Some(c) = &self.fight else { return false };
        let (Some(me), Some(them)) = (c.fighter(who), c.fighter(target)) else { return false };
        if spec.ranged || spec.spell || c.current().who != who || c.current().ai || me.side != Side::Party || them.side == Side::Party || them.down || them.out {
            return false;
        }
        let Some(i) = self.who_index(target) else { return false };
        // (A beast's shape at 0 HP: the creature is back, not down.)
        if self.loaded.entities[i].shape.is_some() || self.loaded.entities[i].summon.is_some() {
            return false;
        }
        let hp = self.loaded.entities[i].hp;
        let defenses = self.fight_defenses(target);
        let n: i32 = parts.iter().map(|(a, t)| defenses.apply_hit(*a, *t, spec.hit)).sum();
        hp > 0 && n >= hp
    }

    /// The player's answer to Kill / Knock out: the held hit lands.
    pub(super) fn finish_blow(&mut self, knock_out: bool) {
        let Some(b) = self.fight.as_mut().and_then(|c| c.pending_blow.take()) else { return };
        if let Some(c) = &mut self.fight {
            c.knocking = knock_out;
        }
        // (Asked before the swing, which starts now: what the blow does is seen when it lands, `shown.rs`.)
        self.after_blow(b.who, b.target, |g| g.combat_damage_parts(b.target, &b.parts, b.crit, Some(b.who), b.hit));
        if let Some(c) = &mut self.fight {
            c.knocking = false;
        }
    }

    /// Damage of several parts (a dragon's bite: piercing and fire) in a fight: each part
    /// through the target's defenses (`hit`: a magic weapon gets through resistance to
    /// nonmagical attacks), one hit of the sum.
    pub(super) fn combat_damage_parts(&mut self, target: Who, parts: &[(i32, Option<DamageType>)], crit: bool, by: Option<Who>, hit: crate::srd::HitKind) {
        if let Some(by) = by {
            self.time_stop_broken(by, target);
        }
        // (Fire on a troll: no regeneration at the start of its next turn.)
        self.regeneration_hit(target, &parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect::<Vec<_>>());
        if self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.mon.regen_down) {
            return;
        }
        let defenses = self.fight_defenses(target);
        // (The Boon of Irresistible Offense: the attacker's damage of these types ignores resistance.)
        let ignore = by.and_then(|w| self.who_traits(w)).map(|t| t.ignore_resistance).unwrap_or_default();
        let bare = crate::srd::Defenses { resistances: Vec::new(), ..defenses.clone() };
        // (Rage's resistance counts per part: bludgeoning, piercing and slashing only.)
        let mut n: i32 = parts
            .iter()
            .map(|(a, t)| {
                if t.is_some_and(|t| ignore.iter().any(|x| x.eq_ignore_ascii_case(t.id()))) {
                    bare.apply_hit(*a, *t, hit)
                } else {
                    self.rage_halves(target, defenses.apply_hit(*a, *t, hit), *t)
                }
            })
            .sum();
        // Script hook: the damage can change (0 = none).
        if self.hooked("damage") && n > 0 {
            use crate::hooks;
            let attacker = match by {
                Some(Who::Player) => "player".to_string(),
                Some(w) => self.who_name(w),
                None => String::new(),
            };
            let (name, def) = match target {
                Who::Player => ("player".to_string(), String::new()),
                Who::Npc(_) => self.who_index(target).map_or((String::new(), String::new()), |i| (self.loaded.entities[i].name.clone(), self.loaded.entities[i].def.clone())),
            };
            let m = self.hook("damage", hooks::map([("attacker", attacker.into()), ("target", name.into()), ("target_def", def.into()), ("amount", (n as i64).into()), ("crit", crit.into())]));
            n = hooks::int(&m, "amount", n as i64).clamp(0, i32::MAX as i64) as i32;
        }
        // Temporary hit points (rage's resistance was counted per part).
        if !self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.down) {
            n = self.class_absorb(target, n, None);
        }
        let party = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.side == Side::Party);
        let down = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.down);
        let head = (self.who_pos(target), self.ts() * 1.1);
        if down {
            // Damage while down: a failed death save (a crit, two); as much as the maximum HP
            // kills outright.
            if n > 0 && rules::massive_damage(0, n, self.who_max_hp(target)) {
                self.dies_instantly(target);
                return;
            }
            let out = self.fight.as_mut().and_then(|c| c.fighter_mut(target)).map(|f| f.saves.hit(crit));
            if out == Some(DeathOutcome::Dead) {
                self.dies(target);
            }
            return;
        }
        if n <= 0 {
            return;
        }
        // (Asleep from a poison: the hit wakes it.)
        self.wake_poisoned(target);
        let kind = if party { NumberKind::Hurt } else if crit { NumberKind::Crit } else { NumberKind::Hit };
        self.damage_number(head, n, kind);
        self.show(Show::Sound(self.project.config.sfx.hit.clone()));
        match target {
            Who::Player => {
                // (A beast's shape takes it: at 0 HP the hero is back, the rest carries over.)
                let (before, n) = self.shape_takes(self.hp(), n);
                let mut hp = (before - n).max(0);
                if hp == 0 && (self.death_ward(target) || self.relentless(target)) {
                    hp = 1;
                }
                self.world.player_hp = Some(hp);
                self.show(Show::HeroHurt);
                if hp == 0 && rules::massive_damage(before, n, self.player_max_hp()) {
                    self.dies_instantly(target);
                } else if hp == 0 {
                    self.falls(target);
                } else {
                    // (Hurt and sick: a contagion's fit, Cackle Fever's laughter.)
                    let kinds: Vec<Option<DamageType>> = parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
                    self.disease_fit(Who::Player, &kinds);
                }
            }
            Who::Npc(_) => {
                let Some(i) = self.who_index(target) else { return };
                let e = &mut self.loaded.entities[i];
                let before = e.hp;
                e.hp = (e.hp - n).max(0);
                if e.hp == 0 && (self.death_ward(target) || (party && self.relentless(target))) {
                    if let Some(i) = self.who_index(target) {
                        self.loaded.entities[i].hp = 1;
                    }
                }
                let Some(i) = self.who_index(target) else { return };
                self.show(Show::Hurt(target, before));
                let e = &self.loaded.entities[i];
                // (A party member's Wild Shape ends at 0 hit points, its own: it falls as itself.)
                if e.hp == 0 && self.member_shape(target).is_some() {
                    let uid = e.uid;
                    self.revert_member(uid);
                }
                let e = &self.loaded.entities[i];
                // (A character in a beast's shape: itself again, the rest carried over.)
                if e.hp == 0 && e.shape.is_some() {
                    let source = e.shape.as_ref().map(|s| s.source.clone()).unwrap_or_default();
                    self.revert_npc(i, n - before);
                    self.spell_over(&source);
                }
                let e = &self.loaded.entities[i];
                if e.hp == 0 {
                    let max = e.max_hp;
                    let knocking = self.fight.as_ref().is_some_and(|c| c.knocking);
                    // (A summoned creature of the party vanishes at 0 HP, SRD 5.2.1: no death saves.)
                    let summoned = e.summon.is_some();
                    if party && rules::massive_damage(before, n, max) {
                        self.dies_instantly(target);
                    } else if party && summoned {
                        self.dies(target);
                    } else if party {
                        self.falls(target);
                    } else if knocking {
                        self.knocked_out(target);
                    } else if !self.regeneration_falls(target) {
                        self.dies(target);
                    }
                } else {
                    self.hp_dropped(i, before);
                    // (Hurt and sick, a party member as the hero: a contagion's fit.)
                    if party {
                        let kinds: Vec<Option<DamageType>> = parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
                        self.disease_fit(target, &kinds);
                    }
                }
            }
        }
        self.after_damage(target, by);
        // (Warding Bond: the caster takes the same.)
        self.share_bond(target, n);
        // (Concentration: a CON save, the spell ends on a failure.)
        if n > 0 {
            self.concentration_check(target, n);
        }
    }

    /// Healing in a fight: a creature at 0 HP gets up.
    pub(super) fn combat_heal(&mut self, who: Who, amount: i32) {
        if amount <= 0 {
            return;
        }
        // (Chill Touch: no hit points back for now.)
        if conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::NoHealing)) {
            let name = self.who_name(who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("can't regain hit points")));
            return;
        }
        match who {
            Who::Player => {
                let hp = (self.hp() + amount).min(self.player_max_hp());
                self.world.player_hp = Some(hp);
            }
            Who::Npc(_) => {
                if let Some(i) = self.who_index(who) {
                    let e = &mut self.loaded.entities[i];
                    e.hp = (e.hp + amount).min(e.max_hp);
                }
            }
        }
        let down = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.down);
        if down {
            self.revive(who, 0);
        } else if self.fight.is_none() {
            // (Outside a fight, a potion or a healing spell: a member lying stable gets up, and its HP is saved.)
            if let Some(i) = self.who_index(who) {
                self.companion_healed(i);
            }
        }
    }

    /// The hero or a party member drops to 0 HP: unconscious, death saves from its next turn.
    fn falls(&mut self, who: Who) {
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &ConditionSpec::new(Condition::Unconscious, 0.0));
        }
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.down = true;
                f.saves = DeathSaves::default();
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("falls unconscious")));
        }
        self.check_over();
    }

    /// Back up from 0 HP (healed, a natural 20, the fight's end): at least `hp` HP.
    pub(super) fn revive(&mut self, who: Who, hp: i32) {
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::remove(l, Condition::Unconscious);
        }
        match who {
            Who::Player => {
                let now = self.hp().max(hp);
                self.world.player_hp = Some(now);
            }
            Who::Npc(_) => {
                if let Some(i) = self.who_index(who) {
                    let e = &mut self.loaded.entities[i];
                    e.hp = e.hp.max(hp);
                }
            }
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.down = false;
            f.saves = DeathSaves::default();
        }
    }

    /// Out of the fight for good: characters are defeated (loot, Defeat triggers, XP); the hero
    /// dies (game over), a party member dies.
    pub(in crate::runtime) fn dies(&mut self, who: Who) {
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.out = true;
                f.down = false;
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("dies")));
        }
        match who {
            Who::Player => {
                self.world.player_hp = Some(0);
                self.fight = None;
                self.player_defeated();
            }
            Who::Npc(_) => {
                if let Some(i) = self.who_index(who) {
                    self.loaded.entities[i].hp = 0;
                    // (A summoned creature vanishes.)
                    if self.loaded.entities[i].summon.is_some() {
                        self.unsummon(i);
                        self.check_over();
                        return;
                    }
                    if self.loaded.entities[i].companion.is_some() {
                        // (A party member dies by the rules: its body lies where it fell, `dead_members.rs`.)
                        self.member_dies(i, true);
                    } else {
                        self.defeat(i);
                    }
                }
                self.check_over();
            }
        }
    }

    /// Massive damage: dead at once, no death saves ("dies instantly").
    fn dies_instantly(&mut self, who: Who) {
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("massive damage")));
        self.dies(who);
    }

    /// A foe the player chose to knock out: out of the fight, unconscious on 1 HP (SRD 5.2.1); it counts
    /// as defeated (experience, loot, *Defeat* triggers) but lies where it fell until the hero
    /// leaves the map (saved as defeated), and `knocked_out` remembers it.
    fn knocked_out(&mut self, who: Who) {
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.out = true;
                f.down = false;
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("is knocked out")));
        }
        if let Some(i) = self.who_index(who) {
            self.knock_out_entity(i);
        }
        self.check_over();
    }

    /// The hit points `who` has at most.
    pub(super) fn who_max_hp(&self, who: Who) -> i32 {
        match who {
            Who::Player => self.player_max_hp(),
            _ => self.who_index(who).map_or(0, |i| self.loaded.entities[i].max_hp),
        }
    }

    /// The current fighter is down: a death saving throw (into the roll log).
    fn death_save(&mut self, who: Who) {
        // (Beacon of Hope: advantage.)
        let hope = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Hope));
        let roll = || if hope { crate::srd::dice::die(20).max(crate::srd::dice::die(20)) } else { crate::srd::dice::die(20) };
        // (Exhaustion: 2 less a level, SRD 5.2.1.)
        let pen = conditions::d20_penalty(self.who_conditions(who));
        let name = self.who_name(who);
        if self.fight.as_ref().and_then(|c| c.fighter(who)).is_none_or(|f| f.saves.stable) {
            return;
        }
        let record = |label: String, d: u32| crate::srd::RollRecord { label, id: "death-save".into(), dice: format!("d20 ({d})"), modifier: -pen as i64, total: d as i64 - pen as i64, dc: 10, success: Some(rules::death_save_succeeds(d, pen)), natural: if d == 20 || d == 1 { d as u8 } else { 0 }, mode: if hope { Mode::Advantage } else { Mode::Normal } };
        let mut label = format!("{name}: {}", crate::lang::tr_ui("death save"));
        let mut d = roll();
        // (Heroic Inspiration: the hero's (a party member's) failed death save is rolled again; the failure stays in the log.)
        if !rules::death_save_succeeds(d, pen) && self.holds_inspiration(who) && self.spend_heroic(who) {
            self.world.log_roll(record(label.clone(), d));
            if let Some(c) = &mut self.fight {
                c.log(format!("{name}: {}", crate::lang::tr_ui("heroic inspiration")));
            }
            d = roll();
            label = format!("{label} ({})", crate::state::HEROIC_REROLL);
        }
        let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) else { return };
        let out = f.saves.roll(d, pen);
        let (s, fl) = (f.saves.successes, f.saves.failures);
        self.world.log_roll(record(label, d));
        if let Some(c) = &mut self.fight {
            c.log(format!("{name}: {} {d} ({s}/{fl})", crate::lang::tr_ui("death save")));
        }
        match out {
            DeathOutcome::Up => self.revive(who, 1),
            DeathOutcome::Dead => self.dies(who),
            DeathOutcome::Stable => {
                if let Some(c) = &mut self.fight {
                    c.log(format!("{name} {}", crate::lang::tr_ui("is stable")));
                }
                self.check_over();
            }
            DeathOutcome::Going => {}
        }
    }

    // -------------------------------------------------------------------------- status

    /// `combat=off`, or `round:R:who:moved/speed:A|B[order …]{name:hp/max …}`: the round, whose
    /// turn, its movement and what of the action (A) and bonus action (B) is left.
    pub(super) fn combat_status(&self) -> String {
        let Some(c) = &self.fight else { return "off".into() };
        let f = c.current();
        let order: Vec<String> = c
            .order
            .iter()
            .map(|f| {
                let (hp, max) = self.who_hp(f.who);
                let mark = if f.out { "x" } else if f.down { "!" } else { "" };
                let side = if f.side == Side::Party { "+" } else { "-" };
                // (~ surprised, ^attack / ^SPELL readied, >NAME grappling.)
                let mut more = String::new();
                if f.surprised && c.round == 1 {
                    more.push('~');
                }
                if f.readied {
                    more.push_str("^attack");
                }
                if let Some((s, _)) = &f.readied_spell {
                    more.push_str(&format!("^{s}"));
                }
                if let Some(g) = f.grappling {
                    more.push_str(&format!(">{}", self.who_key(g)));
                }
                let n = self.space_n(f.who);
                if n > 1 {
                    more.push_str(&format!("[{n}x{n}]"));
                }
                if self.squeezed(f.who) {
                    more.push_str("#squeezed");
                }
                // (Time Stop: the turns in a row it has left, `*stop2`.)
                if let Some((_, n)) = c.stopped.filter(|s| s.0 == f.who) {
                    more.push_str(&format!("*stop{n}"));
                }
                // (A casting monster's slots left: `$1:2,2:1`.)
                if let Some(left) = self.monster_slots_left(f.who) {
                    more.push_str(&format!("${left}"));
                }
                format!("{side}{}{mark}{more}:{hp}/{max}", self.who_key(f.who))
            })
            .collect();
        let aim = match &c.aim {
            Aim::Move => String::new(),
            Aim::Attack => ":aim=attack".into(),
            Aim::OffHand => ":aim=offhand".into(),
            Aim::Help => ":aim=help".into(),
            Aim::Grapple => ":aim=grapple".into(),
            Aim::Shove => ":aim=shove".into(),
            Aim::Cast(s, slot) => format!(":aim=cast:{s}@{slot}"),
            Aim::Feature(s) => format!(":aim=class:{s}"),
        } + c.menu.as_ref().map_or(String::new(), |m| format!(":menu={}:{}/{}", m.kind.id(), m.sel, m.rows.len())).as_str();
        format!(
            "{}:{}:{}/{}:{}{}{}{aim}@{},{}[{}]",
            c.round,
            self.who_key(f.who),
            c.turn.moved,
            c.turn.speed,
            if c.turn.action { "-" } else { "A" },
            if c.turn.bonus { "-" } else { "B" },
            if f.ai { ":ai" } else { "" },
            c.cursor.0,
            c.cursor.1,
            order.join(" ")
        )
    }

    /// `death_saves=` the downed party members: `name:successes/failures[:stable]`.
    pub(super) fn death_saves_status(&self) -> Vec<String> {
        let Some(c) = &self.fight else { return Vec::new() };
        c.order.iter().filter(|f| f.down).map(|f| format!("{}:{}/{}{}", self.who_key(f.who), f.saves.successes, f.saves.failures, if f.saves.stable { ":stable" } else { "" })).collect()
    }

    /// Autoplay `turn …`: plays the current turn from a script (`move X Y`, `attack NAME`,
    /// `action dash|disengage|dodge|hide|ready|search`, `help|grapple NAME`, `offhand NAME [throw|strike]`,
    /// `shove NAME prone|push`, `cast SPELL [NAME | X Y] [slot N]`, `aim SPELL [slot N] [X Y]`, `class ACT [NAME]`, `use ITEM`, `give NAME` (a healing potion to an ally at 0 HP), `end`, `log [N]`, `ai NAME on|off` (`ai player on`: the hero's turns too),
    /// `fast [on|off]`, `start`). Returns what happened (or why not).
    pub fn turn_command(&mut self, line: &str) -> String {
        let a: Vec<&str> = line.split_whitespace().collect();
        let arg = |k: usize| a.get(k).copied().unwrap_or("");
        match arg(0) {
            "start" => return if self.start_combat(false, false) { "fight".into() } else { "no fight".into() },
            "fast" => {
                let on = arg(1) != "off";
                self.fight_fast = on;
                if let Some(c) = &mut self.fight {
                    c.fast = on;
                }
                // (What waits for an attack's blow, now.)
                if on {
                    self.show_all_now();
                }
                return format!("fast={on}");
            }
            // Arms the Heroic Inspiration of the hero (of the party member whose turn the player plays) as the class window's
            // row does (also outside fights).
            "inspire" => return self.arm_inspiration(self.acting()).map_or_else(|e| e.to_string(), |_| "ok".into()),
            "ai" if arg(1) == "player" => {
                self.hero_ai = arg(2) != "off";
                let on = self.hero_ai;
                if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(Who::Player)) {
                    f.ai = on;
                }
                return "ok".into();
            }
            "ai" => {
                let Some(i) = self.loaded.entities.iter().position(|e| e.companion.is_some() && (e.name.eq_ignore_ascii_case(arg(1)) || e.def == arg(1))) else { return format!("no companion {}", arg(1)) };
                self.set_companion_ai(i, arg(2) != "off");
                return "ok".into();
            }
            _ => {}
        }
        // The attacks of the hero (or of the party member whose turn the player plays) as a fight would roll them (also
        // outside fights): name, bonus, dice, melee reach or ranged range/long in tiles, finesse, disadvantage, the
        // weapon's mastery when it can use it (`:mastery=topple`).
        if arg(0) == "specs" {
            let me = self.acting();
            // (The left hand's bonus attacks too, marked `:offhand`.)
            return self
                .attack_specs(me)
                .iter()
                .chain(&self.offhand_specs(me))
                .map(|s| {
                    let how = if s.ranged { format!("ranged{}/{}", s.range, s.long) } else { format!("melee{}", s.reach) };
                    let mastery = s.mastery.map_or(String::new(), |m| format!(":mastery={}", m.id()));
                    format!("{}:{:+}:{}:{how}{}{}{}{mastery}", s.name, s.bonus, s.dice, if s.finesse { ":finesse" } else { "" }, if s.disadvantage { ":dis" } else { "" }, if s.offhand { ":offhand" } else { "" })
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
        if self.fight.is_none() {
            return "no fight".into();
        }
        // The fight log's last lines (newest last).
        if arg(0) == "log" {
            let Some(c) = self.fight.as_ref() else { return "no fight".into() };
            let n: usize = arg(1).parse().unwrap_or(8);
            return c.log[c.log.len().saturating_sub(n)..].join(" | ");
        }
        // (The Reaction window is read and answered on any fighter's turn.)
        if arg(0) == "menu" && self.fight_menu_open() && !self.players_turn() {
            return self.fight_menu_status();
        }
        if arg(0) == "pick" && self.fight_menu_open() && !self.players_turn() {
            return match arg(1).parse::<usize>() {
                Ok(k) => self.pick_fight_menu_row(k).map_or_else(|e| e.to_string(), |_| "ok".into()),
                Err(_) => "pick K".into(),
            };
        }
        if !self.players_turn() {
            return "not the player's turn".into();
        }
        self.refresh_reach();
        let target = |g: &Game, k: usize| g.who_by_key(arg(k)).ok_or_else(|| format!("no fighter {}", arg(k)));
        let done = |r: Result<(), &'static str>| match r {
            Ok(()) => "ok".to_string(),
            Err(e) => e.to_string(),
        };
        match arg(0) {
            "move" => {
                let t = (arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1));
                let Some(c) = self.fight.as_ref() else { return "no fight".into() };
                if !c.reach.contains_key(&t) || self.who_at(t).is_some() {
                    return "Too far".into();
                }
                let here = self.who_tile(c.current().who);
                let path = Self::path_to(&c.reach, here, t);
                self.walk(path);
                if self.chasm_menu_open() { "jump offered".into() } else { "ok".into() }
            }
            // `attack NAME` strikes (walking up first); `attack NAME throw` throws the weapon
            // (Attack › Throw), `attack NAME strike` as Attack › Strike. NAME may be words (a name shown: "Goblin Archer").
            "attack" => {
                let mode = a.last().copied().filter(|m| a.len() > 2 && matches!(*m, "throw" | "strike")).unwrap_or("");
                let name = a[1.min(a.len())..a.len() - usize::from(!mode.is_empty())].join(" ");
                match self.who_by_key(&name).ok_or_else(|| format!("no fighter {name}")) {
                    Ok(t) => {
                        let tile = self.who_tile(t);
                        let Some(c) = self.fight.as_mut() else { return "no fight".into() };
                        c.menu = None;
                        c.cursor = tile;
                        match mode {
                            "throw" | "strike" => {
                                c.aim = Aim::Attack;
                                c.attack_mode = Some(mode == "throw");
                                done(self.act_on(&Aim::Attack, t))
                            }
                            _ => {
                                c.aim = Aim::Move;
                                // Too far to walk up and strike this turn (an archer keeping its
                                // distance): as near as the turn's movement goes, as a player clicks a
                                // tile on the way; the attack is next turn's.
                                if let Some(path) = self.closer_to(t) {
                                    self.walk(path);
                                    return "closer".into();
                                }
                                self.confirm_cursor();
                                "ok".into()
                            }
                        }
                    }
                    Err(e) => e,
                }
            }
            // The choice window: `menu` lists its rows, `pick K` picks row K.
            "menu" => self.fight_menu_status(),
            "pick" => match arg(1).parse::<usize>() {
                Ok(k) => done(self.pick_fight_menu_row(k)),
                Err(_) => "pick K".into(),
            },
            "action" | "end" => {
                let id = if arg(0) == "end" { "end" } else { arg(1) };
                match TurnAct::parse(id) {
                    Some(act) => done(self.take_act(act)),
                    None => format!("no action {id}"),
                }
            }
            // `release`: the current fighter lets go of the creature it grapples.
            "release" => {
                let Some(who) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                if self.fight.as_ref().is_some_and(|c| c.current().grappling.is_none()) {
                    return "not grappling".into();
                }
                self.release_grapple(who);
                "ok".into()
            }
            // `give NAME`: the current fighter gives a healing potion it carries to NAME, an ally at 0 HP next to it.
            "give" => match target(self, 1) {
                Ok(t) => {
                    let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                    done(self.give_potion(me, t))
                }
                Err(e) => e,
            },
            "help" | "grapple" | "offhand" | "shove" => match target(self, 1) {
                Ok(t) => {
                    let aim = match arg(0) {
                        "help" => Aim::Help,
                        "grapple" => Aim::Grapple,
                        "offhand" => Aim::OffHand,
                        _ => Aim::Shove,
                    };
                    if let Some(c) = &mut self.fight {
                        c.shove_push = arg(2) == "push";
                        // (`offhand NAME throw|strike`: the left hand's weapon thrown or struck with.)
                        c.attack_mode = match arg(2) {
                            "throw" => Some(true),
                            "strike" => Some(false),
                            _ => None,
                        };
                    }
                    done(self.act_on(&aim, t))
                }
                Err(e) => e,
            },
            "aim" => {
                // `aim SPELL [slot N] [X Y]`: the spell aimed, the cursor on the tile (screenshots).
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                let level = self.project.db.spell(arg(1)).map_or(1, |d| d.level);
                let mut words: Vec<&str> = a[2..].to_vec();
                let mut slot = None;
                if let Some(k) = words.iter().position(|w| *w == "slot") {
                    slot = words.get(k + 1).and_then(|n| n.parse::<u32>().ok());
                    words.drain(k..(k + 2).min(words.len()));
                }
                let slot = slot.unwrap_or_else(|| if level == 0 { 0 } else { self.lowest_slot(me, level).unwrap_or(level) });
                self.aim_spell(arg(1), slot);
                if let ([x, y], Some(c)) = (words.as_slice(), self.fight.as_mut()) {
                    c.cursor = (x.parse().unwrap_or(c.cursor.0), y.parse().unwrap_or(c.cursor.1));
                }
                "ok".into()
            }
            "cast" => {
                // `cast SPELL [NAME | X Y] [slot N] [mode M]`: at a fighter, a tile, or the cursor's aim; a spell with
                // modes in mode M (its name or number, `SpellPart::Mode`; else the first).
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                let mut words: Vec<&str> = a[2..].to_vec();
                if let Some(k) = words.iter().position(|w| *w == "mode") {
                    let m = words.get(k + 1).copied().unwrap_or("");
                    words.drain(k..(k + 2).min(words.len()));
                    let modes: Vec<String> = self.project.db.spell(arg(1)).map_or(Vec::new(), |d| d.modes().iter().map(|x| x.to_ascii_lowercase()).collect());
                    let Some(n) = m.parse::<usize>().ok().filter(|n| *n < modes.len()).or_else(|| modes.iter().position(|x| x.replace(' ', "_") == m.to_ascii_lowercase())) else { return format!("no mode {m}") };
                    self.cast_mode = n;
                }
                let (rest, slot) = match words.iter().position(|w| *w == "slot") {
                    Some(k) => (words[..k].to_vec(), words.get(k + 1).and_then(|n| n.parse::<u32>().ok())),
                    None => (words.clone(), None),
                };
                let id = arg(1);
                let level = self.project.db.spell(id).map_or(1, |d| d.level);
                let slot = slot.unwrap_or_else(|| if level == 0 { 0 } else { self.lowest_slot(me, level).unwrap_or(level) });
                let at = match rest.as_slice() {
                    [] => {
                        self.aim_spell(id, slot);
                        let Some(cur) = self.fight.as_ref().map(|c| c.cursor) else { return "no fight".into() };
                        if self.project.db.spell(id).is_some_and(|d| d.area.is_some() || d.range == crate::skills::SpellRange::Caster) { CastAt::Tile(cur) } else { CastAt::On(self.who_at(cur).unwrap_or(me)) }
                    }
                    [x, y] if x.parse::<i32>().is_ok() => CastAt::Tile((x.parse().unwrap_or(0), y.parse().unwrap_or(0))),
                    [name] => match self.who_by_key(name) {
                        Some(w) => CastAt::On(w),
                        None => return format!("no fighter {name}"),
                    },
                    _ => return "cast SPELL [NAME | X Y] [slot N]".into(),
                };
                // (A wand's spell picked in the Cast window: from the wand. A scroll read (`use ITEM`): its spell at its
                // own level, no slot, the scroll used up.)
                let scroll = self.fight.as_ref().is_some_and(|c| c.scroll.as_deref() == Some(id));
                let slot = if scroll { level } else { slot };
                let r = self.cast_item_spell(id, at).unwrap_or_else(|| self.cast_spell_in_fight(id, slot, at, scroll));
                if scroll && r.is_ok() {
                    self.use_up_scroll(me, id);
                }
                if let Some(c) = &mut self.fight {
                    c.aim = Aim::Move;
                }
                done(r)
            }
            "class" => {
                // A class action: on the named fighter or at tile X Y, else the nearest fitting one, else itself.
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                if let (Ok(x), Ok(y)) = (arg(2).parse::<i32>(), arg(3).parse::<i32>()) {
                    let t = self.who_at((x, y)).unwrap_or(me);
                    return done(self.use_class_act_at(arg(1), t, Some((x, y))));
                }
                let t = if arg(2).is_empty() { self.class_act_default_target(arg(1)).unwrap_or(me) } else { match target(self, 2) { Ok(t) => t, Err(e) => return e } };
                done(self.use_class_act(arg(1), t))
            }
            // `use ITEM`: the hero's from the inventory, a party member's on its turn from its own bag.
            "use" => {
                if let Some(uid) = self.played_member() {
                    return done(self.member_use_item(Who::Npc(uid), arg(1)));
                }
                if self.world.item_count(arg(1)) == 0 {
                    return format!("no {}", arg(1));
                }
                self.use_item_by_id(arg(1));
                "ok".into()
            }
            other => format!("unknown turn command {other}"),
        }
    }

    /// A character fighting under uid `old` goes on under uid `new` (it joined the party in the fight: a
    /// companion's uid): its place in the order, who it grapples or is grappled by, its key; on the party's side.
    pub(in crate::runtime) fn rename_fighter(&mut self, old: u32, new: u32) {
        if old == new || self.fight.is_none() {
            return;
        }
        let key = self.who_key(Who::Npc(new));
        let ai = self.loaded.entities.iter().find(|e| e.uid == new).and_then(|e| e.companion.as_ref()).is_none_or(|l| l.ai);
        // (Not fighting yet: it joins the fight, its initiative rolled, at the end of the round; however far, as
        // every party member does, 0.44.)
        let fighting = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.who == Who::Npc(old)));
        if !fighting {
            let Some(i) = self.who_index(Who::Npc(new)) else { return };
            let ts = self.ts();
            let who = Who::Npc(new);
            let dex = self.who_dex(who);
            let init = initiative_roll(initiative_dice(crate::srd::Mode::Normal), crate::srd::Mode::Normal, self.who_initiative(who), conditions::rules(self.who_conditions(who)).d20_penalty);
            let name = self.who_name(who);
            let e = &mut self.loaded.entities[i];
            e.body.move_target = None;
            e.body.moving = false;
            e.body.pos = feet_spot(feet_tile(e.body.pos, ts), ts);
            self.occupy(i);
            if let Some(c) = &mut self.fight {
                c.order.push(Fighter { key, init, dex, ..new_fighter(who, Side::Party, ai) });
                c.log(format!("{name} {} ({init})", crate::lang::tr_ui("joins the fight")));
            }
            return;
        }
        let Some(c) = self.fight.as_mut() else { return };
        for f in &mut c.order {
            if f.who == Who::Npc(old) {
                f.who = Who::Npc(new);
                f.key = key.clone();
                f.side = Side::Party;
                f.ai = ai;
            }
            if f.grappling == Some(Who::Npc(old)) {
                f.grappling = Some(Who::Npc(new));
            }
        }
        for w in c.helped.iter_mut() {
            if *w == Who::Npc(old) {
                *w = Who::Npc(new);
            }
        }
    }

    /// Who plays fighter `uid`'s turns (a party member's AI toggle).
    pub(super) fn set_fighter_ai(&mut self, uid: u32, on: bool) {
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(Who::Npc(uid))) {
            f.ai = on;
        }
    }

    /// Autoplay `waitturn`: a fight is on and it is the hero's turn, nothing moving on screen,
    /// no finishing blow waiting, nothing of an attack still to be shown (`shown.rs`) and the hero not standing up.
    pub fn heros_turn(&self) -> bool {
        self.party_turn() && self.fight.as_ref().is_some_and(|c| c.current().who == Who::Player) && self.loaded.entities.hero.rise.is_none()
    }

    /// Autoplay `answer`: a dialog box (a line or a choice) is open.
    pub fn dialog_showing(&self) -> bool {
        self.ui.dialog_open()
    }

    /// Autoplay `waitpeace`: no fight is on (none began, or the last one ended), or the game is over.
    pub fn no_fight(&self) -> bool {
        self.fight.is_none() || self.game_over.is_some()
    }

    /// Autoplay `waitparty`: as [`Self::heros_turn`] for any turn the player plays, the hero's or a party member's
    /// (`combat=` says whose).
    pub fn party_turn(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| c.current().side == Side::Party && !c.current().ai && c.walking.is_empty() && !c.over && !c.turn.save_due && c.pending_blow.is_none() && c.pending_react.is_none() && !self.runner.busy()) && self.shown_left() <= 0.0
    }

    /// Who as an [`ActiveCondition::by`](crate::srd::ActiveCondition) tag: `player` or the uid.
    pub(super) fn who_tag(&self, who: Who) -> String {
        match who {
            Who::Player => "player".into(),
            Who::Npc(uid) => uid.to_string(),
        }
    }

    /// The fighter a [`Self::who_tag`] names (None = unknown, not on the map).
    pub(super) fn who_of_tag(&self, tag: &str) -> Option<Who> {
        match tag {
            "" => None,
            "player" => Some(Who::Player),
            t => t.parse::<u32>().ok().map(Who::Npc).filter(|w| self.who_index(*w).is_some()),
        }
    }

    /// The name scripts and status use: "player", a character's name, else its definition id.
    pub(super) fn who_key(&self, who: Who) -> String {
        match who {
            Who::Player => "player".into(),
            Who::Npc(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map(|e| if e.name.is_empty() { e.def.clone() } else { e.name.clone() }).or_else(|| self.fight.as_ref()?.fighter(who).map(|f| f.key.clone())).unwrap_or_else(|| "?".into()),
        }
    }

    /// The path the current fighter walks toward `target` when no tile in this turn's reach lets
    /// it attack: to the reachable tile with the shortest walk on to it (round trees, walls and
    /// fences, as the computer's characters go; the cheapest of those), only when that is nearer
    /// than where it stands and its action is still free. `None`: it can attack now, or walking
    /// up first does it, or nothing is nearer.
    fn closer_to(&self, target: Who) -> Option<Vec<TilePos>> {
        let c = self.fight.as_ref()?;
        let me = c.current().who;
        if self.act_ready(TurnAct::Attack).is_err() || c.fighter(target).is_none_or(|f| f.side == c.current().side) {
            return None;
        }
        if self.attack_specs(me).iter().filter(|s| !s.thrown).any(|s| self.can_attack(me, target, s).is_ok()) || self.attack_spot(me, target, &c.reach).is_some() {
            return None;
        }
        // (One at the bottom of a chasm and one above: no walk brings a strike.)
        if self.chasm_apart(me, target) {
            return None;
        }
        let field = self.walk_distances(&self.who_space(target), 64, self.who_flies(me));
        let way = |p: TilePos| field.get(&p).copied().unwrap_or(i32::MAX);
        let here = self.who_tile(me);
        let (goal, _) = c.reach.iter().filter(|(p, _)| self.who_at(**p).is_none()).map(|(p, (cost, _))| (*p, (way(*p), *cost))).min_by_key(|(p, k)| (*k, *p))?;
        (way(goal) < way(here)).then(|| Self::path_to(&c.reach, here, goal)).filter(|p| !p.is_empty())
    }

    /// A combatant by the name `status` gives it ("player", a name, a definition id; `nearest`:
    /// the nearest foe of whose turn it is still standing).
    pub(super) fn who_by_key(&self, key: &str) -> Option<Who> {
        let c = self.fight.as_ref()?;
        // (Several of that name: the one nearest to whose turn it is.)
        let here = self.who_tile(c.current().who);
        if key.eq_ignore_ascii_case("nearest") {
            let side = c.current().side;
            return c.order.iter().filter(|f| !f.out && !f.down && f.side != side).map(|f| f.who).min_by_key(|w| {
                let t = self.who_tile(*w);
                t.0.abs_diff(here.0).max(t.1.abs_diff(here.1))
            });
        }
        let nearest = |matches: &dyn Fn(Who) -> bool| {
            c.order.iter().filter(|f| !f.out).map(|f| f.who).filter(|w| matches(*w)).min_by_key(|w| {
                let t = self.who_tile(*w);
                t.0.abs_diff(here.0).max(t.1.abs_diff(here.1))
            })
        };
        // Its name in `combat=` first; else the name shown (a definition's, "Goblin Archer") or its definition's id.
        nearest(&|w| self.who_key(w).eq_ignore_ascii_case(key)).or_else(|| {
            nearest(&|w| match w {
                Who::Player => !key.is_empty() && self.world.player_name.eq_ignore_ascii_case(key),
                Who::Npc(uid) => self.who_name(w).eq_ignore_ascii_case(key) || self.loaded.entities.iter().any(|e| e.uid == uid && e.def == key),
            })
        })
    }
}

/// The first dice of an expression ("1d8+3" -> (1, 8)).
fn first_dice(expr: &str) -> Option<(u32, u32)> {
    let t = expr.trim();
    let end = t.find(['+', '-']).unwrap_or(t.len());
    let (n, sides) = t[..end].split_once('d')?;
    Some((if n.is_empty() { 1 } else { n.parse().ok()? }, sides.parse().ok()?))
}

/// Rolls damage dice ("2d6+3"), at least 1; `low_as_three`: a die showing 1 or 2 counts as a 3
/// (Great Weapon Fighting, SRD 5.2.1).
pub(super) fn roll_damage(expr: &str, low_as_three: bool) -> i32 {
    if low_as_three {
        if let Some((n, sides)) = first_dice(expr) {
            let rest: i32 = expr.trim().find(['+', '-']).map_or(0, |k| expr.trim()[k..].replace('+', "").trim().parse().unwrap_or(0));
            let total: i32 = (0..n).map(|_| low_as_three_die(crate::srd::dice::die(sides) as i32)).sum();
            return (total + rest).max(1);
        }
    }
    crate::srd::Expr::parse(expr).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(1)).unwrap_or(1) as i32
}

/// A damage die with Great Weapon Fighting: a 1 or 2 counts as a 3.
fn low_as_three_die(d: i32) -> i32 {
    if d <= 2 {
        3
    } else {
        d
    }
}

/// A fighter as it enters a fight: no initiative yet, nothing spent, standing.
pub(super) fn new_fighter(who: Who, side: Side, ai: bool) -> Fighter {
    Fighter { who, key: String::new(), side, init: 0, dex: 0, surprised: false, ai, saves: DeathSaves::default(), down: false, out: false, dodging: false, hidden: false, hide_total: 0, reacted: false, readied: false, readied_spell: None, grappling: None, fx: Default::default(), thrown: Vec::new(), mon: Default::default() }
}

/// A diagonal step is allowed unless both corner tiles beside it are walls (creatures never
/// block a corner). SRD 5.2.1 (*Playing on a Grid*, Corners) forbids crossing the corner of a wall
/// at all; the game allows it on purpose (thin walls drawn between tiles, the isometric view: the
/// manual's list of deliberate differences), but two walls touching at a corner can't be squeezed
/// through.
pub(super) fn diagonal_ok(corner_a_wall: bool, corner_b_wall: bool) -> bool {
    !(corner_a_wall && corner_b_wall)
}

/// Steps from each tile to the nearest of `goals` (8 directions, diagonals by [`diagonal_ok`]),
/// over tiles `closed` doesn't close, out to `limit` steps. The goals themselves may be closed
/// (a foe's tile).
pub(super) fn distance_field(goals: &[TilePos], limit: i32, closed: impl Fn(TilePos) -> bool) -> std::collections::HashMap<TilePos, i32> {
    let mut dist: std::collections::HashMap<TilePos, i32> = goals.iter().map(|g| (*g, 0)).collect();
    let mut queue: std::collections::VecDeque<TilePos> = goals.iter().copied().collect();
    while let Some(t) = queue.pop_front() {
        let d = dist[&t];
        if d >= limit {
            continue;
        }
        for s in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let n = (t.0 + s.0, t.1 + s.1);
            if dist.contains_key(&n) || closed(n) {
                continue;
            }
            if s.0 != 0 && s.1 != 0 && !diagonal_ok(closed((t.0 + s.0, t.1)), closed((t.0, t.1 + s.1))) {
                continue;
            }
            dist.insert(n, d + 1);
            queue.push_back(n);
        }
    }
    dist
}

/// Whether a grappled attacker has disadvantage against the target tagged `target` (SRD 5.2.1, *Grappled*): against
/// anyone but its grappler (`by`; unknown = no one).
pub(super) fn grappled_disadvantage(by: &str, target: &str) -> bool {
    !by.is_empty() && by != target
}

/// The d20s of an initiative roll: a second one only with advantage or disadvantage.
fn initiative_dice(mode: crate::srd::Mode) -> (i32, i32) {
    let first = crate::srd::dice::die(20) as i32;
    (first, if mode == crate::srd::Mode::Normal { first } else { crate::srd::dice::die(20) as i32 })
}

/// An initiative roll (SRD 5.2.1, *Initiative*: a Dexterity check): the two d20s `dice` (the second counts only with
/// advantage or disadvantage), the DEX modifier, what exhaustion takes off.
pub(super) fn initiative_roll(dice: (i32, i32), mode: crate::srd::Mode, dex: i32, penalty: i32) -> i32 {
    let d = match mode {
        crate::srd::Mode::Normal => dice.0,
        crate::srd::Mode::Advantage => dice.0.max(dice.1),
        crate::srd::Mode::Disadvantage => dice.0.min(dice.1),
    };
    d + dex - penalty
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    #[test]
    fn a_grappled_attacker_has_disadvantage_against_others() {
        assert!(!grappled_disadvantage("12", "12"), "the grappler");
        assert!(grappled_disadvantage("12", "player"), "anyone else");
        assert!(!grappled_disadvantage("", "player"), "an unknown grappler");
    }

    #[test]
    fn initiative_rolls_by_the_srd_521() {
        use crate::srd::Mode;
        assert_eq!(initiative_roll((15, 4), Mode::Normal, 2, 0), 17);
        assert_eq!(initiative_roll((15, 4), Mode::Disadvantage, 2, 0), 6, "surprised or incapacitated");
        assert_eq!(initiative_roll((4, 15), Mode::Advantage, 2, 0), 17, "invisible or hidden");
        assert_eq!(initiative_roll((15, 4), Mode::Normal, 2, 4), 13, "exhaustion 2");
    }

    #[test]
    fn a_path_leads_through_an_allys_tile() {
        // Start (0,0); an ally on (1,0) is passed on the way to (2,0), which may be ended on.
        let tiles = [((0, 0), (0, (0, 0))), ((2, 0), (10, (1, 0)))].into_iter().collect();
        let passed = [((1, 0), (5, (0, 0)))].into_iter().collect();
        let reach = Reach { tiles, passed };
        assert!(!reach.contains_key(&(1, 0)), "an ally's tile isn't a place to stop");
        assert_eq!(Game::path_to(&reach, (0, 0), (2, 0)), vec![(1, 0), (2, 0)]);
    }

    #[test]
    fn diagonals_are_blocked_only_between_two_walls() {
        assert!(diagonal_ok(false, false) && diagonal_ok(true, false) && diagonal_ok(false, true));
        assert!(!diagonal_ok(true, true));
    }

    #[test]
    fn the_distance_field_walks_round_a_wall() {
        // A wall from (2,-3) to (2,3) between the goal (0,0) and (4,0): the way round it is longer
        // than the straight line.
        let wall = |t: TilePos| t.0 == 2 && (-3..=3).contains(&t.1);
        let d = distance_field(&[(0, 0)], 40, wall);
        assert_eq!(d.get(&(1, 0)), Some(&1));
        assert!(!d.contains_key(&(2, 0)), "a wall tile has no distance");
        assert_eq!(d.get(&(4, 0)), Some(&8), "round the end of the wall: 4 up, 4 down");
        assert_eq!(distance_field(&[(0, 0)], 3, wall).get(&(4, 0)), None, "beyond the limit");
    }
}
