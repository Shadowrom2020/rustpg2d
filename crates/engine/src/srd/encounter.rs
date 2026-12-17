//! Encounters sized for the party: the SRD's experience by challenge rating and the SRD 5.2.1's
//! *XP Budget per Character* table (Low / Moderate / High for levels 1 to 20), summed over the
//! party (the hero and the companions with them, each counted at the hero's level). Encounter
//! zones (`ZoneKind::Encounter`) and world-map encounters pick their group within it.

use serde::{Deserialize, Serialize};

/// How an encounter's group is made: the listed monsters, or a group picked from them within the
/// party's XP budget for one of the SRD 5.2.1's three encounter difficulties.
///
/// Before 0.42 the levels were Easy, Medium, Hard and Deadly with a budget of the engine's own; a
/// file naming them is read as Low (Easy, Medium), Moderate (Hard) and High (Deadly).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Difficulty {
    /// The listed monsters, as many as listed.
    #[default]
    Fixed,
    /// Low: one or two scary moments, but the party should win without losses (some healing may be needed).
    #[serde(alias = "Easy", alias = "Medium")]
    Low,
    /// Moderate: without healing and other resources it could go badly; a weaker hero may be taken out.
    #[serde(alias = "Hard")]
    Moderate,
    /// High: could be lethal for one or more of the party; it takes good tactics and some luck.
    #[serde(alias = "Deadly")]
    High,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Difficulty::Fixed, Difficulty::Low, Difficulty::Moderate, Difficulty::High];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Fixed => "Fixed group",
            Difficulty::Low => "Low",
            Difficulty::Moderate => "Moderate",
            Difficulty::High => "High",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Difficulty::Fixed => "fixed",
            Difficulty::Low => "low",
            Difficulty::Moderate => "moderate",
            Difficulty::High => "high",
        }
    }
}

/// One line of an encounter: a character and how many (with a difficulty: at most how many).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EncounterEntry {
    pub character: String,
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

/// The SRD's experience points by challenge rating.
const XP_BY_CR: [(f32, u32); 34] = [
    (0.0, 10),
    (0.125, 25),
    (0.25, 50),
    (0.5, 100),
    (1.0, 200),
    (2.0, 450),
    (3.0, 700),
    (4.0, 1100),
    (5.0, 1800),
    (6.0, 2300),
    (7.0, 2900),
    (8.0, 3900),
    (9.0, 5000),
    (10.0, 5900),
    (11.0, 7200),
    (12.0, 8400),
    (13.0, 10000),
    (14.0, 11500),
    (15.0, 13000),
    (16.0, 15000),
    (17.0, 18000),
    (18.0, 20000),
    (19.0, 22000),
    (20.0, 25000),
    (21.0, 33000),
    (22.0, 41000),
    (23.0, 50000),
    (24.0, 62000),
    (25.0, 75000),
    (26.0, 90000),
    (27.0, 105000),
    (28.0, 120000),
    (29.0, 135000),
    (30.0, 155000),
];

/// The XP of a challenge rating ("1/4", "2"; between two ratings the lower one's).
pub fn xp_for_cr(cr: f32) -> u32 {
    XP_BY_CR.iter().rev().find(|(c, _)| *c <= cr + 1e-6).map_or(10, |(_, xp)| *xp)
}

/// A challenge rating as the SRD writes it ("1/8", "2") as a number.
pub fn parse_cr(s: &str) -> Option<f32> {
    match s.trim().split_once('/') {
        Some((a, b)) => Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?),
        None => s.trim().parse().ok(),
    }
}

/// The SRD 5.2.1's *XP Budget per Character* (Low, Moderate, High) for party levels 1 to 20.
const BUDGET_PER_CHARACTER: [[u32; 3]; 20] = [
    [50, 75, 100],
    [100, 150, 200],
    [150, 225, 400],
    [250, 375, 500],
    [500, 750, 1100],
    [600, 1000, 1400],
    [750, 1300, 1700],
    [1000, 1700, 2100],
    [1300, 2000, 2600],
    [1600, 2300, 3100],
    [1900, 2900, 4100],
    [2200, 3700, 4700],
    [2600, 4200, 5400],
    [2900, 4900, 6200],
    [3300, 5400, 7800],
    [3800, 6100, 9800],
    [4500, 7200, 11700],
    [5000, 8700, 14200],
    [5500, 10700, 17200],
    [6400, 13200, 22000],
];

/// The XP budget of an encounter of `difficulty` for a party of `members` at the hero's `level`:
/// the table's XP per character times the party (levels past 20 count as 20).
pub fn budget(difficulty: Difficulty, level: u32, members: u32) -> u32 {
    let column = match difficulty {
        Difficulty::Fixed => return 0,
        Difficulty::Low => 0,
        Difficulty::Moderate => 1,
        Difficulty::High => 2,
    };
    BUDGET_PER_CHARACTER[level.clamp(1, 20) as usize - 1][column] * members.max(1)
}

