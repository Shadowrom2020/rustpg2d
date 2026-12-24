//! The SRD 5.2.1's *Traps*: what finds one (a passive or rolled Perception or Investigation against
//! its DC), what disarms it (DEX with Thieves' Tools; DC 1: a trip wire cut, a spike wedged, no
//! check), and what it does when it springs (an attack roll or a saving throw, damage, a condition,
//! a fall), its sample traps with their numbers by the hero's level (*At Higher Levels*). Zones
//! (`ZoneKind::Trap`) and props (`PropDef::trap`) carry them; the runtime runs them
//! (`runtime/traps.rs`).

use serde::{Deserialize, Serialize};

use super::{Ability, Condition, ConditionSpec, DamageType};

/// What finds a trap: looking (a tripwire, a pit's cover) or studying (a pressure plate, a lock).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Detect {
    #[default]
    Perception,
    Investigation,
}

impl Detect {
    pub fn skill(self) -> &'static str {
        match self {
            Detect::Perception => "perception",
            Detect::Investigation => "investigation",
        }
    }
}

/// A saving throw against a trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TrapSave {
    pub ability: Ability,
    pub dc: i32,
    /// Half the damage on a success (else none).
    #[serde(default)]
    pub half: bool,
}

/// How long a trap that resets *Again* waits: the start of the next turn (a round of 6 seconds), in
/// game hours.
pub const AGAIN_AFTER_HOURS: f64 = 6.0 / 3600.0;

/// When a sprung trap is armed again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Reset {
    /// Sprung for good.
    #[default]
    Once,
    /// Armed again after this many game hours.
    After { hours: f32 },
    /// Armed again at the start of the next turn (a round later: the Fire-Casting Statue); `times` =
    /// how often it springs in all (0 = no limit; the Poisoned Darts: 3).
    Again { times: u32 },
}

/// A trap (a zone's or a prop's).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct TrapSpec {
    /// Which of the SRD's sample traps it started from ("" = made by hand; for the editor).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preset: String,
    /// The DC that finds it (0 = it can't be found).
    pub detect_dc: i32,
    pub detect: Detect,
    /// The DEX (Thieves' Tools) DC that disarms it (0 = it can't be disarmed; 1 = no check and no
    /// tools: a trip wire cut, an Iron Spike wedged under a plate or a lid).
    pub disarm_dc: i32,
    /// An attack roll against the hero's AC with this bonus (0 = no attack: a save or nothing).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub attack: i32,
    /// A saving throw.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save: Option<TrapSave>,
    /// Damage dice ("4d10"; "" = none) and its type.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage: String,
    /// Dice of how many times the damage is rolled ("1d3": the Poisoned Darts' darts; "" = once).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub times: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<DamageType>,
    /// A second roll after a hit (the darts' and the needle's poison): a save, its damage, its type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then_save: Option<TrapSave>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub then_damage: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then_type: Option<DamageType>,
    /// A condition on a hit or a failed save (a net's restrained, a needle's poisoned).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<ConditionSpec>,
    /// A fall of this many feet (a pit: 1d6 per 10 ft, prone).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub fall_ft: u32,
    /// The line shown when it springs ("" = "A trap!").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub reset: Reset,
    /// Its save DC, damage and depth follow the hero's level by its preset's table (SRD 5.2.1,
    /// *At Higher Levels*: levels 1-4 as written, 5-10, 11-16, 17-20); off = as written here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scales: bool,
}

impl Default for TrapSpec {
    fn default() -> Self {
        TrapSpec {
            preset: String::new(),
            detect_dc: 15,
            detect: Detect::Perception,
            disarm_dc: 15,
            attack: 0,
            save: None,
            damage: String::new(),
            times: String::new(),
            damage_type: None,
            then_save: None,
            then_damage: String::new(),
            then_type: None,
            condition: None,
            fall_ft: 0,
            text: String::new(),
            reset: Reset::Once,
            scales: false,
        }
    }
}

