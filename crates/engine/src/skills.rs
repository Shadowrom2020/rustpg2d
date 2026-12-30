//! Magic: spell definitions (`defs/spells.ron`), the SRD's spells (5.1 since 0.30, 5.2.1 since 0.42): a spell's level,
//! casting time, range, area, components, duration, concentration, the classes that have it and
//! its mechanics as [`SpellPart`]s (attack or save, damage, healing, conditions, buffs…); the
//! runtime casts them with spell slots (`runtime/spells.rs`). (The skill tree that lived here
//! until 0.27 became the SRD's skills and proficiencies.)

use serde::{Deserialize, Serialize};

use crate::defs::TextureRef;

/// Project settings for magic (`project.ron` `skills`; what older versions wrote there besides
/// `magic` (the skill tree's `enabled` and `start_points`, the mana of 0.29 and older:
/// `max_mana`, `mana_regen`) is skipped when it is read).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct SkillSettings {
    /// Magic: spells learned from items and scrolls (the Spells page of the character window,
    /// for a hero without a spellcasting class too).
    pub magic: bool,
}

impl SkillSettings {
    pub fn magic_on(&self) -> bool {
        self.magic
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SpellDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is
    /// `icons/spells/<id>.png`). Empty: a plain stand-in is shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The SRD spell level: 0 = a cantrip, 1-9 (until 0.29 the skill tree's level, unused).
    #[serde(default)]
    pub level: u32,
    /// The school (`evocation`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub school: String,
    #[serde(default)]
    pub casting: SpellCast,
    #[serde(default)]
    pub range: SpellRange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// "V, S, M" and the material ("a tiny ball of bat guano and sulfur").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub components: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub material: String,
    #[serde(default)]
    pub ritual: bool,
    #[serde(default)]
    pub concentration: bool,
    /// How long its effects last in rounds of 6 seconds (0 = instantaneous), and as the SRD
    /// says it ("Up to 1 minute").
    #[serde(default)]
    pub duration_rounds: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub duration: String,
    /// The classes whose spell list has it (`wizard`, `cleric`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// What it does (empty with `story_only`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SpellPart>,
    /// Usable only through events and scripts (*Cast spell*, `cast_spell`): its effect is the
    /// story's (divinations, summons, travel).
    #[serde(default)]
    pub story_only: bool,
    /// A material component worth 10 gp or more: the caster needs these items, and casting uses
    /// them up (cheaper components are the component pouch's or the focus's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costly: Option<Costly>,
    /// How it looks: a projectile flying to the target, an effect where it lands, a sound.
    #[serde(default, skip_serializing_if = "SpellVisual::is_empty")]
    pub visual: SpellVisual,
}

/// How long casting takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SpellCast {
    #[default]
    Action,
    Bonus,
    Reaction,
    /// Minutes (out of fights; a ritual adds 10).
    Minutes(u32),
    /// A bonus action taken right after the caster hits a creature with a melee weapon or an
    /// unarmed strike (the smites, SRD 5.2.1): the hero is asked after such a hit (Options ›
    /// Gameplay › Reactions: *Ask*), the AI casts it on a critical hit; the spell lands on the
    /// creature hit, its damage joins the hit's (doubled on a critical hit).
    AfterHit,
}

impl SpellCast {
    pub fn label(self) -> String {
        match self {
            SpellCast::Action => "1 action".into(),
            SpellCast::Bonus => "1 bonus action".into(),
            SpellCast::Reaction => "1 reaction".into(),
            SpellCast::Minutes(m) if m >= 60 && m % 60 == 0 => format!("{} hour{}", m / 60, if m == 60 { "" } else { "s" }),
            SpellCast::Minutes(m) => format!("{m} minute{}", if m == 1 { "" } else { "s" }),
            SpellCast::AfterHit => "1 bonus action, after a melee hit".into(),
        }
    }
}

/// How far a spell reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SpellRange {
    /// The caster (an area starts at it: cones, lines, spheres around it).
    Caster,
    Touch,
    Feet(u32),
    /// As far as the caster sees (and further: miles, unlimited).
    Sight,
}

impl Default for SpellRange {
    fn default() -> Self {
        SpellRange::Feet(30)
    }
}

impl SpellRange {
    /// Tiles (5 ft each; touch = 1, the caster = 0, sight = 40).
    pub fn tiles(self) -> i32 {
        match self {
            SpellRange::Caster => 0,
            SpellRange::Touch => 1,
            SpellRange::Feet(f) => (f / 5).max(1) as i32,
            SpellRange::Sight => 40,
        }
    }

    pub fn label(self) -> String {
        match self {
            SpellRange::Caster => "Self".into(),
            SpellRange::Touch => "Touch".into(),
            // (In the player's units: `9 m` in German.)
            SpellRange::Feet(f) => crate::lang::feet(f as f32),
            SpellRange::Sight => "Sight".into(),
        }
    }
}

/// An area's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Shape {
    /// Around the point (radius).
    Sphere,
    /// Around the point (radius), as high as it is (the grid is flat).
    Cylinder,
    /// A square of the size, the point at its middle.
    Cube,
    /// From the caster toward the point: as long as the size, as wide at its end.
    Cone,
    /// From the caster toward the point, 5 ft wide unless the area says another width.
    Line,
}

/// The target count of a spell for any number of creatures ([`SpellDef::target_count`]).
pub const ANY_NUMBER: u32 = 9999;

/// A spell's area: its shape and size in feet (a sphere's radius, a cube's side, a cone's or
/// line's length).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Area {
    pub shape: Shape,
    pub feet: u32,
    /// How wide a line is, in feet (an ancient black dragon's breath: 10); 0 = 5 ft, as most are. Nothing to the other shapes.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub width: u32,
}

impl Area {
    /// The tiles it covers: `origin` = the caster's tile, `point` = the aimed tile.
    pub fn tiles(&self, origin: (i32, i32), point: (i32, i32)) -> Vec<(i32, i32)> {
        let n = (self.feet / 5).max(1) as i32;
        let mut out = Vec::new();
        match self.shape {
            Shape::Sphere | Shape::Cylinder => {
                // (A radius in tiles from the point's middle: a round blob on the grid.)
                for y in -n..=n {
                    for x in -n..=n {
                        if x * x + y * y <= n * n + n / 2 {
                            out.push((point.0 + x, point.1 + y));
                        }
                    }
                }
            }
            Shape::Cube => {
                let lo = -(n - 1) / 2;
                for y in lo..lo + n {
                    for x in lo..lo + n {
                        out.push((point.0 + x, point.1 + y));
                    }
                }
            }
            Shape::Cone | Shape::Line => {
                let (dx, dy) = (point.0 - origin.0, point.1 - origin.1);
                let (dx, dy) = if dx == 0 && dy == 0 { (1, 0) } else { (dx, dy) };
                let tiles = if self.shape == Shape::Cone { cone_tiles(n, dx, dy) } else { line_tiles(n, (self.width / 5).max(1) as i32, dx, dy) };
                out.extend(tiles.into_iter().map(|(x, y)| (origin.0 + x, origin.1 + y)));
            }
        }
        out
    }

    pub fn label(&self) -> String {
        let shape = match self.shape {
            Shape::Sphere => "radius",
            Shape::Cylinder => "cylinder",
            Shape::Cube => "cube",
            Shape::Cone => "cone",
            Shape::Line => "line",
        };
        // (In the player's units and language: `6 m Radius`, `27 m x 3 m Linie`.)
        let wide = if self.shape == Shape::Line && self.width > 5 { format!(" x {}", crate::lang::feet(self.width as f32)) } else { String::new() };
        format!("{}{wide} {}", crate::lang::feet(self.feet as f32), crate::lang::tr_ui(shape))
    }
}

/// The tiles straight ahead a cone of `n` tiles covers: those whose middle lies in it (along
/// the aim from 0 to n + 1/2, a tile wide at the caster's middle and widening by as much as it
/// goes: the SRD's 53 degrees). 15 ft: 3, 3 and 5 tiles; 30 ft: 30 tiles; 60 ft: 96.
fn straight_cone_count(n: i32) -> usize {
    (1..=n).map(|x| 2 * ((x + 1) / 2) as usize + 1).sum()
}

/// A cone of `n` tiles from the caster's tile (0, 0) toward (dx, dy): the tiles its shape covers
/// most, as many as the same cone straight ahead covers (more only where tiles tie, which keeps
/// it symmetrical). Its shape is a trapezoid from the caster's middle (see
/// [`straight_cone_count`]); straight ahead these are exactly the tiles whose middle is in it,
/// turned they stay a solid wedge without holes (a test), where whose middle is in it would
/// leave a turned cone a few tiles short and ragged.
fn cone_tiles(n: i32, dx: i32, dy: i32) -> Vec<(i32, i32)> {
    let len = ((dx * dx + dy * dy) as f64).sqrt();
    let (ux, uy) = (dx as f64 / len, dy as f64 / len);
    let l = n as f64 + 0.5;
    let at = |along: f64, across: f64| (along * ux - across * uy, along * uy + across * ux);
    let shape = [at(0.0, -0.5), at(l, -(l * 0.5 + 0.5)), at(l, l * 0.5 + 0.5), at(0.0, 0.5)];
    let r = n + 2;
    let mut covered: Vec<((i32, i32), f64)> = Vec::new();
    for y in -r..=r {
        for x in -r..=r {
            if (x, y) == (0, 0) {
                continue;
            }
            let a = covered_part(&shape, x as f64, y as f64);
            if a > 1e-9 {
                covered.push(((x, y), a));
            }
        }
    }
    covered.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(&(_, least)) = covered.get(straight_cone_count(n).saturating_sub(1)).or(covered.last()) else { return Vec::new() };
    // (Ties within a ten-thousandth are mirror images of each other: both or neither.)
    covered.into_iter().filter(|(_, a)| *a >= least - 1e-4).map(|(t, _)| t).collect()
}

/// How much of the tile with its middle at (x, y) (one unit square) the convex polygon covers,
/// 0 to 1 (the polygon clipped to the tile, Sutherland-Hodgman, then its area).
fn covered_part(polygon: &[(f64, f64)], x: f64, y: f64) -> f64 {
    let mut pts: Vec<(f64, f64)> = polygon.to_vec();
    // (Each side of the tile as "inside when f(p) >= 0".)
    let sides: [(f64, f64, f64); 4] = [(1.0, 0.0, -(x - 0.5)), (-1.0, 0.0, x + 0.5), (0.0, 1.0, -(y - 0.5)), (0.0, -1.0, y + 0.5)];
    for (a, b, c) in sides {
        let f = |p: (f64, f64)| a * p.0 + b * p.1 + c;
        let mut next = Vec::with_capacity(pts.len() + 2);
        for i in 0..pts.len() {
            let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
            let (fp, fq) = (f(p), f(q));
            if fp >= 0.0 {
                next.push(p);
            }
            if (fp >= 0.0) != (fq >= 0.0) {
                let t = fp / (fp - fq);
                next.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
            }
        }
        pts = next;
        if pts.len() < 3 {
            return 0.0;
        }
    }
    let twice: f64 = (0..pts.len()).map(|i| {
        let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
        p.0 * q.1 - q.0 * p.1
    }).sum();
    twice.abs() / 2.0
}

