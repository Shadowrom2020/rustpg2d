//! The SRD 5.2.1's *Magical Contagions* (`defs/diseases.ron`, the editor's *Contagions*): what a
//! contagion does once its effects show (exhaustion, no natural healing, a shrinking hit point
//! maximum, a condition such as Sight Rot's blindness, a fit when hurt) and how it is fought off:
//! saves after long rests or daily at dawn, until it ends. The hero catches them
//! (`CharacterState::diseases`); the runtime runs them (`runtime/diseases.rs`). The file and the
//! code keep the older word *disease*.

use serde::{Deserialize, Serialize};

use crate::srd::{Ability, Condition, DamageType};

/// How a contagion is fought off: a saving throw after each long rest (or daily at dawn: *Saves
/// daily at dawn*).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Course {
    /// No saves: it lasts until something ends it (magic, a remedy, a healer).
    #[default]
    None,
    /// A save: a failure adds an Exhaustion level, a success takes one away; at 0 levels it ends
    /// (Sewer Plague).
    Exhaustion,
    /// It ends after this many successful saves; failures change nothing (Cackle Fever: three).
    Successes { count: u8 },
}

impl Course {
    pub fn label(&self) -> &'static str {
        match self {
            Course::None => "Until ended",
            Course::Exhaustion => "Saves move exhaustion",
            Course::Successes { .. } => "Ends after successful saves",
        }
    }
}

/// A fit when the infected creature is hurt (Cackle Fever's uncontrollable laughter): a save at the
/// contagion's DC, else damage and a condition. Damage of the fit's own type (psychic) doesn't
/// start one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct WhenHurt {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<DamageType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// How long the condition lasts.
    pub seconds: f32,
    /// Only while the creature has an Exhaustion level (Cackle Fever).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exhausted: bool,
}

impl Default for WhenHurt {
    fn default() -> Self {
        WhenHurt { damage: "1d10".into(), damage_type: Some(DamageType::Psychic), condition: Some(Condition::Incapacitated), seconds: 60.0, exhausted: false }
    }
}

/// A magical contagion (SRD 5.2.1; the editor's *Contagions*).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DiseaseDef {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The saving throw against catching it and of its course (DC 0 = none: it is caught).
    pub save: Ability,
    pub dc: i32,
    /// Dice of hours (or days) until its effects show ("" = at once).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub onset: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub onset_days: bool,
    /// Exhaustion levels when its effects show.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub exhaustion: u8,
    /// Long rests don't take its exhaustion away (only its course or its end).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_exhaustion: bool,
    /// No hit points from long rests or hit dice (only magic heals).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_natural_healing: bool,
    /// No hit points from long rests.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_rest_healing: bool,
    /// Half the hit points from hit dice.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub half_hit_dice: bool,
    /// The hit point maximum drops by these dice every 24 hours ("" = never); at 0 the creature
    /// dies.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub max_hp_loss: String,
    /// A condition until it ends (Sight Rot: blinded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Magic that ends its condition ends the contagion too (Sight Rot: Heal, Lesser Restoration).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ends_with_condition: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_hurt: Option<WhenHurt>,
    pub course: Course,
    /// Its saves come daily at dawn (6:00) instead of after each long rest (Sewer Plague).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_dawn: bool,
    /// Days the creature can't catch it again once it ended (Cackle Fever: 365; 0 = none).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub immunity_days: u32,
}

impl Default for DiseaseDef {
    fn default() -> Self {
        DiseaseDef {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            save: Ability::Con,
            dc: 11,
            onset: String::new(),
            onset_days: false,
            exhaustion: 0,
            keeps_exhaustion: false,
            no_natural_healing: false,
            no_rest_healing: false,
            half_hit_dice: false,
            max_hp_loss: String::new(),
            condition: None,
            ends_with_condition: false,
            when_hurt: None,
            course: Course::None,
            at_dawn: false,
            immunity_days: 0,
        }
    }
}

impl DiseaseDef {
    /// A new one as the editor creates it.
    pub fn fresh(id: &str) -> Self {
        DiseaseDef { id: id.into(), name: "New contagion".into(), ..Default::default() }
    }

    /// Hours until its effects show, from a roll of `onset` (`rolled`).
    pub fn onset_hours(&self, rolled: i32) -> f64 {
        if self.onset.is_empty() {
            0.0
        } else if self.onset_days {
            rolled.max(0) as f64 * 24.0
        } else {
            rolled.max(0) as f64
        }
    }
}

/// A contagion the hero has (`CharacterState::diseases`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ActiveDisease {
    pub id: String,
    /// When its effects show (game hours).
    pub onset_at: f64,
    /// Its effects showed (their exhaustion and condition are given).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sick: bool,
    /// The save's DC.
    pub dc: i32,
    /// Successful saves so far (`Course::Successes`).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub successes: u8,
    /// The last dawn its save was made at (`DiseaseDef::at_dawn`; days since the start, from 6:00).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_dawn: Option<i64>,
    /// Hit point maximum lost.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub hp_lost: i32,
    /// When the hit point maximum last dropped (game hours).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_loss: Option<f64>,
}