/// The SRD 5.2.1's example traps: id and name (the ids keep their older names where only the name
/// changed: `fire_statue` is the Fire-Casting Statue, `poison_darts` the Poisoned Darts,
/// `poison_needle` the Poisoned Needle, `rolling_sphere` the Rolling Stone).
pub const PRESETS: [(&str, &str); 8] = [
    ("collapsing_roof", "Collapsing roof"),
    ("falling_net", "Falling net"),
    ("fire_statue", "Fire-casting statue"),
    ("hidden_pit", "Hidden pit"),
    ("poison_darts", "Poisoned darts"),
    ("poison_needle", "Poisoned needle"),
    ("rolling_sphere", "Rolling stone"),
    ("spiked_pit", "Spiked pit"),
];

/// How dangerous a trap is for heroes of its levels (SRD 5.2.1, *Severity and Levels*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Unlikely to seriously harm heroes of its levels.
    Nuisance,
    /// Can grievously harm heroes of its levels.
    Deadly,
}

/// The band of levels a trap's numbers are for: 0 = 1-4, 1 = 5-10, 2 = 11-16, 3 = 17-20.
pub fn level_band(level: u32) -> usize {
    match level {
        0..=4 => 0,
        5..=10 => 1,
        11..=16 => 2,
        _ => 3,
    }
}

impl TrapSpec {
    /// One of the SRD 5.2.1's example traps (`PRESETS`) as written for levels 1-4 (the Rolling
    /// Stone: 11-16), `None` for an unknown id. Those with a table of higher levels scale.
    pub fn preset(id: &str) -> Option<TrapSpec> {
        let save = |ability, dc, half| Some(TrapSave { ability, dc, half });
        let base = TrapSpec { preset: id.into(), ..Default::default() };
        Some(match id {
            "collapsing_roof" => TrapSpec { detect_dc: 11, disarm_dc: 1, save: save(Ability::Dex, 13, true), damage: "2d10".into(), damage_type: Some(DamageType::Bludgeoning), text: "The roof collapses!".into(), scales: true, ..base },
            "falling_net" => TrapSpec { detect_dc: 11, disarm_dc: 1, save: save(Ability::Dex, 10, false), condition: Some(ConditionSpec::new(Condition::Restrained, 12.0)), text: "A net drops on you!".into(), scales: true, ..base },
            "fire_statue" => TrapSpec {
                detect_dc: 15,
                disarm_dc: 15,
                save: save(Ability::Dex, 15, true),
                damage: "2d10".into(),
                damage_type: Some(DamageType::Fire),
                text: "Fire roars from the statue!".into(),
                reset: Reset::Again { times: 0 },
                scales: true,
                ..base
            },
            "hidden_pit" => TrapSpec { detect: Detect::Investigation, disarm_dc: 1, fall_ft: 10, text: "The floor gives way!".into(), scales: true, ..base },
            "poison_darts" => TrapSpec {
                disarm_dc: 1,
                save: save(Ability::Dex, 13, false),
                damage: "1d6".into(),
                times: "1d3".into(),
                damage_type: Some(DamageType::Poison),
                text: "Darts shoot from the walls!".into(),
                reset: Reset::Again { times: 3 },
                scales: true,
                ..base
            },
            "poison_needle" => TrapSpec {
                save: save(Ability::Con, 11, true),
                damage: "1d10".into(),
                damage_type: Some(DamageType::Poison),
                condition: Some(ConditionSpec::new(Condition::Poisoned, 3600.0)),
                text: "A needle pricks your hand!".into(),
                scales: true,
                ..base
            },
            "rolling_sphere" => TrapSpec {
                detect: Detect::Investigation,
                disarm_dc: 1,
                save: save(Ability::Dex, 15, false),
                damage: "10d10".into(),
                damage_type: Some(DamageType::Bludgeoning),
                condition: Some(ConditionSpec::new(Condition::Prone, 6.0)),
                text: "A stone rolls at you!".into(),
                ..base
            },
            "spiked_pit" => TrapSpec { detect: Detect::Investigation, disarm_dc: 1, damage: "2d8".into(), damage_type: Some(DamageType::Piercing), fall_ft: 10, text: "The floor gives way onto spikes!".into(), scales: true, ..base },
            _ => return None,
        })
    }