/// A line of `n` tiles from the caster's tile (0, 0) toward (dx, dy): `wide` tiles wide and `n`
/// tiles in every direction (the maintainer's choice, 2026-11-30: a 15 ft line is 3 tiles
/// straight ahead and 3 along a diagonal, each touching the one before at a side or a corner).
/// Each step's tiles lie side by side across the aim; of an even width the odd one is to the south (or
/// the east, of a line that runs up or down).
fn line_tiles(n: i32, wide: i32, dx: i32, dy: i32) -> Vec<(i32, i32)> {
    // One tile wide and as many tiles as straight ahead (a diagonal step is a tile, as the grid
    // counts distance): a tile a step along the longer side of the aim, the other side following
    // it (a half rounds away from the caster's row, so mirrored aims give mirrored lines).
    let (ax, ay) = (dx.abs(), dy.abs());
    let long = ax.max(ay) as f64;
    (1..=n)
        .flat_map(|i| {
            let along = |d: i32| (i as f64 * d as f64 / long).abs().round() as i32 * d.signum();
            let (x, y) = (along(dx), along(dy));
            (0..wide).map(move |k| k - (wide - 1) / 2).map(move |k| if ax >= ay { (x, y + k) } else { (x + k, y) })
        })
        .collect()
}

/// What a spell does: its parts act in order on each target. New variants are appended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SpellPart {
    /// A spell attack roll (spellcasting modifier + proficiency) against each target; the parts
    /// after it act on a hit (a critical hit doubles the dice).
    Attack {
        ranged: bool,
        /// A miss still does half of the first damage, nothing else (Acid Arrow's splash).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        miss_half: bool,
    },
    /// Each target saves `ability` against the caster's spell DC; damage is halved on a success
    /// (`half`) or none, conditions only on a failure.
    Save {
        ability: crate::srd::Ability,
        half: bool,
        /// The target has advantage on it in a fight against the caster ("if you or your allies are fighting it": Charm Person).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fought: bool,
    },
    /// Damage dice by slot level (by character level for a cantrip): the entry of the highest
    /// level reached; `MOD` = the spellcasting modifier.
    Damage {
        by_level: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// Healing by slot level (`1d8 + MOD`).
    Heal {
        by_level: Vec<(u32, String)>,
        /// It is one amount for all the targets together, divided among them: each as much as it lacks, the one who lacks the
        /// most first, until it is used up (Mass Heal's 700). Off: each target regains it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        divided: bool,
    },
    /// Temporary hit points by slot level.
    TempHp { by_level: Vec<(u32, String)> },
    /// A condition for the spell's duration (with concentration: until it ends); `on_fail`:
    /// only on a failed save or a hit.
    Condition {
        condition: crate::srd::conditions::Condition,
        #[serde(default = "yes")]
        on_fail: bool,
        /// How many rounds it lasts when that isn't the spell's whole duration (Telekinesis: 1, until the end of
        /// the caster's next turn; Divine Word: 600, an hour); 0 = the spell's duration.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        rounds: u32,
        /// One round: whether it ends as the caster's next turn begins (the SRD's "until the start of your next turn"), when
        /// that turn is over, or on the target's own next turn. Also for a spell without a duration, whose effect lasts a round.
        #[serde(default, skip_serializing_if = "crate::srd::conditions::LastsUntil::is_default")]
        until: crate::srd::conditions::LastsUntil,
    },
    /// How many creatures it affects (`count` + `per_slot` for each slot level above the
    /// spell's: Bless 3 + 1); 0 = any number (Mass Heal). For an attack without a save, separate hits (Magic Missile's
    /// darts). With an area: so many of those in it, of the caster's choice (Slow's six): foes for a spell that harms, its
    /// own side for any other; without this part an area takes everyone in it.
    Targets { count: u32, #[serde(default)] per_slot: u32 },
    /// A boon or bane for the duration (Bless, Bane, Shield of Faith, Mage Armor, Longstrider).
    Buff {
        buff: crate::srd::conditions::Buff,
        /// It lands on the caster alone, whoever else the spell's area or targets reach (Detect Magic: the caster
        /// senses what is around it; Conjure Minor Elementals' extra damage).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        on_caster: bool,
        /// How many rounds it lasts when that isn't the spell's whole duration (Heat Metal: 1); 0 = the spell's duration.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        rounds: u32,
        /// One round: whether it ends as the caster's next turn begins (the SRD's "until the start of your next turn"), when
        /// that turn is over, or on the target's own next turn. Also for a spell without a duration, whose effect lasts a round.
        #[serde(default, skip_serializing_if = "crate::srd::conditions::LastsUntil::is_default")]
        until: crate::srd::conditions::LastsUntil,
        /// The dice of an attack die, a save die or extra damage by the slot level the spell is cast at, where they grow with it
        /// (Magic Weapon: 1, from level 3 on 2, from level 6 on 3); empty = the same at every slot.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        by_slot: Vec<(u32, String)>,
    },
    /// A light around the caster (or the target) for the duration (radius in tiles).
    Light { radius: f32 },
    /// Opens a locked door, chest or gate it is aimed at (Knock).
    Unlock,
    /// Calls a script function: `function(caster, x, y, slot)` (caster = "player" or a name; the
    /// target tile; the slot level).
    Script { function: String },
    /// Stabilizes a creature at 0 hit points (Spare the Dying): no more death saves.
    Stabilize,
    /// Ends the first of these conditions the target has (Lesser Restoration: blinded, deafened,
    /// paralyzed or poisoned; Protection from Poison: poisoned); with `contagion`, else one of the
    /// hero's magical contagions. A contagion whose condition it ends and that ends with it ends
    /// too (Sight Rot).
    Cure {
        conditions: Vec<crate::srd::conditions::Condition>,
        /// Else one of the hero's magical contagions (the Potion of Vitality's kind of cure).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        contagion: bool,
        /// And one level of exhaustion (Greater Restoration).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        exhaustion: bool,
        /// And every curse on the target, with the hero's attunement to cursed magic items (Remove
        /// Curse, Greater Restoration; SRD 5.2.1, *Curses*).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        curse: bool,
        /// And whatever was taken off the target's hit point maximum (Greater Restoration).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        max_hp: bool,
    },
    /// The target takes a beast's shape for the spell's duration (Polymorph): one of the project's
    /// characters whose stat block is a beast, of a challenge rating up to `max_cr` (`""` = the
    /// target's level or challenge rating). The hero casting it on themselves chooses the beast
    /// among the ones they know; a foe becomes the weakest, an ally the strongest. It keeps its hit points and gets as many
    /// temporary ones as the beast has hit points; the shape ends when they are gone (SRD 5.2.1).
    Shape {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        max_cr: String,
        /// The creature types it may become (a stat block's: `beast`, `dragon`); empty = a beast.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        types: Vec<String>,
        /// Any creature type but those (Shapechange: `construct`, `undead`); with none named, any creature (True Polymorph).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        not: bool,
    },
    /// `count` creatures of character definition `creature` appear next to the caster, on its
    /// side, for the spell's duration (an instantaneous spell's stay until they drop to 0 hit
    /// points or the map is left): Find Familiar, Conjure Animals. Summoned by the party, they are
    /// companions the AI plays. Cast again by the same caster, the earlier ones vanish; not with `hours`: these obey the caster
    /// for so many hours, several castings add up, and one whose hours are over stops obeying: it turns on the party that made it (Animate Dead: 24). With `scale`
    /// their numbers grow with the slot the spell is cast at (the SRD 5.2.1's spirits: Find Steed,
    /// Giant Insect, Summon Dragon): the creature's stat block holds them at the spell's own level.
    Summon {
        creature: String,
        #[serde(default = "one")]
        count: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scale: Option<SummonScale>,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        hours: u32,
    },
    /// The caster moves to the aimed free tile within range (Misty Step, Dimension Door); cast
    /// outside a fight, as far as the range goes ahead of it.
    Teleport,
    /// `by_level` dice of hit points: the creatures in the area (or the targets), lowest current
    /// hit points first, get `condition` for the spell's duration while the pool covers their hit
    /// points (Sleep: unconscious, waking when hurt; Color Spray: blinded).
    HpPool { by_level: Vec<(u32, String)>, condition: crate::srd::conditions::Condition },
    /// A boon on the caster aimed at the target: its `mark` names the target (Hunter's Mark's
    /// damage, True Strike's advantage).
    Mark { buff: crate::srd::conditions::Buff },
    /// The spell's area stays for its duration (Fog Cloud, Darkness, Spirit Guardians, Moonbeam,
    /// Spike Growth, Silence, walls): see [`Lasting`].
    Lasting { effect: Lasting },
    /// Ends the spells on the target and the lasting areas at the aimed tile (Dispel Magic): those
    /// of the slot's level or lower at once, a higher one with a check of the caster's
    /// spellcasting ability against DC 10 + its level.
    Dispel,
    /// Counterspell: cast as a reaction when a creature in range casts a spell, it stops it (a
    /// spell of the slot's level or lower at once, a higher one with the check).
    Counter,
    /// Brings back a dead party member whose body it is aimed at (in a fight the square it is cast at; outside
    /// fights the body nearest the caster within reach, or one the caster carries), or one fallen there that is only
    /// down: one dead for at most `within_hours` hours (Raise Dead 10 days; a limit of a minute or less, Revivify's,
    /// counts a minute of real play: 60 seconds outside fights, ten rounds in one), with 1 hit point or all (`full`:
    /// Resurrection).
    Revive {
        within_hours: f32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        full: bool,
        /// It works without the body (True Resurrection, a wish): with no body at hand the caster chooses among the
        /// dead party members, and the one chosen appears beside them. Off: it needs the body.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        without_body: bool,
    },
    /// The armed traps within the spell's range are found (Find Traps).
    RevealTraps,
    /// The caster makes one attack with the weapon it holds against the target, with its
    /// spellcasting ability instead of Strength or Dexterity for the attack and damage rolls (True
    /// Strike); the `Damage` parts after it add their dice to that attack's damage on a hit. A
    /// spell of the caster's range (Self) reaches as far as the weapon does.
    WeaponAttack,
    /// The target repeats the spell's saving throw at the end of each of its turns in a fight
    /// (Hold Person, Blindness/Deafness): a success ends the spell on it. `ability`: the save's
    /// ability when the spell has no `Save` part (Power Word Stun's Constitution). With `then`
    /// the first failed save turns the spell's conditions on it into that one for the rest of the
    /// spell and it saves no more (Sleep: incapacitated, then unconscious; a creature that
    /// doesn't sleep, an elf or one immune to exhaustion, succeeds on every save against such a
    /// spell). With `damage` a failed save deals the spell's damage again (Phantasmal Killer).
    Repeat {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<crate::srd::Ability>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        then: Option<crate::srd::conditions::Condition>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        damage: bool,
        /// So many successes end it and so many failures turn it into `then`, in any order (Flesh to Stone: 3); 0 = the
        /// first of either.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        of: u32,
        /// At the start of each of its turns instead of the end: the spell's damage first (with `damage`), then the
        /// save (Searing Smite's burning). With nothing else of the spell on the target to hold it (no condition,
        /// no boon or bane), the spell stays on it as a mark of its own until a save ends it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        start: bool,
        /// With `then`: concentrated on for the spell's whole duration, what the target turned into stays when the spell ends,
        /// until magic ends it (Flesh to Stone: petrified until Greater Restoration).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        kept: bool,
        /// Whenever it takes damage too (Dominate Person).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hurt: bool,
        /// Not at its turns: only when it takes damage (Dominate Person).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        no_turns: bool,
        /// With `damage`: these dice by slot level instead of the spell's own (Weird: 10d10 at first, then 5d10); empty = the
        /// spell's damage again.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        by_level: Vec<(u32, String)>,
        /// The type of those dice (none = that of the spell's damage).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
        /// Only the damage, turn after turn: there is no save that ends it (Ensnaring Strike's vines, until it breaks free).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        no_save: bool,
        /// An ability check of this skill instead of a saving throw (Phantasmal Force, Maze: Investigation); empty = the save.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        skill: String,
        /// The DC of the check or save, when it isn't the caster's spell save DC (Maze: 20); 0 = the caster's.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        dc: i32,
    },
    /// Until the spell ends the caster may use it again on later turns with `casting` (an action
    /// or a bonus action) and without a slot: its attack or save, damage and conditions on a new
    /// target (Spiritual Weapon's bonus action, Vampiric Touch's and Call Lightning's action). In
    /// a fight's Cast window it is the spell's row *again*. `at_once`: the casting itself attacks
    /// too (else it only begins the spell: Produce Flame's flame in the hand). `feet`: the reach of
    /// the later uses when it differs from the spell's range (Produce Flame's 60 ft; 0 = the
    /// spell's).
    Again {
        casting: SpellCast,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        at_once: bool,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        feet: u32,
        /// It does one thing at a time: used again, what it gave before (a grapple, cover) is over, but in a mode for one it
        /// holds already (`Only`'s `held`: Arcane Hand's crushing).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        one_at_a_time: bool,
        /// Only once the creature it was cast on has dropped to 0 hit points, on a later turn: it goes over to a new creature, in the
        /// way chosen when it was cast and for the time it has left (Hex).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        when_down: bool,
        /// With *Once its target is down*: in the turn it fell already, not only on a later one (Hunter's Mark).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        same_turn: bool,
    },
    /// The caster regains hit points equal to half the damage the spell's attack dealt (Vampiric
    /// Touch).
    Drain,
    /// Forced movement: the target is moved `feet` straight away from where the spell comes from (the caster, or
    /// the point of an area spread around a point), toward it with `toward`, as far as the way is free: it stops
    /// at walls, drops and other creatures. After a failed save or a hit when the spell has one (Thunderwave's 10
    /// ft, Gust of Wind's 15 ft). Moving this way provokes no opportunity attacks.
    Push {
        feet: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        toward: bool,
        /// So many feet more for each point of the caster's spellcasting ability modifier (Arcane Hand's Forceful Hand: 5).
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        per_mod: u32,
    },
    /// One of the spell's modes, chosen by the caster when it is cast (the Cast window asks for it; the
    /// computer's casters take the first): the parts after it, up to the next `Mode`, act only in this mode;
    /// the parts before the first `Mode` act in every mode. With `damage_type` the spell's damage is of that
    /// type in this mode (Chromatic Orb's acid, cold, fire…); with `range` it reaches that far in this mode.
    Mode {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<SpellRange>,
        /// Only with a slot of this level or higher (Create Undead's Ghasts: 8); 0 = with any.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        from_slot: u32,
    },
    /// The parts after it, up to the next `Only` or `Mode`, act only on a target of these creature types (`beast`,
    /// `fiend`: a stat block's type; the hero and characters without a stat block are `humanoid`), with `not`
    /// on one of any other type; with `hp_at_most` (0 = any) only on one with that many hit points or fewer
    /// now (Divine Word's thresholds). As the spell's first part, its types restrict the whole spell: it can't
    /// be aimed at a creature of another type, and its area leaves them out (Animal Friendship: beasts).
    Only {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        types: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        not: bool,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        hp_at_most: u32,
        /// Only on one with more than that many hit points now (Power Word Stun's other effect: 150; 0 = any).
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        hp_over: u32,
        /// Only on one of this size or smaller (Arcane Hand's Grasping Hand: Huge); none = any size.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        up_to_size: Option<crate::srd::Size>,
        /// Only on one this spell of the caster's holds already with a condition it gave (Arcane Hand's crushing: Grappled).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        held: bool,
    },
    /// A target with `hp` hit points or fewer (its current ones) dies at once, with no saving throw of its own;
    /// the parts after it act only on those it didn't kill (Power Word Kill: 100, else 12d12 psychic). After a
    /// failed save when the spell has one (Divine Word: 20). With `falls` it drops to 0 hit points instead, as damage would
    /// bring it there: a party member is down and makes death saves (a sea hag's Death Glare: 20).
    Kill {
        hp: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        falls: bool,
    },
    /// The caster and the party go to another place, as through a portal: the screen fades, the companions come
    /// along, the arrival is autosaved, and a fight going on is left behind. The hero chooses where in a window
    /// (in a fight the Cast window, outside one the action bar's list): one of `places`, or, with none listed,
    /// one of the places of the project's world maps the party has found (those the travel screen shows).
    /// With `mark` it goes nowhere: it marks where the caster stands as this spell's place (Word of Recall's
    /// sanctuary; marking again moves it); with `marked` it goes straight to the place this spell marked (none
    /// marked yet: nothing happens). Only the hero's casting moves the party. In a fight it leaves nothing
    /// behind: the caster (the hero or a creature) moves to a free square of this map it chooses, within the
    /// spell's range (a range of Self or Sight: anywhere on the map), as Misty Step does; a casting time of a
    /// minute or more is refused in a fight.
    Travel {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        places: Vec<SpellPlace>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        mark: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        marked: bool,
    },
    /// After the spell's attack or save, hit or miss, it bursts around its target (or the aimed tile): the target
    /// and every creature within `feet` of it make a saving throw of `ability` against the caster's spell save DC
    /// or take `by_level` damage of `damage_type` (half on a success with `half`, else none): Ice Knife's shard
    /// (an attack roll, then 5 ft, Dexterity, 2d6 cold) — two kinds of roll in one casting.
    Burst {
        ability: crate::srd::Ability,
        feet: u32,
        by_level: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        half: bool,
    },
    /// In a fight the caster takes `dice` turns in a row after the one it casts it on (Time Stop: 1d4 + 1); no one
    /// else acts meanwhile, and no time passes for the others (their effects don't tick). They end early when the caster affects another
    /// creature: an attack at one, a spell that reaches one, damage to one.
    ExtraTurns { dice: String },
    /// The parts after it, up to the next `Only` or `Mode`, act on a target that made the spell's saving throw, not on one that
    /// failed it (Flesh to Stone: can't move until the start of the caster's next turn; Ray of Enfeeblement).
    OnSave,
    /// What ends the spell on a target before its time (Sleep, Hypnotic Pattern): `hurt`, when it takes any damage; `shaken`,
    /// when another creature next to it uses its action to shake it out of it (*Help* on it).
    Ends {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hurt: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        shaken: bool,
        /// With `hurt`: only damage the caster or somebody of its side does to it (Charm Person: "until you or your allies damage it").
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_caster: bool,
        /// Also when it sees somebody of its own side take damage (Calm Emotions' indifference).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        allies_hurt: bool,
        /// Right after the target itself makes an attack roll, casts a spell or deals damage (Invisibility).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        acts: bool,
    },
    /// Creatures of these types succeed automatically on the spell's saving throws (Flesh to Stone: `construct`).
    Spares { types: Vec<String> },
    /// After the spell's damage, for whoever took it: a saving throw of `ability` against the caster's spell save DC, which takes
    /// nothing off that damage; the parts after it act only on a failure (Heat Metal: Constitution). With `lets_go` one that
    /// fails drops the metal weapon in its hand if it can, and is spared the parts after it: it can't when it wears Medium or
    /// Heavy metal armor (that is what is heated then) or holds no such weapon.
    ThenSave {
        ability: crate::srd::Ability,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        lets_go: bool,
    },
    /// Takes hit points off the target's maximum, on a failed save or a hit: as much as the damage of the parts before, or dice
    /// (Harm: the damage, never below 1). It comes back when the target finishes a long rest, or by magic.
    LowerMaxHp { loss: crate::srd::MaxHpLoss },
    /// The spell's area grows by so many feet for each slot level above the spell's own (Fog Cloud's radius: 20, Confusion's: 5).
    AreaGrows { per_slot: u32 },
    /// The target's hit point maximum is higher by these dice for the spell's duration, and it gains as many hit points (Aid,
    /// Heroes' Feast). Cast on it again, the higher one counts, not both.
    RaiseMaxHp { by_level: Vec<(u32, String)> },
    /// The target gains the benefits of a short rest at once, no hour passes: what recharges on one is back, and the rest window
    /// opens for its hit dice. The spell does nothing more for it until its next long rest (Prayer of Healing).
    ShortRest,
    /// How creatures of these types, or of `from_size` and larger, make the spell's saving throw: Blight's plants fail it, a
    /// construct has disadvantage against Shatter, a Large creature advantage against Ensnaring Strike.
    SaveOf {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        types: Vec<String>,
        /// Creatures of this size or larger, whatever their type (none = the types alone).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_size: Option<crate::srd::Size>,
        how: SaveHow,
    },
    /// What the spell holds somebody with can be broken: an action and a Strength (Athletics) check against the caster's spell
    /// save DC (Entangle, Web, Black Tentacles).
    Escape,
    /// The caster's own side lets the spell act on it and makes no saving throw against it; it may be cast at friends, and
    /// outside a fight (Calm Emotions).
    Willing,
    /// Only on those who can see it: not on a blinded creature, nor on one in fog or magical darkness (Hypnotic Pattern).
    Seen,
    /// The other targets are within so many feet of the first one, wherever that is (Chain Lightning: 30).
    NearFirst { feet: u32 },
    /// Only at creatures its caster can see ("a creature that you can see within range"): not at an invisible one, nor by a
    /// blinded caster or into fog. The caster itself can always be its target. With *Teleport* ("an unoccupied space you can see",
    /// Misty Step): only to a place its caster can see.
    InSight,
    /// Never on its caster ("each creature other than you", "another creature"): one standing in its own area is left out
    /// (Entangle).
    NotCaster,
    /// The spell lasts longer from a higher slot: the rounds by slot level (Dominate Person: 10 minutes at 6, 1 hour at 7);
    /// from slot level `free_from` on it needs no concentration (Bestow Curse: 5; 0 = never).
    Lasts {
        by_slot: Vec<(u32, u32)>,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        free_from: u32,
    },
    /// Its range in feet by the caster's level for a cantrip, by the slot's level for any other spell, instead of the spell's own
    /// from that level on (Spare the Dying: 30 at level 5, 60 at 11, 120 at 17).
    Reach { by_level: Vec<(u32, u32)> },
    /// On a hit or a failed save more damage at the end of the target's next turn, once and without another save (Acid Arrow,
    /// Vitriolic Sphere).
    Later {
        by_level: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// Whenever two of the damage dice of the spell's attack show the same number it leaps to another foe within so many feet of
    /// the one it hit, the nearest: a new attack roll and new damage. As many leaps as the slot's level, nobody twice (Chromatic
    /// Orb: 30).
    Leaps { feet: u32 },
    /// The parts after it do nothing when the spell is cast: they are what a destroyed section of its wall leaves in its place
    /// (`Lasting`'s `section_hp`: Wall of Ice's frigid air), once a turn on whoever moves through.
    Breached,
    /// The caster keeps hold of up to `count` of the creatures an earlier casting of this spell made (a *Summon* with *Hours*),
    /// `per_slot` more for each slot level above the spell's own, those whose time runs out first: their hours begin again
    /// (Animate Dead: 4, 2 more a level). In a mode of its own, instead of making new ones.
    Reassert {
        count: u32,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        per_slot: u32,
    },
    /// Mends one thing of the target's (Mending): what rust ate off a piece of its metal gear, worn first, then carried; with
    /// nothing of the kind, the damaged or broken prop nearest to it within reach is whole again, a broken door shut (its lock stays open).
    Mend,
    /// Whom the spell holds out of the world (`Buff::Apart`) doesn't come back when the caster concentrated on it for its whole
    /// duration, a creature of these types: it is gone for good, defeated without a body (Banishment: a fiend is back on its own
    /// plane). A party member always comes back.
    NoReturn {
        /// With *At once* none means every creature.
        types: Vec<String>,
        /// Gone at once and for good, as soon as the target fails the spell's saving throw (without one in the spell: always), whether
        /// or not anything holds it out of the world (Imprisonment). It counts as defeated, but leaves no body and nothing it carried.
        /// The hero and party members are not taken.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        at_once: bool,
    },
    /// Objects of cloth or wood that aren't worn or carried start burning: those in its area, the one its bolt hits (it may be aimed at
    /// an object), the one its ball of fire rolls against (Fireball, Fire Bolt, Flaming Sphere).
    Ignites {
        /// Every object in the area takes the spell's damage too, burning or not (Meteor Swarm); they make no saving throw.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        damage: bool,
    },
    /// Only at a place its caster can see ("a point you can see within range", "an unoccupied space that you can see"): not while the
    /// caster is blinded, nor into darkness or fog, nor behind a wall or a shut door (Call Lightning, Guardian of Faith). It asks nothing of whom its area takes there, seen
    /// or not: that is *Only at whom the caster sees*.
    PlaceInSight {
        /// Only when it is cast: used again on a later turn (*Again*) the place may be unseen (Arcane Hand).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        cast_only: bool,
    },
}

/// When a creature that comes into a lasting area is acted on by it, once a turn ([`Lasting::enters`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Enters {
    /// However it comes in: on its own feet, pushed, pulled or thrown ("enters the area").
    #[default]
    AnyWay,
    /// Only when it walks in itself ("moves into the area": Spike Growth).
    OwnMove,
    /// Never: the area acts only at a turn's start or end (Stinking Cloud).
    Never,
}

impl Enters {
    pub fn is_default(&self) -> bool {
        *self == Enters::default()
    }
}

/// How somebody makes a spell's saving throw ([`SpellPart::SaveOf`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SaveHow {
    /// It fails the save without a roll.
    Fails,
    /// It has disadvantage on it.
    Disadvantage,
    /// It has advantage on it.
    Advantage,
}

