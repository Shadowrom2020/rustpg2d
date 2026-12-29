//! How hard an encounter zone is for the game's party, and its monsters scaled to it (0.44, *Fights for four*).
//!
//! The SRD 5.2.1's encounter budget (`rustpg_engine::srd::encounter`): the XP of a group's monsters against the
//! budget per character (Low, Moderate, High) times the party's size, at a level. The party is the game's own
//! (`ProjectConfig::party_size`) unless asked about another; the level the one the zone says it is meant for
//! (`ZoneKind::Encounter::level`, the map's `party_level` when it says none, else 1) unless asked about another. A zone with a difficulty picks its
//! group in the game for the party it meets (`srd::encounter::pick`, the same seed as the game's): the group named
//! here is the one a party of this size and level would meet. Scaling changes only how many of each of its monsters
//! there are (at least one of each, never other kinds), as one step of the history.

use rustpg_engine::map::{Zone, ZoneKind};
use rustpg_engine::srd::encounter::{self, Difficulty, EncounterEntry, Rating};

use crate::workspace::Workspace;

/// One kind of monster an encounter lists: its definition, the name shown, its XP (`encounter::foe_xp`: its class counted), how
/// many (the most, for a zone with a difficulty), and what its class adds to that XP ("Rogue of level 3", 50).
#[derive(Clone, Debug, PartialEq)]
pub struct Monster {
    pub character: String,
    pub name: String,
    pub xp: u32,
    pub count: u32,
    pub class: Option<(String, u32)>,
}

/// How hard an encounter zone is for a party.
#[derive(Clone, Debug, PartialEq)]
pub struct EncounterFacts {
    pub map: String,
    pub zone: String,
    pub uid: u32,
    /// The zone's own setting: the listed group (`Fixed`) or a group picked within a budget.
    pub difficulty: Difficulty,
    /// The party asked about: its size and level.
    pub size: u32,
    pub level: u32,
    /// The level the zone says it is meant for (0: none).
    pub zone_level: u32,
    pub monsters: Vec<Monster>,
    /// The group that party meets (character ids): the listed one, or the one picked for it.
    pub group: Vec<String>,
    /// The group's XP.
    pub xp: u32,
    /// The three budgets (Low, Moderate, High) of that party.
    pub budgets: [u32; 3],
    pub rating: Rating,
    /// A zone with a difficulty: the most XP its list can give (at most [`encounter::MAX_GROUP`] monsters), which may
    /// be short of its budget.
    pub most: u32,
}

impl EncounterFacts {
    /// What the group is, counted: "4 Giant Rat (25 XP each), 1 Bandit (75 XP, 50 of it as a Rogue of level 3)".
    pub fn group_words(&self) -> String {
        let words: Vec<String> = self
            .monsters
            .iter()
            .filter_map(|m| {
                let n = self.group.iter().filter(|g| **g == m.character).count();
                let class = m.class.as_ref().map_or(String::new(), |(c, xp)| format!(", {xp} of it as a {c}"));
                (n > 0).then(|| format!("{n} {} ({} XP{}{class})", m.name, m.xp, if n > 1 { " each" } else { "" }))
            })
            .collect();
        if words.is_empty() { "no monsters".into() } else { words.join(", ") }
    }

    /// The three budgets in words: "Low up to 200, Moderate up to 300, High up to 400 XP".
    pub fn budget_words(&self) -> String {
        let [l, m, h] = self.budgets;
        format!("Low up to {l}, Moderate up to {m}, High up to {h} XP")
    }

    /// One sentence: how hard it is, why, and against what.
    pub fn summary(&self) -> String {
        let party = format!("{} character{} of level {}", self.size, if self.size == 1 { "" } else { "s" }, self.level);
        let mut s = format!("{}: {} XP of monsters for {party} ({}; past High it is Deadly). The group: {}.", self.rating.label(), self.xp, self.budget_words(), self.group_words());
        if self.difficulty != Difficulty::Fixed {
            let budget = encounter::budget(self.difficulty, self.level, self.size);
            s += &format!(" The game picks it within the {} budget ({budget} XP) of the party it meets", self.difficulty.label());
            if self.most < budget {
                s += &format!("; its monsters can't fill it (at most {} XP)", self.most);
            }
            s.push('.');
        }
        s
    }

    /// The line `status` and the agents' tool print.
    pub fn status(&self) -> String {
        let list: Vec<String> = self.monsters.iter().map(|m| format!("{}:{}x{}", m.character, m.xp, m.count)).collect();
        let [l, m, h] = self.budgets;
        format!(
            "zone={}@{} difficulty={} size={} level={} xp={} rating={} budgets={l}/{m}/{h} group=[{}] list=[{}]",
            self.zone,
            self.map,
            self.difficulty.id(),
            self.size,
            self.level,
            self.xp,
            self.rating.id(),
            self.group.join(" "),
            list.join(" ")
        )
    }
}

