//! The level-up window: when the hero or a party member with a class reaches a level that asks
//! for choices (`WorldState::levelups`), it opens between fights and dialogs: the new features
//! with their texts, and a row per choice: the subclass, a feat (Ability Score Improvement, a
//! fighting style, an epic boon: only those the character qualifies for, with rows for what the
//! feat asks: its ability score increase, Skilled's skills), expertise, skills. *Done* stores
//! the picks (`HeroClass`).

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{draw_plain, draw_text};
use super::Game;
use crate::classes::{ClassDef, FeatureChoice, HeroClass};
use crate::srd::Ability;

/// The level-up window's row choosing the class a level goes to (multiclassing).
pub(super) const CLASS_PICK: &str = "class";

/// Picks an option of the choice rows built so far: (the rows, the row's index) -> its option.
pub(super) type PickOf<'a> = &'a dyn Fn(&[ChoiceRow], usize) -> usize;

/// The option a row takes by default: rows of the same feature start on different options.
pub(super) fn default_pick(rows: &[ChoiceRow], k: usize) -> usize {
    let same = rows[..k].iter().filter(|o| o.feature == rows[k].feature && o.label == rows[k].label).count();
    same % rows[k].options.len().max(1)
}

/// The open window: the selected row and every choice row's picked option (index into its options).
#[derive(Clone, Debug, Default)]
pub(super) struct LevelUpWin {
    sel: usize,
    picks: Vec<usize>,
}

/// A row of the window: which feature it belongs to, and the options it cycles through (ids and
/// what they show).
#[derive(Clone, Debug)]
pub(super) struct ChoiceRow {
    pub feature: String,
    pub label: String,
    pub options: Vec<(String, String)>,
}

/// Who reaches a level, for its choice rows: the class, its choices so far, the level, its
/// ability scores and proficiencies, the spells it knows and the feats it has taken.
pub(super) struct Reaching<'a> {
    pub c: &'a ClassDef,
    pub hc: &'a HeroClass,
    pub level: u32,
    pub abilities: &'a crate::srd::Abilities,
    pub profs: &'a [String],
    pub known: &'a [String],
    pub held: &'a [String],
    /// Choices the character's definition already made (feature ids, `cantrips`, `spells`): no rows for them.
    pub given: &'a [String],
}

const W: f32 = 720.0;

/// The window: as tall as its rows need.
fn levelup_panel(rows: usize) -> Rect {
    let h = (330.0 + rows as f32 * 38.0).min(screen_height() - 40.0);
    Rect::new((screen_width() - W) / 2.0, (screen_height() - h) / 2.0, W, h)
}

impl Game {
    /// Who a pending level-up is for: its name, ability scores and proficiencies.
    fn levelup_subject(&self, who: &str) -> Option<(String, crate::srd::Abilities, Vec<String>)> {
        if who == "player" {
            self.world.hero.class.as_ref()?;
            let profs = self.world.proficiencies.iter().cloned().collect();
            return Some((self.world.player_name.clone(), self.world.abilities, profs));
        }
        let uid = self.member_uid(who)?;
        self.member_class(uid)?;
        let name = self.entity_display_name(uid).unwrap_or_default();
        let block = self.member_block(uid)?;
        Some((name, block.abilities, block.proficiencies))
    }

    /// The class a pending level-up reaches a level of when given to class `id` (multiclassing:
    /// the window's *Class*): its definition, its choices so far (none for a class not taken yet)
    /// and the level of it reached (the levels of later pending level-ups that went to it don't
    /// count yet).
    fn reaching_class(&self, p: &crate::state::PendingLevel, id: &str) -> Option<(ClassDef, HeroClass, u32)> {
        let w = self.subject_of(&p.who)?;
        let classes = self.who_classes(w);
        let first = classes.first()?.0.class.clone();
        let went = if p.class.is_empty() { first.clone() } else { p.class.clone() };
        let c = self.project.db.class(id)?.clone();
        let (hc, now) = classes.iter().find(|(hc, _)| hc.class == id).map_or((HeroClass { class: id.into(), ..Default::default() }, 0), |(hc, l)| (hc.clone(), *l));
        let later = self.world.levelups.iter().skip(1).filter(|q| q.who == p.who && (if q.class.is_empty() { &first } else { &q.class }) == id).count() as u32;
        let level = now.saturating_sub(later) + if went == id { 0 } else { 1 };
        Some((c, hc, level.max(1)))
    }