    /// How dangerous preset `id` is for heroes of its levels (`None` for a trap made by hand).
    pub fn severity(id: &str) -> Option<Severity> {
        match id {
            "falling_net" | "hidden_pit" | "poison_needle" => Some(Severity::Nuisance),
            "collapsing_roof" | "fire_statue" | "poison_darts" | "rolling_sphere" | "spiked_pit" => Some(Severity::Deadly),
            _ => None,
        }
    }

    /// The trap as it springs on a hero of `level`: a scaling preset takes its table's save DC,
    /// damage and depth (SRD 5.2.1, *At Higher Levels*); anything else stays as written.
    pub fn at_level(&self, level: u32) -> TrapSpec {
        let band = level_band(level);
        if !self.scales || band == 0 {
            return self.clone();
        }
        let mut t = self.clone();
        let dc = |t: &mut TrapSpec, dcs: [i32; 3]| {
            if let Some(s) = &mut t.save {
                s.dc = dcs[band - 1];
            }
        };
        match self.preset.as_str() {
            "collapsing_roof" => {
                t.damage = ["4d10", "10d10", "18d10"][band - 1].into();
                dc(&mut t, [15, 17, 19]);
            }
            "falling_net" => dc(&mut t, [12, 14, 16]),
            "fire_statue" => t.damage = ["4d10", "10d10", "18d10"][band - 1].into(),
            "hidden_pit" => t.fall_ft = [30, 60, 120][band - 1],
            "spiked_pit" => {
                t.fall_ft = [30, 60, 120][band - 1];
                t.damage = ["3d8", "8d8", "13d8"][band - 1].into();
            }
            "poison_darts" => t.damage = ["2d6", "4d6", "7d6"][band - 1].into(),
            "poison_needle" => {
                t.damage = ["2d10", "4d10", "10d10"][band - 1].into();
                dc(&mut t, [13, 15, 17]);
            }
            _ => {}
        }
        t
    }

    /// Damage after a save: all on a failure, half (rounded down) or none on a success.
    pub fn after_save(rolled: i32, saved: bool, half: bool) -> i32 {
        match (saved, half) {
            (false, _) => rolled,
            (true, true) => rolled / 2,
            (true, false) => 0,
        }
    }
}

/// A trap's state in a save game (`WorldState.maps.traps`, by `map/uid`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct TrapState {
    /// The hero noticed it.
    pub found: bool,
    pub disarmed: bool,
    /// When it last sprang (game hours; None = never).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprung_at: Option<f64>,
    /// How often it sprang (`Reset::Again`'s limit).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub sprung: u32,
    /// A failed disarming waits until then (game hours).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<f64>,
}

impl TrapState {
    /// Whether it springs now (not disarmed; not sprung, or reset since).
    pub fn armed(&self, reset: Reset, now: f64) -> bool {
        if self.disarmed {
            return false;
        }
        match (self.sprung_at, reset) {
            (None, _) => true,
            (Some(_), Reset::Once) => false,
            (Some(t), Reset::After { hours }) => now - t >= hours as f64,
            // (Again at the start of the next turn: a round, six seconds of game time, after it sprang.)
            (Some(t), Reset::Again { times }) => now - t >= AGAIN_AFTER_HOURS && (times == 0 || self.sprung < times),
        }
    }