/// New numbers for an encounter's monsters, aimed at a difficulty's budget for a party.
#[derive(Clone, Debug, PartialEq)]
pub struct Scaling {
    pub map: String,
    pub zone: String,
    pub size: u32,
    pub level: u32,
    pub aim: Difficulty,
    /// The aim's budget.
    pub budget: u32,
    /// Each kind: its definition, the name shown, its XP, how many now, how many after.
    pub counts: Vec<(String, String, u32, u32, u32)>,
    /// The listed group's XP now and after (a zone with a difficulty: the most its list gives).
    pub xp_before: u32,
    pub xp_after: u32,
    pub rating_after: Rating,
    /// The most monsters the group may have.
    pub cap: u32,
}

impl Scaling {
    /// Whether anything changes.
    pub fn changes(&self) -> bool {
        self.counts.iter().any(|c| c.3 != c.4)
    }

    /// The proposal in words: "Giant Rat 4 -> 8 (200 to 400 XP, Moderate for 4 characters of level 2)".
    pub fn words(&self) -> String {
        let list: Vec<String> = self.counts.iter().map(|(_, name, _, a, b)| if a == b { format!("{name} {a}") } else { format!("{name} {a} to {b}") }).collect();
        let mut s = format!(
            "{} ({} to {} XP, {} for {} characters of level {}; the {} budget is {} XP)",
            list.join(", "),
            self.xp_before,
            self.xp_after,
            self.rating_after.label(),
            self.size,
            self.level,
            self.aim.label(),
            self.budget
        );
        let aimed = Rating::ALL.into_iter().find(|r| r.difficulty() == Some(self.aim)).unwrap_or(Rating::Moderate);
        if self.rating_after < aimed {
            s += &format!(". At most {} of these monsters can't make it {}: add a stronger kind for that", self.cap, self.aim.label());
        } else if self.rating_after > aimed {
            s += &format!(". Even one of each is more than the {} budget: take a kind out for that", self.aim.label());
        }
        s
    }

    /// `proposal=` of the script's status: `giant-rat:4>8,wolf:2>2 xp=100>200 rating=moderate`.
    pub fn status(&self) -> String {
        let list: Vec<String> = self.counts.iter().map(|(id, _, _, a, b)| format!("{id}:{a}>{b}")).collect();
        format!("{} xp={}>{} rating={}", list.join(","), self.xp_before, self.xp_after, self.rating_after.id())
    }
}

/// The level a zone is meant for: its own, its map's (`Map::party_level`, 0 = not said) when it says none, 1 when neither does.
pub fn zone_level(map_level: u32, z: &Zone) -> u32 {
    match &z.kind {
        ZoneKind::Encounter { level, .. } if *level > 0 => *level,
        _ => map_level.max(1),
    }
}

impl Workspace {
    /// The listed monsters of an encounter, with their names and XP (a character the project lacks: by its id, 0 XP).
    fn monsters_of(&self, list: &[EncounterEntry]) -> Vec<Monster> {
        list.iter()
            .map(|m| {
                let d = self.project.db.character(&m.character);
                Monster {
                    character: m.character.clone(),
                    name: d.map_or_else(|| m.character.clone(), |d| if d.name.is_empty() { m.character.clone() } else { d.name.clone() }),
                    xp: d.map_or(0, encounter::foe_xp),
                    count: m.count,
                    class: d.and_then(|d| Some((d.class.as_ref().filter(|c| !c.class.is_empty())?, d.level.max(1)))).map(|(c, level)| {
                        let name = self.project.db.class(&c.class).map_or(c.class.clone(), |x| x.name.clone());
                        (format!("{name} of level {level}"), encounter::class_xp(level))
                    }),
                }
            })
            .collect()
    }

    /// How hard encounter zone `zone` of map `map` is for `size` characters (none: the game's party size) of `level`
    /// (none: the level the zone is meant for, else the map's, else 1).
    pub fn encounter_facts(&self, map: &str, zone: &str, size: Option<u32>, level: Option<u32>) -> Result<EncounterFacts, String> {
        let m = self.map_now(map).ok_or_else(|| format!("map \"{map}\" can't be read"))?;
        let z = m.zones.iter().find(|z| z.name == zone || z.uid.to_string() == zone).ok_or_else(|| format!("map \"{map}\" has no zone \"{zone}\""))?;
        self.facts_of(map, m.party_level, z, size, level)
    }