/// What a save of its course did to a contagion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestOutcome {
    /// Nothing changed (no course, a failed save of `Successes`).
    Stays,
    /// It got better (a success counted, an Exhaustion level less).
    Better,
    /// It got worse (more exhaustion).
    Worse,
    /// It ended.
    Cured,
}

impl ActiveDisease {
    pub fn new(def: &DiseaseDef, onset_at: f64) -> Self {
        ActiveDisease { id: def.id.clone(), onset_at, sick: false, dc: def.dc, successes: 0, last_dawn: None, hp_lost: 0, last_loss: None }
    }

    /// One save of its course (after a long rest, or at dawn): `saved` is the save against
    /// [`Self::dc`], `exhaustion` the creature's level now.
    pub fn rest(&mut self, def: &DiseaseDef, saved: bool, exhaustion: u8) -> RestOutcome {
        if !self.sick {
            return RestOutcome::Stays;
        }
        match (&def.course, saved) {
            (Course::None, _) => RestOutcome::Stays,
            (Course::Exhaustion, true) if exhaustion <= 1 => RestOutcome::Cured,
            (Course::Exhaustion, true) => RestOutcome::Better,
            (Course::Exhaustion, false) => RestOutcome::Worse,
            (Course::Successes { count }, true) => {
                self.successes += 1;
                if self.successes >= (*count).max(1) {
                    RestOutcome::Cured
                } else {
                    RestOutcome::Better
                }
            }
            (Course::Successes { .. }, false) => RestOutcome::Stays,
        }
    }
}

/// The dawn (6:00) of game hour `hours`: days since the start, counted from 6:00 (as charged
/// items' dawn).
pub fn dawn_of(hours: f64) -> i64 {
    ((hours - 6.0) / 24.0).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sewer() -> DiseaseDef {
        DiseaseDef { id: "sewer_plague".into(), dc: 11, onset: "1d4".into(), onset_days: true, exhaustion: 1, keeps_exhaustion: true, half_hit_dice: true, no_rest_healing: true, course: Course::Exhaustion, at_dawn: true, ..Default::default() }
    }

    /// SRD 5.2.1, *Magical Contagions*: Sewer Plague's saves move exhaustion and end it at 0;
    /// Cackle Fever ends after three successful saves.
    #[test]
    fn contagions_run_their_course() {
        let d = sewer();
        assert_eq!(d.onset_hours(3), 72.0);
        let mut a = ActiveDisease::new(&d, 72.0);
        assert_eq!(a.rest(&d, false, 1), RestOutcome::Stays, "no effects yet");
        a.sick = true;
        assert_eq!([a.rest(&d, false, 1), a.rest(&d, true, 2), a.rest(&d, true, 1)], [RestOutcome::Worse, RestOutcome::Better, RestOutcome::Cured]);
        // Cackle Fever: three successes end it; failures count nothing.
        let cackle = DiseaseDef { id: "cackle_fever".into(), dc: 13, course: Course::Successes { count: 3 }, immunity_days: 365, ..Default::default() };
        let mut c = ActiveDisease { sick: true, ..ActiveDisease::new(&cackle, 0.0) };
        assert_eq!(c.rest(&cackle, false, 1), RestOutcome::Stays);
        assert_eq!([c.rest(&cackle, true, 1), c.rest(&cackle, false, 1), c.rest(&cackle, true, 1), c.rest(&cackle, true, 1)], [RestOutcome::Better, RestOutcome::Stays, RestOutcome::Better, RestOutcome::Cured]);
        // A contagion without a course stays.
        let rot = DiseaseDef { id: "sight_rot".into(), condition: Some(Condition::Blinded), ends_with_condition: true, ..Default::default() };
        let mut r = ActiveDisease { sick: true, ..ActiveDisease::new(&rot, 0.0) };
        assert_eq!(r.rest(&rot, true, 0), RestOutcome::Stays);
        // Dawn is 6:00.
        assert_eq!([dawn_of(5.9), dawn_of(6.0), dawn_of(29.9), dawn_of(30.0)], [-1, 0, 0, 1]);
        // Files keep only what differs; an old save without contagions loads.
        let text = ron::to_string(&d).unwrap();
        assert!(!text.contains("immunity_days") && !text.contains("when_hurt"), "{text}");
        assert_eq!(ron::from_str::<DiseaseDef>(&text).unwrap(), d);
        assert_eq!(ron::from_str::<ActiveDisease>("(id: \"x\")").unwrap().successes, 0);
    }
}