    /// The rows of a pending level-up (`pick`: the option each row takes so far): the class (with
    /// another one to take), then the choices of the level of the class it picks; with them the
    /// class it went to, its choices so far and the class level reached.
    fn levelup_rows(&self, p: &crate::state::PendingLevel, pick: PickOf) -> Option<(Vec<ChoiceRow>, ClassDef, HeroClass, u32)> {
        let (_, abilities, profs) = self.levelup_subject(&p.who)?;
        let w = self.subject_of(&p.who)?;
        let options = self.class_options(&p.who);
        let went = if p.class.is_empty() { self.who_classes(w).first()?.0.class.clone() } else { p.class.clone() };
        let mut rows = Vec::new();
        // (Only a level gained offers the class: not the choices of the levels a class was given with.)
        let class = if !p.class.is_empty() && options.len() > 1 {
            // (The class the level went to first: one key press keeps it.)
            let mut ids: Vec<String> = vec![went.clone()];
            ids.extend(options.into_iter().filter(|o| *o != went));
            let opts = ids
                .iter()
                .filter_map(|id| Some((id.clone(), self.project.db.class(id)?.name.clone())))
                .collect();
            rows.push(ChoiceRow { feature: CLASS_PICK.into(), label: "Class".into(), options: opts });
            rows[0].options.get(pick(&rows, 0)).map_or(went, |o| o.0.clone())
        } else {
            went
        };
        let (c, hc, level) = self.reaching_class(p, &class)?;
        let known = self.known_of(w);
        let held = self.held_feats(&p.who, &hc);
        // (A class taken later: the skills it gives a multiclass character.)
        if level == 1 && class != self.who_classes(w).first()?.0.class && c.multiclass_skills > 0 {
            let opts: Vec<(String, String)> = crate::srd::abilities::SKILLS.iter().filter(|(id, _, _)| c.skill_options.iter().any(|o| o == id) && !profs.iter().any(|p| p == id)).map(|(id, name, _)| (id.to_string(), name.to_string())).collect();
            if !opts.is_empty() {
                for _ in 0..c.multiclass_skills {
                    rows.push(ChoiceRow { feature: crate::classes::MULTICLASS_SKILLS.into(), label: "Skill".into(), options: opts.clone() });
                }
            }
        }
        // (A class that must have a god, taken by a hero who has none: the god, chosen now.)
        if p.who == "player" && level == 1 && self.world.god.is_empty() && self.must_have_god(&class) {
            let opts = crate::gods::in_order(&self.project.db.gods).into_iter().map(|g| (g.id.clone(), g.name.clone())).collect();
            rows.push(ChoiceRow { feature: super::faith::GOD_PICK.into(), label: "God".into(), options: opts });
        }
        // (The class's rows pick by their place after these.)
        let head = rows.clone();
        let inner = |rs: &[ChoiceRow], k: usize| {
            let mut all = head.clone();
            all.extend_from_slice(rs);
            pick(&all, head.len() + k)
        };
        rows.extend(self.level_rows(&Reaching { c: &c, hc: &hc, level, abilities: &abilities, profs: &profs, known: &known, held: &held, given: &p.given }, &inner));
        Some((rows, c, hc, level))
    }

    /// The feats someone has taken (ids): its classes' choices' (`hc`: the class reaching a level,
    /// with its choices so far), and the hero's given ones.
    pub(super) fn held_feats(&self, who: &str, hc: &HeroClass) -> Vec<String> {
        let mut v: Vec<String> = crate::feats::in_picks(&hc.picks).into_iter().map(|f| f.id).collect();
        for (other, _) in self.subject_of(who).map(|w| self.who_classes(w)).unwrap_or_default() {
            if other.class != hc.class {
                v.extend(crate::feats::in_picks(&other.picks).into_iter().map(|f| f.id));
            }
        }
        if who == "player" {
            v.extend(self.world.feats.iter().map(|f| f.id.clone()));
        }
        v
    }

    /// The feats a feat choice of `category` offers someone reaching `r.level` (with `any`, those of
    /// the other categories it qualifies for after them): (`feat:<id>`, name).
    fn feat_options(&self, r: &Reaching, category: crate::feats::FeatCategory, any: bool) -> Vec<(String, String)> {
        let who = crate::feats::Candidate { level: r.level, abilities: r.abilities, fighting_style: r.c.has_style_feature(r.level, &r.hc.subclass), spellcasting: r.c.spellcasting.is_some(), held: r.held };
        let ok = |f: &&crate::feats::FeatDef| f.refusal(&who).is_none();
        let first = self.project.db.feats.iter().filter(|f| f.category == category).filter(ok);
        let rest = self.project.db.feats.iter().filter(|f| any && f.category != category).filter(ok);
        first.chain(rest).map(|f| (format!("{}{}", crate::feats::PICK, f.id), f.name.clone())).collect()
    }