    /// [`Self::encounter_facts`] of zone `z`, which is on map `map`, whose own level is `map_level` (0: not said).
    pub(crate) fn facts_of(&self, map: &str, map_level: u32, z: &Zone, size: Option<u32>, level: Option<u32>) -> Result<EncounterFacts, String> {
        let ZoneKind::Encounter { monsters, difficulty, level: zone_level, .. } = z.kind.clone() else { return Err(format!("zone \"{}\" is no encounter", z.name)) };
        let size = size.unwrap_or(self.project.config.party_size).clamp(1, 8);
        let level = level.filter(|l| *l > 0).unwrap_or(self::zone_level(map_level, z)).clamp(1, 20);
        let list = self.monsters_of(&monsters);
        let xp_of = |id: &str| list.iter().find(|m| m.character == id).map_or(0, |m| m.xp);
        let group: Vec<String> = if difficulty == Difficulty::Fixed {
            list.iter().flat_map(|m| std::iter::repeat_n(m.character.clone(), m.count as usize)).collect()
        } else {
            // (As the game picks: characters the project has, each at least once, within the budget.)
            let pool: Vec<(String, u32, u32)> = list.iter().filter(|m| self.project.db.character(&m.character).is_some()).map(|m| (m.character.clone(), m.xp, m.count.max(1))).collect();
            encounter::pick(&pool, encounter::budget(difficulty, level, size), encounter::seed_of(map, z.uid))
        };
        let xp = group.iter().map(|g| xp_of(g)).sum();
        // (The most the list gives: the dearest first, at most MAX_GROUP.)
        let mut each: Vec<u32> = list.iter().flat_map(|m| std::iter::repeat_n(m.xp, m.count.max(1) as usize)).collect();
        each.sort_unstable_by(|a, b| b.cmp(a));
        let most = each.iter().take(encounter::MAX_GROUP).sum();
        Ok(EncounterFacts {
            map: map.to_string(),
            zone: z.name.clone(),
            uid: z.uid,
            difficulty,
            size,
            level,
            zone_level,
            monsters: list,
            group,
            xp,
            budgets: encounter::budgets(level, size),
            rating: encounter::rate(xp, level, size),
            most,
        })
    }

    /// New numbers for encounter `zone`'s monsters aimed at `aim`'s budget for `size` characters of `level` (as
    /// [`Self::encounter_facts`] fills them in): more or fewer of the monsters it has, at least one of each, the XP total
    /// nearest to the budget without passing it (`srd::encounter::scale_counts`). A listed group holds at most about
    /// two monsters a member, a zone with a difficulty at most [`encounter::MAX_GROUP`] (the most the game picks).
    pub fn encounter_scaling(&self, map: &str, zone: &str, size: Option<u32>, level: Option<u32>, aim: Difficulty) -> Result<Scaling, String> {
        if aim == Difficulty::Fixed {
            return Err("aim at Low, Moderate or High".into());
        }
        let f = self.encounter_facts(map, zone, size, level)?;
        if f.monsters.is_empty() {
            return Err(format!("the encounter \"{}\" lists no monsters", f.zone));
        }
        let budget = encounter::budget(aim, f.level, f.size);
        let cap = if f.difficulty == Difficulty::Fixed { encounter::group_cap(f.size) } else { encounter::MAX_GROUP };
        let kinds: Vec<(u32, u32)> = f.monsters.iter().map(|m| (m.xp, m.count)).collect();
        let new = encounter::scale_counts(&kinds, budget, cap);
        let total = |counts: &mut dyn Iterator<Item = u32>| -> u32 { f.monsters.iter().zip(counts).map(|(m, n)| m.xp * n).sum() };
        let xp_before = total(&mut f.monsters.iter().map(|m| m.count));
        let xp_after = total(&mut new.iter().copied());
        Ok(Scaling {
            map: f.map.clone(),
            zone: f.zone.clone(),
            size: f.size,
            level: f.level,
            aim,
            budget,
            counts: f.monsters.iter().zip(&new).map(|(m, n)| (m.character.clone(), m.name.clone(), m.xp, m.count, *n)).collect(),
            xp_before,
            xp_after,
            rating_after: encounter::rate(xp_after, f.level, f.size),
            cap: cap as u32,
        })
    }