    /// `traps=`'s word.
    pub fn word(&self, reset: Reset, now: f64) -> &'static str {
        if self.disarmed {
            "disarmed"
        } else if !self.armed(reset, now) {
            "sprung"
        } else if self.found {
            "found"
        } else {
            "armed"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traps_by_the_srd() {
        for (id, _) in PRESETS {
            assert!(TrapSpec::preset(id).is_some(), "{id}");
        }
        // SRD 5.2.1, *Example Traps*, levels 1-4.
        let darts = TrapSpec::preset("poison_darts").unwrap();
        assert_eq!((darts.attack, darts.save.map(|s| (s.dc, s.half)), darts.damage.as_str(), darts.times.as_str(), darts.reset), (0, Some((13, false)), "1d6", "1d3", Reset::Again { times: 3 }));
        let pit = TrapSpec::preset("hidden_pit").unwrap();
        assert_eq!((pit.fall_ft, pit.detect, pit.detect_dc), (10, Detect::Investigation, 15));
        let roof = TrapSpec::preset("collapsing_roof").unwrap();
        assert_eq!((roof.save.map(|s| s.dc), roof.damage.as_str(), roof.detect_dc), (Some(13), "2d10", 11));
        let needle = TrapSpec::preset("poison_needle").unwrap();
        assert_eq!((needle.save.map(|s| (s.ability, s.dc, s.half)), needle.damage.as_str()), (Some((Ability::Con, 11, true)), "1d10"));
        assert_eq!(TrapSpec::preset("fire_statue").unwrap().save.map(|s| s.dc), Some(15));
        let spiked = TrapSpec::preset("spiked_pit").unwrap();
        assert_eq!((spiked.fall_ft, spiked.damage.as_str()), (10, "2d8"));
        assert_eq!(TrapSpec::severity("hidden_pit"), Some(Severity::Nuisance));
        assert_eq!(TrapSpec::severity("spiked_pit"), Some(Severity::Deadly));
        // At higher levels: the tables of *At Higher Levels*.
        assert_eq!([level_band(1), level_band(4), level_band(5), level_band(10), level_band(11), level_band(17), level_band(20)], [0, 0, 1, 1, 2, 3, 3]);
        assert_eq!(roof.at_level(3), roof);
        let r = roof.at_level(12);
        assert_eq!((r.damage.as_str(), r.save.map(|s| s.dc)), ("10d10", Some(17)));
        assert_eq!(pit.at_level(18).fall_ft, 120);
        let n = needle.at_level(7);
        assert_eq!((n.damage.as_str(), n.save.map(|s| s.dc)), ("2d10", Some(13)));
        assert_eq!(darts.at_level(20).damage, "7d6");
        assert_eq!(TrapSpec::preset("falling_net").unwrap().at_level(15).save.map(|s| s.dc), Some(14));
        // A trap made by hand doesn't scale.
        let own = TrapSpec { damage: "1d4".into(), ..Default::default() };
        assert_eq!(own.at_level(20), own);
        assert_eq!(TrapSpec::preset("needle_in_a_haystack"), None);
        assert_eq!([TrapSpec::after_save(21, false, true), TrapSpec::after_save(21, true, true), TrapSpec::after_save(21, true, false)], [21, 10, 0]);
        // Armed, sprung, reset.
        let mut s = TrapState::default();
        assert!(s.armed(Reset::Once, 0.0));
        s.sprung_at = Some(10.0);
        assert!(!s.armed(Reset::Once, 100.0));
        assert!(!s.armed(Reset::After { hours: 8.0 }, 17.0) && s.armed(Reset::After { hours: 8.0 }, 18.0));
        s.disarmed = true;
        assert_eq!(s.word(Reset::After { hours: 8.0 }, 50.0), "disarmed");
        // Armed again at the next turn (a round later), up to its number of times in all.
        let mut d = TrapState { sprung_at: Some(1.0), sprung: 2, ..Default::default() };
        let next = 1.0 + AGAIN_AFTER_HOURS;
        assert!(!d.armed(Reset::Again { times: 3 }, 1.0) && d.armed(Reset::Again { times: 3 }, next));
        d.sprung = 3;
        assert!(!d.armed(Reset::Again { times: 3 }, next) && d.armed(Reset::Again { times: 0 }, next));
        // Files keep only what differs; old files without traps load.
        let text = ron::to_string(&darts).unwrap();
        assert_eq!(ron::from_str::<TrapSpec>(&text).unwrap(), darts);
        assert_eq!(ron::from_str::<TrapState>("()").unwrap(), TrapState::default());
    }
}