    /// The rows a chosen feat asks for, added to `rows`: one a point of its ability score
    /// increase, one a skill or tool it gives, and for its spells (Magic Initiate) the spell list
    /// (unless `preset` names it or it offers one), the spellcasting ability, a row a cantrip and a
    /// row a level 1 spell of that list. `pick` gives the list row's choice (the spells follow it).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn feat_rows(&self, feature: &str, f: &crate::feats::FeatDef, abilities: &crate::srd::Abilities, profs: &[String], preset: &[String], rows: &mut Vec<ChoiceRow>, pick: PickOf) {
        use crate::feats::{CASTING_PICK, LIST_PICK, SPELL_PICK};
        let inc = &f.ability_increase;
        let max = inc.max();
        let mut allowed: Vec<Ability> = inc.allowed().into_iter().filter(|a| abilities.score(*a) < max).collect();
        if allowed.is_empty() {
            allowed = inc.allowed();
        }
        let plus: Vec<(String, String)> = allowed.iter().map(|a| (format!("{}{}", crate::feats::ABILITY_PICK, a.id()), format!("+1 {}", crate::lang::tr_ui(a.name())))).collect();
        for _ in 0..inc.points {
            rows.push(ChoiceRow { feature: feature.to_string(), label: "Ability score".into(), options: plus.clone() });
        }
        if f.proficiencies > 0 {
            let skills = crate::srd::abilities::SKILLS.iter().map(|(id, name, _)| (id.to_string(), name.to_string()));
            let tools = crate::srd::abilities::TOOLS.iter().map(|(id, name, _)| (id.to_string(), name.to_string()));
            let opts: Vec<(String, String)> = skills.chain(tools).filter(|(id, _)| !profs.iter().any(|p| p == id)).collect();
            for _ in 0..f.proficiencies {
                rows.push(ChoiceRow { feature: feature.to_string(), label: "Skill or tool".into(), options: opts.clone() });
            }
        }
        let sp = &f.spells;
        if sp.is_empty() {
            return;
        }
        let class_name = |id: &str| self.project.db.class(id).map_or(id.to_string(), |c| c.name.clone());
        let list = match preset.iter().find_map(|p| p.strip_prefix(LIST_PICK)) {
            Some(l) => l.to_string(),
            None if sp.lists.len() > 1 => {
                rows.push(ChoiceRow { feature: feature.to_string(), label: "Spell list".into(), options: sp.lists.iter().map(|l| (format!("{LIST_PICK}{l}"), class_name(l))).collect() });
                let k = rows.len() - 1;
                rows[k].options.get(pick(rows, k)).and_then(|(id, _)| id.strip_prefix(LIST_PICK)).unwrap_or_default().to_string()
            }
            None => sp.lists.first().cloned().unwrap_or_default(),
        };
        let casting = sp.allowed();
        if casting.len() > 1 {
            rows.push(ChoiceRow { feature: feature.to_string(), label: "Spellcasting ability".into(), options: casting.iter().map(|a| (format!("{CASTING_PICK}{}", a.id()), a.name().to_string())).collect() });
        }
        let of_list = |level: u32| -> Vec<(String, String)> { self.project.db.spells.iter().filter(|d| !d.story_only && d.level == level && d.classes.contains(&list)).map(|d| (format!("{SPELL_PICK}{}", d.id), d.name.clone())).collect() };
        for (n, level, label) in [(sp.cantrips, 0, "Cantrip"), (sp.spells, 1, "Level 1 spell")] {
            let opts = of_list(level);
            if opts.is_empty() {
                continue;
            }
            for _ in 0..n {
                rows.push(ChoiceRow { feature: feature.to_string(), label: label.into(), options: opts.clone() });
            }
        }
    }

    /// The choice rows of reaching a level of a class (the level-up window; the creator's level
    /// 1). A feat's own rows follow its row and change with the feat `pick` chose.
    pub(super) fn level_rows(&self, r: &Reaching, pick: PickOf) -> Vec<ChoiceRow> {
        let (c, hc, level, profs, known) = (r.c, r.hc, r.level, r.profs, r.known);
        let mut rows = Vec::new();
        for (feature, choice) in Self::level_choices(c, level) {
            // (A choice the definition made keeps its pick: a defined cleric's Divine Order.)
            if r.given.contains(&feature) {
                continue;
            }
            match choice {
                FeatureChoice::Options { choose, options } => {
                    if feature == "subclass" && !hc.subclass.is_empty() {
                        continue;
                    }
                    // (Options it has already, or whose level or required features it lacks: an
                    // invocation's prerequisite, are not offered.)
                    let taken: Vec<&String> = hc.picks.values().flatten().collect();
                    let have = c.feature_ids(level, &hc.subclass, &hc.picks);
                    let open = |o: &String| feature == "subclass" || (!taken.contains(&o) && c.feature(o).is_none_or(|f| f.level <= level && f.requires.iter().all(|r| have.contains(r))));
                    let opts: Vec<(String, String)> = options
                        .iter()
                        .filter(|o| open(o))
                        .map(|o| {
                            let name = c.subclass(o).map(|s| s.name.clone()).or_else(|| c.feature(o).map(|f| f.name.clone())).unwrap_or_else(|| o.clone());
                            (o.clone(), name)
                        })
                        .collect();
                    let label = if feature == "subclass" { c.subclass_title.clone() } else { c.feature(&feature).map_or(feature.clone(), |f| f.name.clone()) };
                    for _ in 0..choose.max(1) {
                        rows.push(ChoiceRow { feature: feature.clone(), label: label.clone(), options: opts.clone() });
                    }
                }
                FeatureChoice::Expertise { count } => {
                    let mut opts: Vec<(String, String)> = crate::srd::abilities::SKILLS.iter().filter(|(id, _, _)| profs.iter().any(|p| p == id)).map(|(id, name, _)| (id.to_string(), name.to_string())).collect();
                    if profs.iter().any(|p| p == "thieves-tools") {
                        opts.push(("thieves-tools".into(), "Thieves' Tools".into()));
                    }
                    for _ in 0..count {
                        rows.push(ChoiceRow { feature: feature.clone(), label: "Expertise".into(), options: opts.clone() });
                    }
                }
                FeatureChoice::Skills { count } => {
                    let opts: Vec<(String, String)> = crate::srd::abilities::SKILLS.iter().filter(|(id, _, _)| !profs.iter().any(|p| p == id)).map(|(id, name, _)| (id.to_string(), name.to_string())).collect();
                    for _ in 0..count {
                        rows.push(ChoiceRow { feature: feature.clone(), label: "Skill".into(), options: opts.clone() });
                    }
                }
                FeatureChoice::Spells { count, cantrips, lists } => {
                    let lists = if lists.is_empty() { vec![c.id.clone()] } else { lists };
                    let max = (1..=9u32).rev().find(|l| c.number(level, &format!("spellcasting.spell_slots_level_{l}")) > 0).unwrap_or(0);
                    let taken: Vec<&String> = hc.picks.values().flatten().collect();
                    let opts: Vec<(String, String)> = self
                        .project
                        .db
                        .spells
                        .iter()
                        .filter(|d| !d.story_only && d.classes.iter().any(|x| lists.contains(x)) && !known.contains(&d.id) && !taken.contains(&&d.id))
                        .filter(|d| if cantrips { d.level == 0 } else { d.level >= 1 && d.level <= max.max(1) })
                        .map(|d| (d.id.clone(), d.name.clone()))
                        .collect();
                    if opts.is_empty() {
                        continue;
                    }
                    let label = c.feature(&feature).map_or("Spell".to_string(), |f| f.name.clone());
                    for _ in 0..count {
                        rows.push(ChoiceRow { feature: feature.clone(), label: label.clone(), options: opts.clone() });
                    }
                }
                FeatureChoice::Feat { category, any } => {
                    let options = self.feat_options(r, category, any);
                    if options.is_empty() {
                        continue;
                    }
                    let label = c.feature(&feature).map_or("Feat".to_string(), |f| f.name.clone());
                    rows.push(ChoiceRow { feature: feature.clone(), label, options });
                    let k = rows.len() - 1;
                    let chosen = rows[k].options.get(pick(&rows, k)).and_then(|(id, _)| id.strip_prefix(crate::feats::PICK)).and_then(|id| self.project.db.feat(id));
                    if let Some(f) = chosen {
                        self.feat_rows(&feature, f, r.abilities, profs, &[], &mut rows, pick);
                    }
                }
            }
        }
        // New cantrips and spells from the class's list (known casters, a wizard's spellbook).
        let (cantrips, spells) = Self::spell_gains(c, level);
        for (n, feature, label, cantrip) in [(cantrips, "cantrips", "Cantrip", true), (spells, "spells", "Spell", false)] {
            if r.given.iter().any(|g| g == feature) {
                continue;
            }
            let opts = self.spell_options(c, level, cantrip, known);
            if opts.is_empty() {
                continue;
            }
            for _ in 0..n {
                rows.push(ChoiceRow { feature: feature.into(), label: label.into(), options: opts.clone() });
            }
        }
        rows
    }

    /// Opens the window for the next pending level-up when nothing else is going on; handles it
    /// while open. Returns true while it is open (it pauses the world).
    pub(super) fn update_levelup(&mut self) -> bool {
        if self.levelup.is_none() {
            let calm = self.fight.is_none() && !self.runner.busy() && !self.ui.dialog_open() && self.game_over.is_none() && !self.on_title() && self.creator.is_none();
            if !calm || self.world.levelups.is_empty() {
                return false;
            }
            // Drop entries nothing can be chosen for any more (a class removed, a member who left
            // the party); a member elsewhere (told to stay on another map) waits for its turn, and a dead one until it is
            // brought back.
            let gone = |g: &Game, who: &str| {
                let member = who != "player" && !g.world.companions.iter().any(|m| format!("{}:{}", m.map, m.uid) == who) && !g.world.dead.iter().any(|d| d.key() == who);
                member || (who == "player" && g.hero_class().is_none())
            };
            let keep: Vec<bool> = self.world.levelups.iter().map(|p| !gone(self, &p.who)).collect();
            let mut keep = keep.into_iter();
            self.world.levelups.retain(|_| keep.next().unwrap_or(true));
            let Some(k) = self.world.levelups.iter().position(|p| self.levelup_subject(&p.who).is_some()) else { return false };
            // (The one that can be chosen now goes first: Done removes the first.)
            let p = self.world.levelups.remove(k);
            self.world.levelups.insert(0, p);
            self.levelup = Some(LevelUpWin::default());
        }
        let Some(p) = self.world.levelups.first().cloned() else {
            self.levelup = None;
            return false;
        };
        let Some((rows, ..)) = self.levelup_window_rows(&p) else {
            self.levelup = None;
            return false;
        };
        let n = rows.len() + 1;
        let w = self.levelup.as_mut().unwrap();
        // (A new row, or a feat's rows changed with the feat: rows of the same choice start on different options.)
        for k in w.picks.len()..rows.len() {
            w.picks.push(default_pick(&rows, k));
        }
        w.picks.truncate(rows.len());
        if input::nav_pressed(Act::Down) {
            w.sel = (w.sel + 1) % n;
        }
        if input::nav_pressed(Act::Up) {
            w.sel = (w.sel + n - 1) % n;
        }
        let step = if input::nav_pressed(Act::Right) { 1 } else if input::nav_pressed(Act::Left) { -1 } else { 0 };
        if step != 0 && w.sel < rows.len() {
            let k = w.sel;
            let len = rows[k].options.len().max(1) as i32;
            w.picks[k] = (w.picks[k] as i32 + step).rem_euclid(len) as usize;
        }
        // Mouse: a click on a row's arrows, on Done.
        let m = input::mouse_pos();
        if input::mouse_pressed(MouseButton::Left) {
            let (rects, done) = levelup_layout(&rows.iter().map(|r| tr_any(&r.label)).collect::<Vec<_>>());
            for (k, r) in rects.iter().enumerate() {
                if r.contains(m) {
                    let len = rows[k].options.len().max(1) as i32;
                    let s = if m.x < r.x + r.w / 2.0 { -1 } else { 1 };
                    w.sel = k;
                    w.picks[k] = (w.picks[k] as i32 + s).rem_euclid(len) as usize;
                }
            }
            if done.contains(m) {
                w.sel = rows.len();
                self.levelup_done(&p, &rows);
                return true;
            }
        }
        if input::act_pressed(Act::Confirm) {
            if w.sel < rows.len() {
                w.sel += 1;
            } else {
                self.levelup_done(&p, &rows);
            }
        }
        true
    }

    /// The window's rows with the options picked in it so far (and the class, its choices, the
    /// class level they are for).
    fn levelup_window_rows(&self, p: &crate::state::PendingLevel) -> Option<(Vec<ChoiceRow>, ClassDef, HeroClass, u32)> {
        let picks = self.levelup.as_ref().map(|w| w.picks.clone()).unwrap_or_default();
        let pick = |rows: &[ChoiceRow], k: usize| picks.get(k).copied().unwrap_or_else(|| default_pick(rows, k)) % rows[k].options.len().max(1);
        self.levelup_rows(p, &pick)
    }

    /// Stores the window's picks for the pending level-up and closes it (the next one opens).
    fn levelup_done(&mut self, p: &crate::state::PendingLevel, rows: &[ChoiceRow]) {
        let picks = self.levelup.as_ref().map(|w| w.picks.clone()).unwrap_or_default();
        let mut chosen: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (row, k) in rows.iter().zip(picks) {
            if let Some((id, _)) = row.options.get(k) {
                chosen.entry(row.feature.clone()).or_default().push(id.clone());
            }
        }
        self.finish_levelup(p, chosen);
        self.levelup = None;
    }

    /// A pending level-up's picks taken (the window's, `levelup`'s): the level goes to the class
    /// picked (`class`, multiclassing), then the class's choices; the next one opens.
    fn finish_levelup(&mut self, p: &crate::state::PendingLevel, mut chosen: std::collections::BTreeMap<String, Vec<String>>) {
        let class = chosen.remove(CLASS_PICK).and_then(|v| v.into_iter().next());
        let class = match class {
            Some(to) => {
                self.move_level(p, &to);
                to
            }
            None => p.class.clone(),
        };
        self.world.levelups.remove(0);
        if let Some(god) = chosen.remove(super::faith::GOD_PICK).and_then(|v| v.into_iter().next()) {
            self.set_god(&god);
        }
        self.apply_level_picks(&p.who, &class, chosen);
    }

    /// Gives pending level-up `p`'s level to class `to` instead of the one it went to
    /// (multiclassing): the levels of both, that level's hit points by the new class's hit die
    /// (its average or a roll), the class the next level goes to.
    fn move_level(&mut self, p: &crate::state::PendingLevel, to: &str) {
        let Some(w) = self.subject_of(&p.who) else { return };
        let Some(first) = self.who_classes(w).first().map(|x| x.0.class.clone()) else { return };
        let from = if p.class.is_empty() { first.clone() } else { p.class.clone() };
        if from == to {
            match w.npc() {
                None => self.world.hero.levelled_class = to.to_string(),
                Some(uid) => {
                    if let Some(k) = self.member_save_index(uid) {
                        self.world.companions[k].sheet.levelled_class = to.to_string();
                    }
                }
            }
            return;
        }
        let (Some(old), Some(new)) = (self.project.db.class(&from).map(|c| c.hit_die as i32), self.project.db.class(to).map(|c| c.hit_die as i32)) else { return };
        let roll = match self.project.config.progression.hit_points {
            crate::progression::HitPoints::Average => new / 2 + 1,
            crate::progression::HitPoints::Rolled => crate::srd::dice::die(new as u32) as i32,
        };
        let at = (p.level as usize).saturating_sub(2);
        // (The later classes' levels; the first class has the rest.)
        let shift = |more: &mut Vec<HeroClass>| {
            if from != first {
                if let Some(k) = more.iter().position(|c| c.class == from) {
                    more[k].level = more[k].level.saturating_sub(1);
                    if more[k].level == 0 {
                        more.remove(k);
                    }
                }
            }
            if to != first {
                match more.iter_mut().find(|c| c.class == to) {
                    Some(c) => c.level += 1,
                    None => more.push(HeroClass { class: to.to_string(), level: 1, ..Default::default() }),
                }
            }
        };
        let before = if w == super::who::Who::HERO { self.player_max_hp() } else { 0 };
        match w.npc() {
            None => {
                shift(&mut self.world.hero.more_classes);
                self.world.hero.levelled_class = to.to_string();
                if old != new && p.level > 1 {
                    if let Some(r) = self.world.hero.hp_rolls.get_mut(at) {
                        *r = roll;
                    }
                }
                // (As much healed or lost as the maximum changed.)
                let after = self.player_max_hp();
                if let Some(hp) = self.world.player_hp {
                    self.world.player_hp = Some((hp + after - before).clamp(1, after.max(1)));
                }
                self.refresh_training();
            }
            Some(uid) => {
                let Some(k) = self.member_save_index(uid) else { return };
                let m = &mut self.world.companions[k];
                shift(&mut m.sheet.more_classes);
                m.sheet.levelled_class = to.to_string();
                if old != new && p.level > 1 {
                    if let Some(r) = m.sheet.hp_rolls.get_mut(at) {
                        *r = roll;
                    }
                }
                self.refresh_member(uid);
            }
        }
    }

    /// Applies level-up picks to class `class` of `who` ("" = its first): the subclass, the
    /// features' choices, ability increases (the hero's scores; a party member's are added on its
    /// stat block from the picks).
    pub(super) fn apply_level_picks(&mut self, who: &str, class: &str, mut chosen: std::collections::BTreeMap<String, Vec<String>>) {
        // Cantrips and spells go to what the caster knows.
        let mut spells: Vec<String> = chosen.remove("cantrips").unwrap_or_default();
        spells.extend(chosen.remove("spells").unwrap_or_default());
        spells.sort();
        spells.dedup();
        if let Some(w) = self.subject_of(who) {
            if !spells.is_empty() {
                self.add_known(w, &spells);
            }
        }
        let db = &self.project.db;
        let apply = |hc: &mut HeroClass, abilities: Option<&mut crate::srd::Abilities>| {
            let mut abilities = abilities;
            for (feature, v) in chosen.iter() {
                if feature == "subclass" {
                    hc.subclass = v.first().cloned().unwrap_or_default();
                    continue;
                }
                // (A feat's ability score increase, up to its maximum.)
                if let Some(a) = abilities.as_deref_mut() {
                    crate::feats::raise(db, a, v);
                }
                hc.picks.insert(feature.clone(), v.clone());
            }
        };
        if who == "player" {
            let mut abilities = *self.world.base_abilities_mut();
            match self.world.hero.more_classes.iter_mut().find(|c| !class.is_empty() && c.class == class) {
                Some(hc) => apply(hc, Some(&mut abilities)),
                None => {
                    if let Some(hc) = self.world.hero.class.as_mut() {
                        apply(hc, Some(&mut abilities));
                    }
                }
            }
            self.world.abilities = abilities;
            self.refresh_training();
            return;
        }
        let Some(uid) = self.member_uid(who) else { return };
        let Some((hc, level)) = self.member_class(uid) else { return };
        let Some(link) = self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()).map(|l| (l.map.clone(), l.uid)) else { return };
        if let Some(comp) = self.world.companions.iter_mut().find(|c| c.map == link.0 && c.uid == link.1) {
            match comp.sheet.more_classes.iter_mut().find(|c| !class.is_empty() && c.class == class) {
                Some(more) => apply(more, None),
                None => {
                    let mut hc = comp.sheet.class.clone().unwrap_or(hc);
                    apply(&mut hc, None);
                    comp.sheet.class = Some(hc);
                }
            }
            if comp.sheet.level == 0 {
                comp.sheet.level = level;
            }
        }
        self.refresh_member(uid);
    }

    /// Autoplay `levelup FEATURE VALUE[,VALUE] …` (picks for the pending level-up, then it is
    /// done: `levelup subclass champion fighter-fighting-style feat:archery`; a feat with what it
    /// asks: `fighter-ability-score-improvement-1 feat:ability-score-improvement,ability:str,ability:str`;
    /// the level to another class: `levelup class wizard cantrips fire-bolt,light`);
    /// `levelup` alone takes the first options, as do the rows of features not given and those a
    /// feature given lacks values for.
    pub fn levelup_command(&mut self, line: &str) -> String {
        let _in = self.put_in_place();
        let Some(p) = self.world.levelups.first().cloned() else { return "no level-up".into() };
        let mut chosen: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        let words: Vec<&str> = line.split_whitespace().collect();
        for pair in words.chunks(2) {
            if let [f, v] = pair {
                chosen.insert(f.to_string(), v.split(',').map(str::to_string).collect());
            }
        }
        // (The rows as the given values choose them: the j-th row of a feature takes its j-th value when offered.)
        let given = chosen.clone();
        let pick = |rows: &[ChoiceRow], k: usize| {
            let r = &rows[k];
            let j = rows[..k].iter().filter(|o| o.feature == r.feature).count();
            given.get(&r.feature).and_then(|v| v.get(j)).and_then(|v| r.options.iter().position(|o| o.0 == *v)).unwrap_or_else(|| default_pick(rows, k))
        };
        let Some((rows, ..)) = self.levelup_rows(&p, &pick) else { return "no class".into() };
        // Only this level's choices.
        let mut ignored: Vec<String> = chosen.keys().filter(|f| !rows.iter().any(|r| r.feature == **f)).cloned().collect();
        chosen.retain(|f, _| rows.iter().any(|r| r.feature == *f));
        // Only values the feature's rows offer (no Thief for a barbarian, no feat whose prerequisite
        // the character lacks); a given feature's rows without a value take their default.
        for (f, values) in chosen.iter_mut() {
            let feature_rows: Vec<(usize, &ChoiceRow)> = rows.iter().enumerate().filter(|(_, r)| r.feature == *f).collect();
            ignored.extend(values.iter().enumerate().filter(|(j, v)| !feature_rows.get(*j).is_some_and(|(_, r)| r.options.iter().any(|o| o.0 == **v))).map(|(_, v)| v.clone()));
            *values = feature_rows.iter().filter_map(|(k, r)| r.options.get(pick(&rows, *k)).map(|o| o.0.clone())).collect();
        }
        chosen.retain(|_, v| !v.is_empty());
        // (The rows of the features not given take their first options, as the window's Done.)
        let given: Vec<String> = chosen.keys().cloned().collect();
        for (k, r) in rows.iter().enumerate().filter(|(_, r)| !given.contains(&r.feature)) {
            if let Some((id, _)) = r.options.get(pick(&rows, k)) {
                chosen.entry(r.feature.clone()).or_default().push(id.clone());
            }
        }
        self.finish_levelup(&p, chosen.clone());
        self.levelup = None;
        format!("{}:{} {:?}{}", p.who, p.level, chosen, if ignored.is_empty() { String::new() } else { format!(" (not offered: {})", ignored.join(", ")) })
    }

    /// `levelup=`: `closed`, or the pending ones (`player:4 3:2`) with the open window's rows.
    pub(super) fn levelup_status(&self) -> String {
        // (Party members by name: `player:4 finn:3`.)
        let name = |who: &str| self.world.companions.iter().find(|m| format!("{}:{}", m.map, m.uid) == who).map_or(who.to_string(), |m| m.name.clone());
        let pending: Vec<String> = self.world.levelups.iter().map(|p| format!("{}:{}", name(&p.who), p.level)).collect();
        if pending.is_empty() {
            return "-".into();
        }
        format!("{}{}", pending.join(" "), if self.levelup.is_some() { "(open)" } else { "" })
    }

    /// The open level-up window's line about the level's features the game doesn't play out (None: it has none, or no
    /// window is open); for tests.
    pub fn levelup_story_line(&self) -> Option<String> {
        let _in = self.put_in_place();
        self.levelup.as_ref()?;
        let (_, c, hc, level) = self.levelup_window_rows(self.world.levelups.first()?)?;
        story_line(&c, &level_features(&c, &hc, level))
    }

    pub(super) fn draw_levelup(&self) {
        let (Some(w), Some(p)) = (&self.levelup, self.world.levelups.first()) else { return };
        let Some((name, ..)) = self.levelup_subject(&p.who) else { return };
        let _font = super::text::role(super::text::Role::Dialog);
        let Some((rows, c, hc, level)) = self.levelup_window_rows(p) else { return };
        let (rects, done) = levelup_layout(&rows.iter().map(|r| tr_any(&r.label)).collect::<Vec<_>>());
        let panel = levelup_panel(rows.len());
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5));
        skin::panel(panel.x, panel.y, panel.w, panel.h);
        // (Several classes: the class's level, and the character's.)
        let title = if level != p.level {
            format!("{name}: {}, {} {level} ({})", crate::lang::tr(&c.name), crate::lang::tr_ui("level"), crate::lang::tr_ui("character level {}").replacen("{}", &p.level.to_string(), 1))
        } else {
            format!("{name}: {}, {} {}", crate::lang::tr(&c.name), crate::lang::tr_ui("level"), p.level)
        };
        draw_plain(&title, panel.x + 24.0, panel.y + 40.0, 26.0, skin::highlight());
        // The level's features (the class's and the subclass's).
        let feats = level_features(&c, &hc, level);
        let names: Vec<String> = feats.iter().filter_map(|f| c.feature(f)).map(|f| crate::lang::tr(&f.name)).collect();
        let mut y = panel.y + 70.0;
        for line in super::text::wrap(&names.join(", "), 18.0, W - 48.0).into_iter().take(2) {
            draw_plain(&line, panel.x + 24.0, y, 18.0, skin::normal());
            y += 22.0;
        }
        // Those of them the game doesn't play out, by name (the text below is the selected row's alone).
        if let Some(line) = story_line(&c, &feats) {
            let size = super::text::fit_size(&line, 16.0, W - 48.0, 13.0);
            draw_plain(&super::text::fit_plain(&line, size, W - 48.0), panel.x + 24.0, y, size, skin::dim());
            y += 22.0;
        }
        // The selected row's feature text.
        let sel_feature = rows.get(w.sel).map(|r| r.feature.clone()).or_else(|| feats.first().cloned()).unwrap_or_default();
        let text = rows
            .get(w.sel)
            .and_then(|r| r.options.get(w.picks.get(w.sel).copied().unwrap_or(0)))
            .and_then(|(id, _)| c.feature(id).map(|f| told(f.text_only, crate::lang::tr(&f.text))).or_else(|| c.subclass(id).map(|s| crate::lang::tr(&s.description))).or_else(|| self.project.db.spell(id).map(|d| crate::lang::tr(&d.description))).or_else(|| self.feat_text(id)).or_else(|| self.project.db.class(id).map(|x| crate::lang::tr(&x.description))))
            .or_else(|| c.feature(&sel_feature).map(|f| told(f.text_only, crate::lang::tr(&f.text))))
            .unwrap_or_default();
        // Five lines of it, or as many as fit above the rows; a longer one scrolls (another pick's text from the top).
        let more = ((panel.y + 200.0 - y) / 19.0).floor().clamp(1.0, 4.0);
        let room = Rect::new(panel.x + 24.0, y - 16.0, W - 48.0, more * 19.0 + 22.0);
        self.scrolls.text("levelup", &text, room, panel.x + 24.0, y, y + more * 19.0, W - 48.0, &text, 16.0, 19.0, skin::dim());
        for (k, (row, r)) in rows.iter().zip(&rects).enumerate() {
            let active = k == w.sel;
            // (Smaller, then cut, when it would reach the value box: "Valeur de caractéristique".)
            let label = tr_any(&row.label);
            let room = r.x - panel.x - 34.0;
            let size = super::text::fit_size(&label, 20.0, room, 14.0);
            draw_plain(&super::text::fit_plain(&label, size, room), panel.x + 24.0, r.y + 24.0, size, if active { skin::highlight() } else { skin::dim() });
            draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(active, Color::new(0.12, 0.12, 0.18, 0.9)));
            if active {
                skin::cursor(*r, Color::new(1.0, 0.86, 0.45, 1.0));
            }
            let value = row.options.get(w.picks.get(k).copied().unwrap_or(0)).map_or(String::new(), |o| tr_any(&o.1));
            let value = super::text::fit_plain(&value, 20.0, r.w - 24.0 - super::text::measure_plain("<    >", 20.0).width);
            draw_plain(&format!("<  {value}  >"), r.x + 12.0, r.y + 24.0, 20.0, skin::normal());
        }
        let active = w.sel >= rows.len();
        if !skin::button_picture(done, active || done.contains(input::mouse_pos())) {
            draw_rectangle(done.x, done.y, done.w, done.h, skin::button_fill(active, Color::new(0.12, 0.12, 0.18, 0.9)));
            if active {
                skin::cursor(done, Color::new(1.0, 0.86, 0.45, 1.0));
            }
        }
        let w = super::text::measure_text("Done", None, 22, 1.0).width;
        draw_text("Done", done.x + (done.w - w) / 2.0, done.y + 26.0, 22.0, if active { skin::highlight() } else { skin::normal() });
        super::hints::draw_hint_in("{key:up}/{key:down}: select  -  {key:left}/{key:right}: change  -  {key:confirm}: next / done", panel.x + 24.0, skin::hint_baseline(panel.bottom()), 16.0, W - 48.0, skin::disabled());
    }
}