    /// Applies [`Self::encounter_scaling`]: the zone's numbers (and, for a zone with a difficulty, the difficulty aimed
    /// at, so the game picks within that budget) as one step of the history, *Scale encounter NAME*. Says what changed.
    pub fn scale_encounter(&mut self, map: &str, zone: &str, size: Option<u32>, level: Option<u32>, aim: Difficulty) -> Result<String, String> {
        let s = self.encounter_scaling(map, zone, size, level, aim)?;
        self.open_map(map);
        let Some(doc) = &self.doc else { return Err(format!("map \"{map}\" can't be opened")) };
        let Some(z) = doc.map.zones.iter().find(|z| z.name == s.zone) else { return Err(format!("map \"{map}\" has no zone \"{}\"", s.zone)) };
        let uid = z.uid;
        let mut new = z.clone();
        if let ZoneKind::Encounter { monsters, difficulty, .. } = &mut new.kind {
            for (m, c) in monsters.iter_mut().zip(&s.counts) {
                m.count = c.4;
            }
            if *difficulty != Difficulty::Fixed {
                *difficulty = aim;
            }
        }
        if new == *z {
            return Ok(format!("{} is {} already for {} characters of level {}: nothing to change", s.zone, s.rating_after.label(), s.size, s.level));
        }
        self.begin(&format!("Scale encounter {}", s.zone));
        let Some(doc) = &mut self.doc else { return Err(format!("map \"{map}\" can't be opened")) };
        let before = crate::doc::Objects::of(&doc.map);
        if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
            *z = new;
        }
        // (A step of its own: never merged with a change of the zone's form made just before.)
        doc.record_objects_alone(before, "scale-encounter");
        Ok(format!("Scaled {}: {}", s.zone, s.words()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::map::Respawn;

    /// A scratch project with map `den` holding an encounter of four giant rats (25 XP) and a wolf (50 XP).
    fn den(tag: &str, difficulty: Difficulty, level: u32) -> (std::path::PathBuf, Workspace) {
        let dir = rustpg_engine::paths::test_scratch(&format!("encounter-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        for (id, xp) in [("giant-rat", 25), ("wolf", 50)] {
            let mut d = rustpg_engine::defs::CharacterDef::fresh(id);
            d.name = id.replace('-', " ");
            d.stats = Some(rustpg_engine::srd::StatBlock { xp, ..Default::default() });
            ws.project.db.characters.retain(|c| c.id != id);
            ws.project.db.characters.push(d);
        }
        ws.create_map("den", 20, 16, None).unwrap();
        let monsters = vec![EncounterEntry { character: "giant-rat".into(), count: 4 }, EncounterEntry { character: "wolf".into(), count: 1 }];
        let uid = ws.add_zone(ZoneKind::Encounter { monsters, difficulty, respawn: Respawn::Never, level }, (2, 2, 6, 6)).unwrap();
        let v = ws.zone_value(uid).unwrap();
        let mut v = v;
        v["name"] = "rats".into();
        ws.set_zone_value(uid, v).unwrap();
        ws.history_frame(None);
        (dir, ws)
    }

    /// A foe with a class counts for more than its stat block, and the group says so.
    #[test]
    fn a_foes_class_counts_in_the_difficulty() {
        let (dir, mut ws) = den("classed", Difficulty::Fixed, 0);
        ws.project.db.classes.push(rustpg_engine::classes::ClassDef { id: "rogue".into(), name: "Rogue".into(), ..Default::default() });
        let wolf = ws.project.db.characters.iter_mut().find(|c| c.id == "wolf").unwrap();
        (wolf.class, wolf.level) = (Some(rustpg_engine::classes::HeroClass { class: "rogue".into(), ..Default::default() }), 4);
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!((f.xp, f.rating), (4 * 25 + 50 + 200, Rating::High), "level 4: the XP of a challenge rating of 1 more");
        assert!(f.group_words().ends_with("1 wolf (250 XP, 200 of it as a Rogue of level 4)"), "{}", f.group_words());
        // Its class named without a level: level 1.
        ws.project.db.characters.iter_mut().find(|c| c.id == "wolf").unwrap().level = 0;
        assert_eq!(ws.encounter_facts("den", "rats", None, None).unwrap().xp, 4 * 25 + 50 + 50);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A listed group is rated for the game's party at the zone's level: four rats and a wolf (150 XP) are Low for four
    /// level 1 characters (Low up to 200), Moderate for two (up to 150), Deadly for one (High up to 100).
    #[test]
    fn a_listed_group_is_rated_for_the_party() {
        let (dir, ws) = den("rated", Difficulty::Fixed, 0);
        assert_eq!(ws.project.config.party_size, 4, "a new project's party: the hero and three");
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!((f.size, f.level, f.xp, f.budgets, f.rating), (4, 1, 150, [200, 300, 400], Rating::Low));
        assert_eq!(f.group.len(), 5);
        assert!(f.summary().starts_with("Low: 150 XP of monsters for 4 characters of level 1 (Low up to 200, Moderate up to 300, High up to 400 XP"), "{}", f.summary());
        assert!(f.group_words().contains("4 giant rat (25 XP each)"), "{}", f.group_words());
        assert_eq!(ws.encounter_facts("den", "rats", Some(2), None).unwrap().rating, Rating::Moderate, "two at level 1: Low 100, Moderate 150");
        assert_eq!(ws.encounter_facts("den", "rats", Some(1), Some(1)).unwrap().rating, Rating::Deadly);
        assert!(ws.encounter_facts("den", "nothing", None, None).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The level the zone says is the default; asked about another, that one.
    #[test]
    fn the_zones_level_is_the_default() {
        let (dir, ws) = den("level", Difficulty::Fixed, 3);
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!((f.level, f.zone_level, f.budgets[0]), (3, 3, 600));
        assert_eq!(ws.encounter_facts("den", "rats", None, Some(1)).unwrap().level, 1);
        // One that says none: the map's.
        let (other, mut ws) = den("map-level", Difficulty::Fixed, 0);
        let mut v = ws.map_settings_value().unwrap();
        v["party_level"] = 4.into();
        ws.set_map_settings_value(v).unwrap();
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!((f.level, f.zone_level), (4, 0));
        let _ = std::fs::remove_dir_all(other);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Scaled to a Moderate fight for four of level 1 (300 XP): more of the monsters it has, at most eight in all,
    /// applied as one step that Undo takes back.
    #[test]
    fn a_listed_group_is_scaled_to_the_party_as_one_step() {
        let (dir, mut ws) = den("scaled", Difficulty::Fixed, 1);
        let s = ws.encounter_scaling("den", "rats", None, None, Difficulty::Moderate).unwrap();
        assert_eq!(s.budget, 300);
        // (The mix kept: half again as many of each, 6 rats and 2 wolves, is eight monsters: 250 XP.)
        assert_eq!(s.counts.iter().map(|c| c.4).collect::<Vec<_>>(), vec![6, 2], "{}", s.words());
        let after: Vec<u32> = s.counts.iter().map(|c| c.4).collect();
        assert!(after.iter().all(|n| *n >= 1) && after.iter().sum::<u32>() <= 8, "{after:?}");
        assert_eq!(s.xp_after, 250);
        assert_eq!(s.rating_after, Rating::Moderate);
        let said = ws.scale_encounter("den", "rats", None, None, Difficulty::Moderate).unwrap();
        assert!(said.starts_with("Scaled rats: "), "{said}");
        ws.history_frame(None);
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!(f.xp, s.xp_after);
        let undid = ws.undo().unwrap_or_default();
        assert!(undid.starts_with("Undid: Scale encounter rats"), "{undid}");
        assert_eq!(ws.encounter_facts("den", "rats", None, None).unwrap().xp, 150, "one step back: as it was");
        // Low for four of level 1 (200): two rats more; for one character (50): one of each, which passes it.
        let low = ws.encounter_scaling("den", "rats", None, None, Difficulty::Low).unwrap();
        assert_eq!((low.counts.iter().map(|c| c.4).collect::<Vec<_>>(), low.xp_after), (vec![6, 1], 200));
        let one = ws.encounter_scaling("den", "rats", Some(1), None, Difficulty::Low).unwrap();
        assert_eq!((one.counts.iter().map(|c| c.4).collect::<Vec<_>>(), one.rating_after), (vec![1, 1], Rating::Moderate));
        assert!(ws.encounter_scaling("den", "rats", None, None, Difficulty::Fixed).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A zone with a difficulty: the group the game would pick for the party, and scaling raises its most and sets
    /// the difficulty aimed at.
    #[test]
    fn a_picked_group_is_the_games_and_scaling_sets_its_difficulty() {
        let (dir, mut ws) = den("picked", Difficulty::Low, 2);
        let f = ws.encounter_facts("den", "rats", None, None).unwrap();
        // Low for four of level 2 is 400 XP: the list (4 rats, a wolf: 150 XP) can't fill it.
        assert_eq!((f.difficulty, f.xp, f.most), (Difficulty::Low, 150, 150));
        assert!(f.summary().contains("its monsters can't fill it (at most 150 XP)"), "{}", f.summary());
        ws.scale_encounter("den", "rats", None, None, Difficulty::High).unwrap();
        ws.history_frame(None);
        let g = ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!(g.difficulty, Difficulty::High);
        assert!(g.xp > 150 && g.xp <= 800 && g.group.len() <= encounter::MAX_GROUP, "{}", g.status());
        let _ = std::fs::remove_dir_all(dir);
    }
}