/// How a summoned creature's numbers grow with the slot a spell is cast at ([`SpellPart::Summon`]): each number is
/// added once for every slot level above the spell's own (its stat block holds them at the spell's level: Giant
/// Insect's 30 hit points at level 4, 40 at level 5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct SummonScale {
    /// Armor class more for each slot level above the spell's ("AC 11 + the spell's level": 1).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub ac: i32,
    /// Hit points more for each slot level above the spell's ("30 + 10 for each spell level above 4": 10).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub hp: i32,
    /// Damage more on each of its attacks for each slot level above the spell's ("plus the spell's level": 1).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub damage: i32,
    /// Dice more on each of its attacks for each slot level above the spell's (Animate Objects' Slam: 1d4).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// Creatures more for each slot level above the spell's.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub count: u32,
    /// Its attack bonus is the caster's spell attack bonus, and the saving throws of its actions are against the
    /// caster's spell save DC ("Bonus equals your spell attack modifier").
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spell_attack: bool,
    /// Its Attack action makes as many attacks as half the slot level, rounded down ("a number of attacks equal
    /// to half this spell's level").
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub half_level_attacks: bool,
    /// As many creatures appear as the caster's spellcasting ability modifier (at least one; Animate Objects),
    /// instead of the part's count.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub count_is_modifier: bool,
}