/// What the player's windows say of a feature, a trait or a feat the game doesn't play out (`text_only`).
const TEXT_ONLY: &str = "Not played out by the game: for the story only.";

/// `text` (a feature's, in the player's language) as the player's windows show it: [`TEXT_ONLY`] before that of one the
/// game doesn't play out, so it is seen where only the first lines are.
pub(super) fn told(text_only: bool, text: String) -> String {
    if text_only {
        format!("{}\n{text}", crate::lang::tr_ui(TEXT_ONLY))
    } else {
        text
    }
}

/// The features a class gives at `level`, its subclass's too.
fn level_features(c: &crate::classes::ClassDef, hc: &crate::classes::HeroClass, level: u32) -> Vec<String> {
    let mut feats: Vec<String> = c.levels.get(level as usize - 1).map(|l| l.features.clone()).unwrap_or_default();
    if let Some(sc) = c.subclass(&hc.subclass) {
        feats.extend(sc.levels.iter().filter(|(l, _)| *l == level).flat_map(|(_, f)| f.clone()));
    }
    feats
}

/// The names of those of `feats` the game doesn't play out, in a line of the player's language (None: it plays them all).
fn story_line(c: &crate::classes::ClassDef, feats: &[String]) -> Option<String> {
    let story: Vec<String> = feats.iter().filter_map(|f| c.feature(f)).filter(|f| f.text_only).map(|f| crate::lang::tr(&f.name)).collect();
    (!story.is_empty()).then(|| format!("{} {}", crate::lang::tr_ui("Not played out by the game, for the story only:"), story.join(", ")))
}