/// The most monsters an encounter picks.
pub const MAX_GROUP: usize = 8;

/// Picks a group from `pool` (character, its XP, at most how many) within `budget`: the most
/// expensive that fits first, then any that still fit (by `seed`, the same each time), at least
/// one (the cheapest when nothing fits), at most [`MAX_GROUP`].
pub fn pick(pool: &[(String, u32, u32)], budget: u32, seed: u64) -> Vec<String> {
    let mut left: Vec<(String, u32, u32)> = pool.iter().filter(|p| p.2 > 0).cloned().collect();
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (rng >> 33) as usize
    };
    let mut out = Vec::new();
    let mut spent = 0;
    while out.len() < MAX_GROUP {
        let fits: Vec<usize> = (0..left.len()).filter(|&k| left[k].2 > 0 && spent + left[k].1 <= budget).collect();
        let k = match (fits.is_empty(), out.is_empty()) {
            (true, true) => match (0..left.len()).min_by_key(|&k| left[k].1) {
                Some(k) => k,
                None => break,
            },
            (true, false) => break,
            (false, true) => *fits.iter().max_by_key(|&&k| left[k].1).unwrap(),
            (false, false) => fits[next() % fits.len()],
        };
        spent += left[k].1;
        left[k].2 -= 1;
        out.push(left[k].0.clone());
    }
    out
}

/// A seed from a map name and a zone (the same group every visit).
pub fn seed_of(map: &str, zone: u32) -> u64 {
    map.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ zone as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets_are_the_srd_table() {
        let b = |d, l, m| budget(d, l, m);
        assert_eq!([b(Difficulty::Low, 1, 1), b(Difficulty::Moderate, 1, 1), b(Difficulty::High, 1, 1)], [50, 75, 100]);
        assert_eq!([b(Difficulty::Low, 2, 1), b(Difficulty::Moderate, 3, 1), b(Difficulty::High, 4, 1)], [100, 225, 500]);
        assert_eq!([b(Difficulty::Low, 20, 1), b(Difficulty::Moderate, 20, 1), b(Difficulty::High, 20, 1)], [6400, 13200, 22000]);
        // The SRD's example: a moderate encounter for five level 3 characters is 1,125 XP.
        assert_eq!(b(Difficulty::Moderate, 3, 5), 1125);
        assert_eq!(b(Difficulty::Low, 1, 4), 200, "four level 1 characters, low");
        assert_eq!((b(Difficulty::High, 0, 1), b(Difficulty::High, 25, 1)), (100, 22000), "levels outside 1 to 20 count as the nearest");
        assert_eq!(b(Difficulty::Fixed, 5, 3), 0);
        assert_eq!((xp_for_cr(0.0), xp_for_cr(30.0), parse_cr("1/8"), parse_cr("2")), (10, 155000, Some(0.125), Some(2.0)));
    }

    #[test]
    fn the_old_levels_are_read_as_the_new() {
        for (old, new) in [("Easy", Difficulty::Low), ("Medium", Difficulty::Low), ("Hard", Difficulty::Moderate), ("Deadly", Difficulty::High), ("Fixed", Difficulty::Fixed), ("Moderate", Difficulty::Moderate)] {
            assert_eq!(ron::from_str::<Difficulty>(old).unwrap(), new, "{old}");
        }
        assert_eq!(ron::to_string(&Difficulty::High).unwrap(), "High");
    }

    #[test]
    fn a_group_stays_within_its_budget() {
        let pool = vec![("wolf".to_string(), 50, 3), ("giant-rat".to_string(), 25, 4), ("ogre".to_string(), 450, 1)];
        let g = pick(&pool, 100, 7);
        let xp: u32 = g.iter().map(|c| pool.iter().find(|p| p.0 == *c).unwrap().1).sum();
        assert!(xp <= 100 && !g.is_empty(), "{g:?}");
        assert_eq!(g[0], "wolf", "the most expensive that fits comes first");
        assert_eq!(pick(&pool, 100, 7), g, "the same seed, the same group");
        // Nothing fits: the cheapest one alone; counts cap the picks.
        assert_eq!(pick(&pool, 10, 1), vec!["giant-rat".to_string()]);
        assert_eq!(pick(&[("rat".to_string(), 25, 2)], 1000, 3).len(), 2);
        assert!(pick(&[("rat".to_string(), 1, 99)], 1000, 3).len() <= MAX_GROUP);
    }
}