impl SummonScale {
    /// A creature's stat block `b` as summoned at slot level `slot` by a spell of level `level`, its caster's spell
    /// attack bonus `attack` and spell save DC `dc`.
    pub fn apply(&self, b: &mut crate::srd::StatBlock, level: u32, slot: u32, attack: i32, dc: i32) {
        let above = slot.saturating_sub(level) as i32;
        b.ac += self.ac * above;
        b.hp = (b.hp + self.hp * above).max(1);
        for a in &mut b.attacks {
            if self.spell_attack {
                a.bonus = attack;
            }
            if !self.dice.is_empty() && above > 0 {
                for _ in 0..above {
                    a.dice = format!("{}+{}", a.dice, self.dice);
                }
            }
            if self.damage != 0 && above > 0 {
                a.dice = format!("{}{:+}", a.dice, self.damage * above);
            }
        }
        if self.spell_attack {
            for x in b.actions.iter_mut().chain(b.auras.iter_mut().map(|a| &mut a.does)) {
                x.dc = dc;
            }
        }
        if self.half_level_attacks {
            b.multiattack = (slot / 2).max(1);
            // (Named in parts, a draconic spirit's Rends beside its breath: the attacks' part.)
            if let Some(p) = b.multiattack_of.iter_mut().find(|p| !p.attacks.is_empty()) {
                p.times = b.multiattack;
            }
        }
    }

    /// How many creatures appear: `count` and the slot levels above the spell's, or the caster's spellcasting
    /// modifier `modifier`.
    pub fn count(&self, count: u32, level: u32, slot: u32, modifier: i32) -> u32 {
        if self.count_is_modifier {
            return modifier.max(1) as u32;
        }
        count + self.count * slot.saturating_sub(level)
    }
}

/// A place a spell's [`SpellPart::Travel`] goes to: a map and a spawn point on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct SpellPlace {
    /// Its name in the window that asks where to go (translated; empty: the map's name).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The map.
    pub map: String,
    /// The spawn point on that map where the party arrives ("" = the map's first spawn point).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spawn: String,
}

/// A costly material component (Revivify's diamonds): `count` of item `item`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Costly {
    pub item: String,
    pub count: u32,
}

/// What a lasting area does while it stays (a spell's [`SpellPart::Lasting`]). With `repeat` the
/// spell's other parts (its save, damage, condition) act again on a creature that starts its turn
/// in the area or enters it (once a turn; with `per_tile` on every tile it moves in it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Lasting {
    /// Heavily obscured: who is inside can't be seen (Fog Cloud, Cloudkill).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub obscures: bool,
    /// Magical darkness: heavily obscured, darkvision doesn't see through it (Darkness).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dark: bool,
    /// Difficult terrain (Spike Growth, Web; Spirit Guardians' half speed for foes).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub difficult: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub per_tile: bool,
    /// The parts don't act when it is cast, only later (Spirit Guardians, Spike Growth).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
    /// It moves with the caster (Spirit Guardians).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
    /// Only the caster's foes are hindered and hurt.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub foes_only: bool,
    /// No spell with a verbal component is cast inside (Silence).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub silence: bool,
    /// A wall across the aimed tile, `feet` long, that stops walking and sight (Wall of Stone).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wall: bool,
    /// The radius in feet when the spell has no area (Spirit Guardians 15), a wall's length.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub feet: u32,
    /// A barrier against magic from outside: a spell of this level or lower (one level more for each slot level
    /// the spell was cast above its own), cast by a creature outside the area, has no effect on anyone inside it
    /// (Globe of Invulnerability: 5). 0 = none.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub ward: u32,
    /// Antimagic: no one inside casts a spell, and no spell cast from outside has an effect on anyone inside
    /// (Antimagic Field).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_magic: bool,
    /// The creatures it hinders can't move into it in a fight (Antilife Shell: the caster's foes but Constructs
    /// and Undead, with `foes_only` and the spell's first part `Only`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_out: bool,
    /// The spell-made object it is: a prop of the project (its model) standing on each of its tiles while it lasts
    /// (Forcecage's bars, Prismatic Wall's light, Tsunami's water). Empty: the area is only tinted.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub prop: String,
    /// A cage round the aimed tile: the eight tiles about it stop walking and flying both ways (not sight nor
    /// shots), so the one inside can't get out and no one gets in (Forcecage). One teleporting out of it makes a
    /// Charisma saving throw against the caster's spell save DC first, and stays inside on a failure. Those
    /// standing where its bars come down are pushed out of the way.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cage: bool,
    /// With `wall`: the wall doesn't stop walking or sight; those passing through it are harmed by its parts
    /// (with `repeat` and `per_tile`: Prismatic Wall).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub passable: bool,
    /// It moves this many feet a round straight away from the caster, at the start of the caster's turns; its parts act on those
    /// it comes over (Cloudkill: 10). With `wall` it sweeps the creatures in its way along to its far side (Tsunami: 50).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub moves: u32,
    /// The spell's parts act on a creature that ends its turn in it, not on one that starts there or enters it (Flaming
    /// Sphere: within 5 feet of it, *feet* 5). With `repeat`: on one that enters it or ends its turn there, once a turn (Moonbeam).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub turn_end: bool,
    /// With *Again*: the later uses roll it up to this many feet along the ground instead of acting on a target; it stops at
    /// the first creature in its way, on which the spell's parts act (Flaming Sphere: 30). It appears in an unoccupied
    /// space the caster aims at.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub rolls: u32,
    /// Nobody sees through it, from one side to the other (Wall of Fire, Wall of Thorns). A wall that isn't `passable` stops sight
    /// anyway.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opaque: bool,
    /// It is gone when it has dealt this much damage in all (Guardian of Faith: 60); 0 = no such end.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub damage_limit: u32,
    /// With *Again*: the later uses move it up to this many feet, over whatever is in its way, and its parts act on those it
    /// comes over (Moonbeam: 60). One that starts at the caster (a line of wind) is turned another way instead.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub steered: u32,
    /// Whom it acts on when they come into it (with `repeat`): those who come in any way, being pushed or thrown there too ("enters"), those
    /// who walk in themselves ("moves into"), or nobody before a turn's start or end.
    #[serde(skip_serializing_if = "Enters::is_default")]
    pub enters: Enters,
    /// With `wall`: every ten feet of it are an object with so many hit points that attacks can destroy (Wall of Ice: 30); what the
    /// parts after `Breached` do stays in its place. 0 = nothing breaks it.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub section_hp: u32,
    /// The armor class of those sections (Wall of Ice: 12).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub section_ac: i32,
    /// The damage types that do nothing to them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub section_immune: Vec<crate::srd::DamageType>,
    /// The damage types that do twice as much to them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub section_weak: Vec<crate::srd::DamageType>,
}