impl Game {
    /// A feat's text as the windows show it (`feat:<id>`): its prerequisite and description in the
    /// player's language (None: no feat).
    pub(super) fn feat_text(&self, pick: &str) -> Option<String> {
        let f = self.project.db.feat(pick.strip_prefix(crate::feats::PICK)?)?;
        let pre = f.prerequisite_text();
        let head = if pre.is_empty() { crate::lang::tr_ui(f.category.label()).into_owned() } else { format!("{} ({}: {})", crate::lang::tr_ui(f.category.label()), crate::lang::tr_ui("Prerequisite"), Self::prerequisite_shown(f)) };
        Some(told(f.text_only, format!("{head}. {}", crate::lang::tr(&f.description))))
    }

    /// A feat's prerequisite in the player's language ("Level 4+, Strength or Dexterity 13+").
    fn prerequisite_shown(f: &crate::feats::FeatDef) -> String {
        let p = &f.prerequisite;
        let mut parts = Vec::new();
        if p.level > 0 {
            parts.push(crate::lang::tr_ui("Level {}+").replacen("{}", &p.level.to_string(), 1));
        }
        if !p.abilities.is_empty() && p.score > 0 {
            parts.push(format!("{} {}+", p.abilities.iter().map(|a| crate::lang::tr_ui(a.name()).into_owned()).collect::<Vec<_>>().join(&format!(" {} ", crate::lang::tr_ui("or"))), p.score));
        }
        if p.feature != crate::feats::NeededFeature::None {
            parts.push(crate::lang::tr_ui(p.feature.label()).into_owned());
        }
        parts.join(", ")
    }
}

/// The rows' value boxes and the Done button (screen pixels) for rows with these labels (in the
/// player's language): the boxes start right of the longest label, keeping 300 px for the value.
fn levelup_layout(labels: &[String]) -> (Vec<Rect>, Rect) {
    let n = labels.len();
    let panel = levelup_panel(n);
    let top = panel.y + 220.0;
    let _font = super::text::role(super::text::Role::Dialog);
    let longest = labels.iter().map(|l| super::text::measure_plain(l, 20.0).width).fold(0.0, f32::max);
    let x = (longest + 44.0).clamp(260.0, W - 340.0);
    let w = (W - x - 40.0).min(420.0);
    let rows = (0..n).map(|k| Rect::new(panel.x + x, top + k as f32 * 38.0, w, 34.0)).collect();
    let done = Rect::new(panel.x + x, (top + n as f32 * 38.0 + 10.0).min(panel.bottom() - 60.0), 160.0, 38.0);
    (rows, done)
}

/// A text of the window in the player's language: content (feature, subclass names) or a
/// runtime text ("Expertise", skill names).
pub(super) fn tr_any(s: &str) -> String {
    let t = crate::lang::tr(s);
    if t != s {
        t
    } else {
        crate::lang::tr_ui(s).into_owned()
    }
}