/// An HP pool's victims (Sleep): of `(hit points, who)`, the lowest first while `pool` covers
/// their hit points.
pub fn hp_pool_pick<T>(mut list: Vec<(i32, T)>, mut pool: i32) -> Vec<T> {
    list.sort_by_key(|x| x.0);
    let mut out = Vec::new();
    for (hp, t) in list {
        if hp > pool {
            break;
        }
        pool -= hp;
        out.push(t);
    }
    out
}

fn one() -> u32 {
    1
}

fn yes() -> bool {
    true
}

/// A spell's look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct SpellVisual {
    /// Flies from the caster to the target (a sheet: all its frames animate).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projectile: Option<TextureRef>,
    /// An effect sheet played where it lands (or on each target), and its scale.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub impact: String,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub impact_scale: f32,
    /// A sound when cast.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sound: String,
}

impl SpellVisual {
    pub fn is_empty(&self) -> bool {
        *self == SpellVisual::default()
    }
}

/// The dice of `by_level` at `level` (the highest entry not above it; the first when below all).
pub fn dice_at(by_level: &[(u32, String)], level: u32) -> Option<&str> {
    by_level.iter().filter(|(l, _)| *l <= level).max_by_key(|(l, _)| *l).or_else(|| by_level.iter().min_by_key(|(l, _)| *l)).map(|(_, d)| d.as_str())
}

impl SpellDef {
    /// The tiles its area covers when cast from `origin` (the caster's tile) at `point` (the
    /// aimed tile): a sphere or cylinder of a spell with the caster's range around the caster, a
    /// cube of one in front of it, cones and lines from it toward the point; without an area the
    /// point alone. (The fights and the editor's preview of a spell both ask this.)
    pub fn area_tiles(&self, origin: (i32, i32), point: (i32, i32)) -> Vec<(i32, i32)> {
        self.area_tiles_from(origin, 1, point)
    }

    /// [`Self::area_tiles`] of a caster whose space is `size` tiles across, `anchor` its top-left tile (a dragon's three or
    /// four): what starts at the caster starts at the edge of its space, on the side of the point, and an area around it
    /// extends from its whole space (SRD 5.2.1, *Emanation*: "extends in straight lines from a creature … in all
    /// directions"); none of it is in the space itself but for one tile's sphere, whose middle that is.
    pub fn area_tiles_from(&self, anchor: (i32, i32), size: i32, point: (i32, i32)) -> Vec<(i32, i32)> {
        let Some(area) = self.area else { return vec![point] };
        if self.range != SpellRange::Caster {
            return area.tiles(anchor, point);
        }
        let n = (area.feet / 5).max(1) as i32;
        let last = (anchor.0 + size - 1, anchor.1 + size - 1);
        let inside = |t: (i32, i32)| t.0 >= anchor.0 && t.1 >= anchor.1 && t.0 <= last.0 && t.1 <= last.1;
        if matches!(area.shape, Shape::Sphere | Shape::Cylinder) {
            let gap = |v: i32, lo: i32, hi: i32| (lo - v).max(v - hi).max(0);
            let row = |y: i32| (anchor.0 - n..=last.0 + n).map(move |x| (x, y));
            return (anchor.1 - n..=last.1 + n)
                .flat_map(row)
                .filter(|t| {
                    let (dx, dy) = (gap(t.0, anchor.0, last.0), gap(t.1, anchor.1, last.1));
                    // (Five feet around: every tile beside it, the corners too, as reach is measured.)
                    dx * dx + dy * dy <= (n * n + n / 2).max(2) && (size == 1 || !inside(*t))
                })
                .collect();
        }
        // (The tile of its space nearest the point.)
        // (Somebody standing in its space, a small one between a giant's feet: caught too when aimed at.)
        let between = (size > 1 && inside(point)).then_some(point);
        let origin = (point.0.clamp(anchor.0, last.0), point.1.clamp(anchor.1, last.1));
        // (Aimed into its own space: outwards from the middle there, from the middle itself to the east.)
        let out = ((2 * point.0 - anchor.0 - last.0).signum(), (2 * point.1 - anchor.1 - last.1).signum());
        let point = if !inside(point) {
            point
        } else if out == (0, 0) {
            (point.0 + 1, point.1)
        } else {
            (point.0 + out.0, point.1 + out.1)
        };
        let point = if area.shape == Shape::Cube {
            // (A cube from the caster: its near side next to it, toward the point.)
            let (dx, dy) = ((point.0 - origin.0).signum(), (point.1 - origin.1).signum());
            (origin.0 + dx * (n / 2 + 1), origin.1 + dy * (n / 2 + 1))
        } else {
            point
        };
        let mut tiles = area.tiles(origin, point);
        tiles.retain(|t| size == 1 || !inside(*t));
        tiles.extend(between);
        tiles
    }

    pub fn new(id: &str, name: &str, description: &str, icon: &str) -> Self {
        SpellDef {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            icon: icon.into(),
            level: 0,
            school: String::new(),
            casting: SpellCast::Action,
            range: SpellRange::default(),
            area: None,
            components: String::new(),
            material: String::new(),
            ritual: false,
            concentration: false,
            duration_rounds: 0,
            duration: String::new(),
            classes: Vec::new(),
            parts: Vec::new(),
            story_only: false,
            costly: None,
            visual: SpellVisual::default(),
        }
    }

    /// The editor's "+ New" value: a level 1 spell of an action.
    pub fn fresh(id: &str) -> Self {
        let mut d = SpellDef::new(id, "New spell", "", "");
        d.level = 1;
        d.components = "V, S".into();
        d.duration = "Instantaneous".into();
        d
    }


    /// The parts' script functions (the library carries them with the spell).
    pub fn scripts(&self) -> Vec<&str> {
        self.parts.iter().filter_map(|p| if let SpellPart::Script { function } = p { Some(function.as_str()) } else { None }).collect()
    }

    /// Whether it heals (its parts have healing, or a higher maximum, and no damage).
    pub fn heals(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, SpellPart::Heal { .. } | SpellPart::RaiseMaxHp { .. })) && !self.parts.iter().any(|p| matches!(p, SpellPart::Damage { .. }))
    }

    /// Whether it has a verbal component (Silence stops it).
    pub fn verbal(&self) -> bool {
        self.components.split(',').any(|c| c.trim() == "V")
    }

    /// Whether it acts on the caster alone: its range is the caster (Self) and it makes no attack
    /// (a Self spell with an attack reaches a creature: Vampiric Touch's touch, True Strike's
    /// weapon).
    pub fn self_only(&self) -> bool {
        self.range == SpellRange::Caster && !self.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. } | SpellPart::WeaponAttack))
    }

    /// Its [`SpellPart::Again`]: how it is used again on later turns, whether the casting attacks
    /// too, the later uses' reach in feet (0 = the spell's range).
    pub fn again(&self) -> Option<(SpellCast, bool, u32)> {
        self.parts.iter().find_map(|p| if let SpellPart::Again { casting, at_once, feet, .. } = p { Some((*casting, *at_once, *feet)) } else { None })
    }

    /// Whether it is used again only on a new creature, once the one it was cast on has dropped to 0 hit points (Hex).
    pub fn moves_when_down(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, SpellPart::Again { when_down: true, .. }))
    }

    /// Whether, cast in a fight, it moves the caster to a square it aims at: a `Teleport` part (Misty Step), or a
    /// `Travel` part that doesn't only mark a place (Teleport, Transport via Plants, Word of Recall's return).
    pub fn hops(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, SpellPart::Teleport | SpellPart::Travel { mark: false, .. }))
    }

    /// Whether its caster must see the square it teleports to (Misty Step: "an unoccupied space you can see"; not Dimension Door, nor
    /// Teleport, whose text asks to see only whom it takes along).
    pub fn hops_in_sight(&self) -> bool {
        self.parts.contains(&SpellPart::Teleport) && self.parts.contains(&SpellPart::InSight)
    }

    /// Whether its caster must see the place it is aimed at (`SpellPart::PlaceInSight`; a teleport: [`Self::hops_in_sight`]).
    pub fn place_in_sight(&self) -> bool {
        self.hops_in_sight() || self.parts.iter().any(|p| matches!(p, SpellPart::PlaceInSight { .. }))
    }

    /// Whether its square in a fight may be anywhere on the map: a `Travel` part and a range of Self or Sight.
    pub fn hops_anywhere(&self) -> bool {
        matches!(self.range, SpellRange::Caster | SpellRange::Sight) && self.parts.iter().any(|p| matches!(p, SpellPart::Travel { mark: false, .. }))
    }

    /// Whether it sets objects alight (`SpellPart::Ignites`), and then whether its damage falls on them too.
    pub fn ignites(&self) -> Option<bool> {
        self.parts.iter().find_map(|p| if let SpellPart::Ignites { damage } = p { Some(*damage) } else { None })
    }

    /// Whether it may be aimed at an empty tile: a script's spell with a range in feet, a summons, a teleport, Dispel Magic on an area, whatever stays where it is
    /// cast (a web, a fog, a wall, a cage), a light at a distance.
    pub fn aims_at_tile(&self) -> bool {
        self.parts.iter().any(|p| {
            (matches!(p, SpellPart::Script { .. }) && matches!(self.range, SpellRange::Feet(_)))
                || matches!(p, SpellPart::Summon { .. } | SpellPart::Reassert { .. } | SpellPart::Teleport | SpellPart::Dispel | SpellPart::Revive { .. } | SpellPart::Travel { .. } | SpellPart::Lasting { .. })
                || (matches!(p, SpellPart::Light { .. }) && !matches!(self.range, SpellRange::Caster | SpellRange::Touch))
        })
    }

    /// A wall whose parts act on those in its line when it appears (Tsunami, Blade Barrier): its length in feet.
    pub fn wall_acts(&self) -> Option<u32> {
        let acts = self.area.is_none() && self.parts.iter().any(|p| matches!(p, SpellPart::Save { .. } | SpellPart::Damage { .. }));
        self.parts.iter().find_map(|p| if let SpellPart::Lasting { effect } = p { (acts && effect.wall && !effect.later).then_some(effect.feet) } else { None })
    }

    /// Whether it has a somatic component (a slowed caster may fail its gestures).
    pub fn somatic(&self) -> bool {
        self.components.split(',').any(|c| c.trim() == "S")
    }

    /// The spell as cast at slot level `slot`: its area as large as it is then (`SpellPart::AreaGrows`), as long as it lasts and
    /// whether it needs concentration (`SpellPart::Lasts`), the dice of its boons (`Buff`'s `by_slot`). Asked again at the same slot it stays as it is.
    pub fn at_slot(mut self, slot: u32) -> SpellDef {
        let more: u32 = self.parts.iter().map(|p| if let SpellPart::AreaGrows { per_slot } = p { per_slot * slot.saturating_sub(self.level.max(1)) } else { 0 }).sum();
        if let Some(a) = self.area.as_mut().filter(|_| more > 0) {
            a.feet += more;
            // (Grown once: the spell asked again stays as it is.)
            self.parts.retain(|p| !matches!(p, SpellPart::AreaGrows { .. }));
        }
        for p in &mut self.parts {
            match p {
                SpellPart::Lasts { by_slot, free_from } => {
                    if let Some((_, rounds)) = by_slot.iter().rev().find(|x| x.0 <= slot) {
                        self.duration_rounds = *rounds;
                    }
                    if *free_from > 0 && slot >= *free_from {
                        self.concentration = false;
                    }
                }
                SpellPart::Buff { buff, by_slot, .. } => {
                    if let (Some(x), crate::srd::conditions::Buff::AttackDie { dice, .. } | crate::srd::conditions::Buff::SaveDie { dice, .. } | crate::srd::conditions::Buff::HitDamage { dice, .. }) = (dice_at(by_slot, slot), buff) {
                        *dice = x.to_string();
                    }
                }
                _ => {}
            }
        }
        self
    }

    /// The slot level mode `k` asks for (`SpellPart::Mode`'s `from_slot`; 0 = any).
    pub fn mode_from(&self, k: usize) -> u32 {
        self.parts.iter().filter_map(|p| if let SpellPart::Mode { from_slot, .. } = p { Some(*from_slot) } else { None }).nth(k).unwrap_or(0)
    }

    /// How many hours what it summons obeys its caster (`Summon`'s `hours`; 0 = as long as the spell lasts).
    pub fn obeyed_hours(&self) -> u32 {
        self.parts.iter().map(|p| if let SpellPart::Summon { hours, .. } = p { *hours } else { 0 }).max().unwrap_or(0)
    }

    /// Whether it acts only on one it holds already (`Only`'s `held`: Arcane Hand's crushing).
    pub fn for_held(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, SpellPart::Only { held: true, .. }))
    }

    /// The largest creature the whole spell, in the mode it is cast in, may take (its first `Only`'s `up_to_size`).
    pub fn up_to_size(&self) -> Option<crate::srd::Size> {
        self.parts.iter().find_map(|p| if let SpellPart::Only { up_to_size, .. } = p { Some(*up_to_size) } else { None }).flatten()
    }

    /// The spell as it is cast: without what a destroyed section of its wall leaves (`SpellPart::Breached`).
    pub fn standing(mut self) -> SpellDef {
        if let Some(k) = self.parts.iter().position(|p| *p == SpellPart::Breached) {
            self.parts.truncate(k);
        }
        self
    }

    /// What a destroyed section of its wall leaves: the parts after `Breached` alone (none without it).
    pub fn breached(mut self) -> SpellDef {
        let k = self.parts.iter().position(|p| *p == SpellPart::Breached).map_or(self.parts.len(), |k| k + 1);
        self.parts.drain(..k);
        self
    }

    /// The area of the spell that its later uses move (`Lasting::steered`), and how far.
    pub fn steered(&self) -> Option<u32> {
        self.parts.iter().find_map(|p| if let SpellPart::Lasting { effect } = p { (effect.steered > 0).then_some(effect.steered) } else { None })
    }

    /// Whether it is cast at foes (an attack, a save, damage); not one the caster's side lets act on it (Calm Emotions).
    pub fn offensive(&self) -> bool {
        !self.parts.contains(&SpellPart::Willing) && self.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. } | SpellPart::Save { .. } | SpellPart::Damage { .. } | SpellPart::HpPool { .. } | SpellPart::WeaponAttack | SpellPart::Kill { .. } | SpellPart::Repeat { .. }))
    }

    /// Whether it is cast at a foe (outside a fight it starts one): it harms and doesn't heal, and isn't one whose casting
    /// only begins it (Produce Flame's flame: cast now, used in a fight).
    pub fn starts_fight(&self) -> bool {
        self.offensive() && !self.heals() && self.again().is_none_or(|a| a.1)
    }

    /// What the window that asks for its mode is called (English): a Command's word, the ability a curse picks, a damage type.
    pub fn mode_question(&self) -> &'static str {
        use crate::srd::conditions::Buff;
        let modes: Vec<SpellDef> = (0..self.modes().len()).map(|k| self.in_mode(k)).collect();
        let all = |f: &dyn Fn(&SpellPart) -> bool| !modes.is_empty() && modes.iter().all(|m| m.parts.iter().any(f));
        if all(&|p| matches!(p, SpellPart::Buff { buff: Buff::Commanded { .. }, .. })) {
            "What do you command?"
        } else if all(&|p| matches!(p, SpellPart::Buff { buff: Buff::Disadvantage { ability: Some(_), .. } | Buff::AbilityScore { .. }, .. })) {
            "Which ability?"
        } else if self.parts.iter().filter_map(|p| if let SpellPart::Mode { damage_type, .. } = p { Some(damage_type.is_some()) } else { None }).all(|x| x) {
            "Which kind of damage?"
        } else {
            "Which way?"
        }
    }

    /// The names of its modes (`SpellPart::Mode`), in order; empty: it has none.
    pub fn modes(&self) -> Vec<&str> {
        self.parts.iter().filter_map(|p| if let SpellPart::Mode { name, .. } = p { Some(name.as_str()) } else { None }).collect()
    }

    /// The spell as cast in mode `k` (`SpellPart::Mode`): the parts before the first mode and those of mode `k`
    /// (a mode past the last: the first), its damage of the mode's type, its range the mode's. Without modes the
    /// spell itself.
    pub fn in_mode(&self, k: usize) -> SpellDef {
        let n = self.modes().len();
        if n == 0 {
            return self.clone();
        }
        let k = if k >= n { 0 } else { k };
        let mut d = self.clone();
        let mut parts = Vec::new();
        let (mut at, mut kind, mut range) = (None, None, None);
        for p in &self.parts {
            if let SpellPart::Mode { damage_type, range: r, .. } = p {
                at = Some(at.map_or(0, |a: usize| a + 1));
                if at == Some(k) {
                    (kind, range) = (*damage_type, *r);
                }
                continue;
            }
            if at.is_none() || at == Some(k) {
                parts.push(p.clone());
            }
        }
        if let Some(t) = kind {
            for p in &mut parts {
                if let SpellPart::Damage { damage_type, .. } = p {
                    *damage_type = Some(t);
                }
            }
        }
        if let Some(r) = range {
            d.range = r;
        }
        d.parts = parts;
        d
    }

    /// The creature types the whole spell is for (its first part an `Only` with types): the types and whether
    /// it is for all others (`not`).
    pub fn only_for(&self) -> Option<(&[String], bool)> {
        // (How it is aimed and how long it lasts doesn't count: Magic Circle's.)
        match self.parts.iter().find(|p| !matches!(p, SpellPart::InSight | SpellPart::PlaceInSight { .. } | SpellPart::NotCaster | SpellPart::Lasts { .. })) {
            Some(SpellPart::Only { types, not, .. }) if !types.is_empty() => Some((types.as_slice(), *not)),
            _ => None,
        }
    }

    /// How many creatures (darts, rays) it takes cast at slot level `slot` (`SpellPart::Targets`: one more a slot level above its
    /// own where it says so), [`ANY_NUMBER`] where it takes as many as there are; None: it says nothing of it.
    pub fn target_count(&self, slot: u32) -> Option<u32> {
        self.parts.iter().find_map(|p| match p {
            SpellPart::Targets { count: 0, .. } => Some(ANY_NUMBER),
            SpellPart::Targets { count, per_slot } => Some(count + per_slot * slot.saturating_sub(self.level.max(1))),
            _ => None,
        })
    }

    /// Whether it may be cast at a creature of type `kind` (`only_for`).
    pub fn allows_type(&self, kind: &str) -> bool {
        self.only_for().is_none_or(|(types, not)| type_matches(kind, types) != not)
    }

    /// Whether a part lands on the caster alone (`Buff { on_caster }`): the spell needs no one else there.
    pub fn on_caster(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, SpellPart::Buff { on_caster: true, .. }))
    }

    /// Which of its parts act on a creature of type `kind` with `hp` hit points (the `Only` parts' sections; the
    /// `Only` parts themselves are false).
    pub fn parts_for(&self, kind: &str, hp: i32) -> Vec<bool> {
        let mut on = true;
        self.parts
            .iter()
            .map(|p| match p {
                SpellPart::Only { .. } => {
                    on = p.admits(kind, hp).unwrap_or(true);
                    false
                }
                SpellPart::Mode { .. } => {
                    on = true;
                    false
                }
                // (A lasting area's later saves: nothing for those who make them.)
                SpellPart::OnSave => {
                    on = false;
                    false
                }
                _ => on,
            })
            .collect()
    }
}

impl SpellPart {
    /// An `Only` part: whether the parts after it act on a creature of type `kind` with `hp` hit points now
    /// (None: another part).
    /// Whether the parts after this one hang on something new: whom they act on, or another save.
    pub fn gates(&self) -> bool {
        matches!(self, SpellPart::Only { .. } | SpellPart::OnSave | SpellPart::ThenSave { .. })
    }

    pub fn admits(&self, kind: &str, hp: i32) -> Option<bool> {
        let SpellPart::Only { types, not, hp_at_most, hp_over, .. } = self else { return None };
        let typed = types.is_empty() || type_matches(kind, types) != *not;
        Some(typed && (*hp_at_most == 0 || hp <= *hp_at_most as i32) && (*hp_over == 0 || hp > *hp_over as i32))
    }
}

/// Whether creature type `kind` (`dragon (chromatic)`, `Undead`) is one of `types` (`dragon`, `undead`): one of
/// them is a word of it, in any case.
pub fn type_matches(kind: &str, types: &[String]) -> bool {
    let kind = kind.to_ascii_lowercase();
    let words: Vec<&str> = kind.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    types.iter().any(|t| {
        let t = t.trim().to_ascii_lowercase();
        // (A plural names the type too: "fiends", "undead".)
        words.iter().any(|w| *w == t || format!("{w}s") == t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SRD 5.2.1's new spell parts read from a definition file with their defaults, and say
    /// how a spell is aimed and used again.
    #[test]
    fn new_spell_parts_read_with_their_defaults() {
        let parts: Vec<SpellPart> = ron::from_str("[WeaponAttack, Repeat(), Repeat(ability: Some(Con), then: Some(Unconscious), damage: true), Again(casting: Bonus), Again(casting: Action, at_once: true, feet: 60), Drain]").unwrap();
        assert_eq!(parts[1], SpellPart::Repeat { ability: None, then: None, damage: false, of: 0, start: false, kept: false, hurt: false, no_turns: false, by_level: Vec::new(), damage_type: None, no_save: false, skill: String::new(), dc: 0 });
        assert_eq!(parts[2], SpellPart::Repeat { ability: Some(crate::srd::Ability::Con), then: Some(crate::srd::conditions::Condition::Unconscious), damage: true, of: 0, start: false, kept: false, hurt: false, no_turns: false, by_level: Vec::new(), damage_type: None, no_save: false, skill: String::new(), dc: 0 });
        assert_eq!(parts[3], SpellPart::Again { casting: SpellCast::Bonus, at_once: false, feet: 0, one_at_a_time: false, when_down: false, same_turn: false });
        let mut d = SpellDef::fresh("true-strike");
        d.range = SpellRange::Caster;
        d.parts = vec![SpellPart::WeaponAttack];
        // (True Strike: Self, but at a foe in the weapon's reach.)
        assert!(!d.self_only() && d.offensive());
        d.parts = vec![SpellPart::Buff { buff: crate::srd::conditions::Buff::Haste, on_caster: false, rounds: 0, until: Default::default(), by_slot: Vec::new() }];
        assert!(d.self_only());
        assert_eq!(d.again(), None);
        d.parts.push(parts[4].clone());
        assert_eq!(d.again(), Some((SpellCast::Action, true, 60)));
        assert_eq!(SpellCast::AfterHit.label(), "1 bonus action, after a melee hit");
        let cast: SpellCast = ron::from_str("AfterHit").unwrap();
        assert_eq!(cast, SpellCast::AfterHit);
    }

    /// A spell's modes: the parts before the first mode act in every mode, a mode's own only in it, its damage of
    /// the mode's type and its range the mode's.
    #[test]
    fn a_spell_is_cast_in_one_of_its_modes() {
        let parts: Vec<SpellPart> = ron::from_str(r#"[Attack(ranged: true), Damage(by_level: [(1, "3d8")], damage_type: Some(Fire)), Mode(name: "Acid", damage_type: Some(Acid)), Mode(name: "Cold", damage_type: Some(Cold), range: Some(Touch)), Condition(condition: Restrained, rounds: 1)]"#).unwrap();
        let mut d = SpellDef::fresh("orb");
        d.parts = parts;
        assert_eq!(d.modes(), vec!["Acid", "Cold"]);
        let acid = d.in_mode(0);
        assert_eq!(acid.parts.len(), 2, "the shared parts alone: {:?}", acid.parts);
        assert!(matches!(acid.parts[1], SpellPart::Damage { damage_type: Some(crate::srd::DamageType::Acid), .. }));
        let cold = d.in_mode(1);
        assert_eq!(cold.parts.len(), 3);
        assert_eq!(cold.range, SpellRange::Touch);
        assert_eq!(cold.parts[2], SpellPart::Condition { condition: crate::srd::conditions::Condition::Restrained, on_fail: true, rounds: 1, until: Default::default() });
        assert_eq!(d.in_mode(7).parts, acid.parts, "a mode past the last: the first");
        let plain = SpellDef::fresh("plain");
        assert_eq!(plain.in_mode(1), plain, "no modes: the spell itself");
    }

    /// `Only`: the whole spell restricted to creature types by its first part, sections by type and hit points.
    #[test]
    fn only_parts_gate_by_creature_type_and_hit_points() {
        let mut d = SpellDef::fresh("smite");
        d.parts = ron::from_str(r#"[Damage(by_level: [(1, "2d8")]), Only(types: ["fiend", "undead"]), Damage(by_level: [(1, "1d8")]), Only(hp_at_most: 30), Kill(hp: 20)]"#).unwrap();
        assert_eq!(d.only_for(), None, "not its first part: the spell is for everyone");
        assert_eq!(d.parts_for("undead", 50), vec![true, false, true, false, false]);
        assert_eq!(d.parts_for("humanoid (goblinoid)", 25), vec![true, false, false, false, true]);
        assert!(type_matches("Dragon (Chromatic)", &["dragon".into()]) && type_matches("fiend (devil)", &["Fiends".into()]) && !type_matches("monstrosity", &["beast".into()]));
        let mut f = SpellDef::fresh("friend");
        f.parts = ron::from_str(r#"[Only(types: ["beast"]), Save(ability: Wis, half: false)]"#).unwrap();
        assert!(f.allows_type("Beast") && !f.allows_type("humanoid"));
        f.parts[0] = SpellPart::Only { types: vec!["undead".into()], not: true, hp_at_most: 0, hp_over: 0, up_to_size: None, held: false };
        assert!(f.allows_type("beast") && !f.allows_type("undead"));
        let k: SpellPart = ron::from_str("Kill(hp: 100)").unwrap();
        assert_eq!(k, SpellPart::Kill { hp: 100, falls: false });
        let p: SpellPart = ron::from_str("Push(feet: 10)").unwrap();
        assert_eq!(p, SpellPart::Push { feet: 10, toward: false, per_mod: 0 });
        let b: SpellPart = ron::from_str("Buff(buff: Detect(what: [\"magic\"]), on_caster: true)").unwrap();
        assert!(matches!(b, SpellPart::Buff { on_caster: true, .. }));
    }

    #[test]
    fn areas_cover_their_tiles() {
        let caster = (0, 0);
        // A 20 ft sphere: 4 tiles around the point, round.
        let sphere = Area { shape: Shape::Sphere, feet: 20, width: 0 }.tiles(caster, (10, 10));
        assert!(sphere.contains(&(10, 10)) && sphere.contains(&(14, 10)) && sphere.contains(&(10, 6)) && !sphere.contains(&(14, 14)) && !sphere.contains(&(15, 10)));
        // A 15 ft cube: 3 x 3 tiles on the point.
        let cube = Area { shape: Shape::Cube, feet: 15, width: 0 }.tiles(caster, (5, 5));
        assert_eq!(cube.len(), 9);
        assert!(cube.contains(&(4, 4)) && cube.contains(&(6, 6)));
        // A 15 ft cone toward the east: 3 tiles long, widening, not behind the caster.
        let cone = Area { shape: Shape::Cone, feet: 15, width: 0 }.tiles(caster, (5, 0));
        assert!(cone.contains(&(1, 0)) && cone.contains(&(3, 1)) && cone.contains(&(3, -1)) && !cone.contains(&(-1, 0)) && !cone.contains(&(4, 0)) && !cone.contains(&(1, 2)));
        // A 30 ft line toward the south: 6 tiles, one wide.
        let line = Area { shape: Shape::Line, feet: 30, width: 0 }.tiles(caster, (0, 3));
        assert_eq!(line.len(), 6);
        assert!(line.iter().all(|t| t.0 == 0 && t.1 > 0));
    }

    const EIGHT: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

    /// Whether every tile is reached from the caster's tile through tiles of the area, stepping
    /// only sideways or straight (no gaps a creature could stand in between diagonal tiles).
    fn solid(tiles: &[(i32, i32)]) -> bool {
        let set: std::collections::HashSet<_> = tiles.iter().copied().collect();
        let mut seen = std::collections::HashSet::from([(0, 0)]);
        let mut todo = vec![(0, 0)];
        while let Some((x, y)) = todo.pop() {
            for p in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if set.contains(&p) && seen.insert(p) {
                    todo.push(p);
                }
            }
        }
        seen.len() == set.len() + 1
    }

    /// A line of 10 feet is two tiles wide all along, straight, turned and across a corner; one without a width is one.
    #[test]
    fn a_wide_line_is_two_tiles_wide() {
        for (dx, dy) in EIGHT.into_iter().chain([(7, 3), (-2, 9)]) {
            let tiles = |width: u32| Area { shape: Shape::Line, feet: 60, width }.tiles((0, 0), (dx, dy));
            let (one, two) = (tiles(0), tiles(10));
            assert_eq!((one.len(), tiles(5).len(), two.len()), (12, 12, 24), "{dx},{dy}");
            let all: std::collections::HashSet<_> = two.iter().collect();
            assert!(all.len() == 24 && one.iter().all(|t| all.contains(t)) && !all.contains(&(0, 0)), "{dx},{dy}: {two:?}");
        }
    }

    /// What a big creature breathes starts at the edge of its space, on the side it breathes to, and holds none of the space;
    /// what lies around it reaches as far from every side.
    #[test]
    fn a_big_casters_area_starts_at_the_edge_of_its_space() {
        let spell = |shape: Shape, feet: u32| SpellDef { area: Some(Area { shape, feet, width: 0 }), range: SpellRange::Caster, ..SpellDef::fresh("breath") };
        // (A dragon three tiles across, its space 10..=12.)
        let inside = |t: &(i32, i32)| (10..=12).contains(&t.0) && (10..=12).contains(&t.1);
        let line = spell(Shape::Line, 60);
        assert_eq!(line.area_tiles_from((10, 10), 3, (0, 11)), (1..=12).map(|i| (10 - i, 11)).collect::<Vec<_>>());
        assert_eq!(line.area_tiles_from((10, 10), 3, (20, 12)), (1..=12).map(|i| (12 + i, 12)).collect::<Vec<_>>());
        for d in [&line, &spell(Shape::Cone, 60), &spell(Shape::Sphere, 10), &spell(Shape::Cube, 15)] {
            for at in [(0, 0), (11, 0), (30, 13), (12, 25), (9, 11)] {
                let tiles = d.area_tiles_from((10, 10), 3, at);
                assert!(!tiles.is_empty() && !tiles.iter().any(inside), "{:?} at {at:?}: {tiles:?}", d.area);
            }
        }
        let around = spell(Shape::Sphere, 10).area_tiles_from((10, 10), 3, (11, 11));
        assert!([(8, 11), (14, 11), (11, 8), (11, 14)].iter().all(|t| around.contains(t)) && !around.contains(&(7, 11)) && !around.contains(&(15, 11)), "{around:?}");
        // (Somebody who stands between its feet is caught when it is aimed at, and what lies beyond.)
        let under = line.area_tiles_from((10, 10), 3, (10, 11));
        assert!(under.contains(&(10, 11)) && under.contains(&(9, 11)), "{under:?}");
        // (For a caster of one tile nothing changes.)
        for d in [&line, &spell(Shape::Sphere, 10)] {
            assert_eq!(d.area_tiles_from((3, 3), 1, (9, 5)), d.area_tiles((3, 3), (9, 5)));
        }
    }

    #[test]
    fn cones_are_solid_and_as_large_in_every_direction() {
        for feet in [15, 30, 60] {
            let n = (feet / 5) as i32;
            let cone = Area { shape: Shape::Cone, feet, width: 0 };
            let straight = cone.tiles((0, 0), (1, 0));
            // Straight ahead: the tiles whose middle lies in the cone, as before 0.36.
            let by_middle: Vec<(i32, i32)> = (1..=n).flat_map(|x| (-n..=n).map(move |y| (x, y))).filter(|&(x, y)| y.abs() as f32 <= x as f32 * 0.5 + 0.5).collect();
            let mut s = straight.clone();
            s.sort();
            assert_eq!(s, by_middle, "{feet} ft straight");
            assert_eq!(straight.len(), [11, 30, 96][[15, 30, 60].iter().position(|f| *f == feet).unwrap()]);
            for (dx, dy) in EIGHT {
                // (Aimed at a tile next to the caster or far away: the same.)
                let hit = cone.tiles((0, 0), (dx, dy));
                let mut far = cone.tiles((0, 0), (dx * 9, dy * 9));
                let mut near = hit.clone();
                near.sort();
                far.sort();
                assert_eq!(near, far, "{feet} ft toward {dx},{dy}");
                assert!(!hit.contains(&(0, 0)), "{feet} ft toward {dx},{dy}: not the caster's tile");
                assert!(solid(&hit), "{feet} ft toward {dx},{dy} has gaps: {hit:?}");
                assert!(hit.len().abs_diff(straight.len()) <= 2, "{feet} ft toward {dx},{dy}: {} tiles, straight {}", hit.len(), straight.len());
                // Symmetrical about the aim: mirrored across it, the same tiles.
                let mirror = |(x, y): (i32, i32)| if dx != 0 && dy != 0 { (y * dx * dy, x * dx * dy) } else if dx == 0 { (-x, y) } else { (x, -y) };
                assert!(hit.iter().all(|t| hit.contains(&mirror(*t))), "{feet} ft toward {dx},{dy} is lopsided: {hit:?}");
                // Widening: further along the aim never fewer tiles across (by more than the
                // one a diagonal's rows of odd and even length differ by).
                assert!(hit.iter().all(|t| t.0 * dx + t.1 * dy > 0), "{feet} ft toward {dx},{dy}: something beside or behind the caster");
                let rows = |t: &(i32, i32)| (t.0 * dx + t.1 * dy) as usize;
                let mut count = vec![0usize; 2 * n as usize + 2];
                hit.iter().for_each(|t| count[rows(t)] += 1);
                for k in 2..=n as usize {
                    assert!(count[k] + 1 >= count[k - 1], "{feet} ft toward {dx},{dy} narrows at {k}: {count:?}");
                }
            }
            // Aims in between: solid too.
            for aim in [(2, 1), (3, 1), (1, 2), (-3, 2), (5, -2)] {
                let hit = cone.tiles((0, 0), aim);
                assert!(solid(&hit) && hit.len().abs_diff(straight.len()) <= 4, "{feet} ft toward {aim:?}: {} tiles {hit:?}", hit.len());
            }
        }
        // Burning Hands along a diagonal: 11 or 12 tiles where the old shape gave 8.
        assert!(Area { shape: Shape::Cone, feet: 15, width: 0 }.tiles((4, 4), (5, 5)).len() >= 11);
    }

    #[test]
    fn lines_have_no_gaps_in_any_direction() {
        for feet in [15, 30, 100] {
            let n = (feet / 5) as i32;
            let line = Area { shape: Shape::Line, feet, width: 0 };
            assert_eq!(line.tiles((0, 0), (1, 0)), (1..=n).map(|x| (x, 0)).collect::<Vec<_>>());
            for aim in EIGHT.into_iter().chain([(2, 1), (3, 1), (-1, 3), (4, -3)]) {
                let hit = line.tiles((0, 0), aim);
                // One tile wide, as many tiles as straight ahead, each touching the one before
                // (the first the caster's tile), never the caster's own.
                assert_eq!(hit.len(), n as usize, "{feet} ft toward {aim:?}: {hit:?}");
                let mut before = (0, 0);
                for &(x, y) in &hit {
                    assert!((x - before.0).abs().max((y - before.1).abs()) == 1, "{feet} ft toward {aim:?} has a gap: {hit:?}");
                    before = (x, y);
                }
                // Mirrored aims give mirrored lines.
                let mirrored: Vec<_> = line.tiles((0, 0), (-aim.0, aim.1)).into_iter().map(|(x, y)| (-x, y)).collect();
                assert_eq!(hit, mirrored, "{feet} ft toward {aim:?}");
            }
        }
        // Along a diagonal: the diagonal's tiles alone.
        assert_eq!(Area { shape: Shape::Line, feet: 15, width: 0 }.tiles((0, 0), (1, 1)), vec![(1, 1), (2, 2), (3, 3)]);
    }

    #[test]
    fn dice_by_level_take_the_highest_reached() {
        let by = vec![(1, "1d10".to_string()), (5, "2d10".to_string()), (11, "3d10".to_string())];
        assert_eq!((dice_at(&by, 1), dice_at(&by, 4), dice_at(&by, 5), dice_at(&by, 20)), (Some("1d10"), Some("1d10"), Some("2d10"), Some("3d10")));
        assert_eq!(dice_at(&[(3, "8d6".to_string())], 1), Some("8d6"), "below every entry: the first");
        assert_eq!(dice_at(&[], 3), None);
        // A new spell round-trips through its file.
        let mut d = SpellDef::fresh("x");
        d.parts = vec![SpellPart::Save { ability: crate::srd::Ability::Wis, half: false, fought: false }, SpellPart::Condition { condition: crate::srd::conditions::Condition::Frightened, on_fail: true, rounds: 0, until: Default::default() }];
        d.area = Some(Area { shape: Shape::Cone, feet: 30, width: 0 });
        let back: SpellDef = ron::from_str(&ron::to_string(&d).unwrap()).unwrap();
        assert_eq!((back.parts, back.area, back.level), (d.parts, d.area, d.level));
    }

    #[test]
    fn old_skill_settings_still_load() {
        let s: SkillSettings = ron::from_str("(enabled: true, magic: true, start_points: 3, max_mana: 30, mana_regen: 0.5)").unwrap();
        assert_eq!(s, SkillSettings { magic: true });
    }

    #[test]
    fn an_hp_pool_takes_the_weakest_first() {
        assert_eq!(crate::skills::hp_pool_pick(vec![(15, "orc"), (7, "goblin"), (5, "rat"), (30, "ogre")], 22), vec!["rat", "goblin"]);
        assert!(crate::skills::hp_pool_pick(vec![(15, "orc")], 14).is_empty());
    }

    /// A summon's numbers grow with the slot (Find Steed, Giant Insect, Summon Dragon, Animate Objects), and a
    /// Travel part reads with its defaults.
    #[test]
    fn a_scaled_summon_grows_with_the_slot() {
        let parts: Vec<SpellPart> = ron::from_str(r#"[Summon(creature: "steed", count: 1, scale: Some((ac: 1, hp: 10, damage: 1, spell_attack: true, half_level_attacks: true))), Travel(), Travel(marked: true), Travel(places: [(map: "town", spawn: "gate")])]"#).unwrap();
        let SpellPart::Summon { scale: Some(sc), .. } = &parts[0] else { panic!("a scale") };
        assert_eq!(parts[1], SpellPart::Travel { places: vec![], mark: false, marked: false });
        assert_eq!(parts[2], SpellPart::Travel { places: vec![], mark: false, marked: true });
        let SpellPart::Travel { places, .. } = &parts[3] else { panic!("a place") };
        assert_eq!((places[0].map.as_str(), places[0].spawn.as_str(), places[0].name.as_str()), ("town", "gate", ""));
        let mut b = crate::srd::StatBlock { ac: 12, hp: 25, ..Default::default() };
        b.attacks.push(crate::srd::statblock::StatAttack { name: "Slam".into(), bonus: 4, dice: "1d8+2".into(), ..Default::default() });
        let at_own = {
            let mut x = b.clone();
            sc.apply(&mut x, 2, 2, 7, 15);
            x
        };
        assert_eq!((at_own.ac, at_own.hp, at_own.attacks[0].bonus, at_own.attacks[0].dice.as_str(), at_own.multiattack), (12, 25, 7, "1d8+2", 1));
        sc.apply(&mut b, 2, 4, 7, 15);
        assert_eq!((b.ac, b.hp, b.attacks[0].dice.as_str(), b.multiattack), (14, 45, "1d8+2+2", 2));
        let animate = SummonScale { dice: "1d4".into(), count_is_modifier: true, ..Default::default() };
        let mut slam = crate::srd::StatBlock::default();
        slam.attacks.push(crate::srd::statblock::StatAttack { dice: "1d4+3".into(), ..Default::default() });
        animate.apply(&mut slam, 5, 7, 7, 15);
        assert_eq!(slam.attacks[0].dice, "1d4+3+1d4+1d4");
        assert_eq!(animate.count(1, 5, 7, 4), 4);
        assert_eq!(animate.count(1, 5, 7, -1), 1);
        assert_eq!(SummonScale { count: 1, ..Default::default() }.count(1, 3, 5, 0), 3);
    }

    /// The pieces of the last later spells read with their defaults: a burst round the target (Ice Knife), turns in
    /// a row (Time Stop), a spell-made object (a cage, a passable wall, a moving one); a travel spell hops in a fight,
    /// anywhere with a range of Self, and a wall or cage is aimed at an empty tile.
    #[test]
    fn the_last_spell_pieces_read_with_their_defaults() {
        let parts: Vec<SpellPart> = ron::from_str(r#"[Burst(ability: Dex, feet: 5, by_level: [(1, "2d6")]), ExtraTurns(dice: "1d4+1"), Lasting(effect: (prop: "force_bars", cage: true)), Lasting(effect: (wall: true, passable: true)), Lasting(effect: (wall: true, moves: 50))]"#).unwrap();
        assert_eq!(parts[0], SpellPart::Burst { ability: crate::srd::Ability::Dex, feet: 5, by_level: vec![(1, "2d6".into())], damage_type: None, half: false });
        assert_eq!(parts[1], SpellPart::ExtraTurns { dice: "1d4+1".into() });
        let SpellPart::Lasting { effect } = &parts[2] else { panic!("a cage") };
        assert!(effect.cage && effect.prop == "force_bars" && !effect.wall && !effect.passable && effect.moves == 0);
        let SpellPart::Lasting { effect } = &parts[4] else { panic!("a moving wall") };
        assert!(effect.wall && effect.moves == 50 && !effect.passable && effect.prop.is_empty());
        let mut teleport = SpellDef::new("teleport", "Teleport", "", "");
        teleport.parts = vec![SpellPart::Travel { places: vec![], mark: false, marked: false }];
        teleport.range = SpellRange::Feet(10);
        assert!(teleport.hops() && !teleport.hops_anywhere());
        teleport.range = SpellRange::Caster;
        assert!(teleport.hops_anywhere());
        // (Word of Recall's marking mode doesn't move anyone.)
        teleport.parts = vec![SpellPart::Travel { places: vec![], mark: true, marked: false }];
        assert!(!teleport.hops());
        let mut cage = SpellDef::new("forcecage", "Forcecage", "", "");
        assert!(!cage.aims_at_tile());
        cage.parts = vec![parts[2].clone()];
        assert!(cage.aims_at_tile());
    }
}
