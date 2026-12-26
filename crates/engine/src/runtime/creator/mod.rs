//! Character creator, shown after "New game" when the project enables it. Its pages follow the
//! order of making an SRD 5.2.1 hero; a page the project has nothing for is skipped:
//!
//! 1. *Who*: a name, the race (the playable races and subraces), male / female, a model (the
//!    race's figures of that sex; without races the project's default figure for that sex and
//!    the other playable models of that sex), a colour for each colour feature of the model that
//!    offers colours, and the race's choices that colour it (a dragonborn's ancestry).
//! 2. *Class*: the class, the skills it lets the hero choose and level 1's other choices (a
//!    fighting style, a cleric's domain, a warlock's patron), the same rows the level-up window
//!    shows.
//! 3. *Background and ability scores* (one page: the background's increase is part of the
//!    scores): on the left the background, how the scores are set (standard array placed by the
//!    class's `ability_order`, swappable; point buy starting from that array; 4d6 rolls placed the
//!    same way), each ability's base, the background's increase beside it (+2 and +1, or +1 to
//!    each of the background's three abilities: the *Increase* row steps through the ways, a click
//!    on an ability's +N moves it; never above 20), the total and its modifier; on the right its
//!    equipment or its gold, the languages every hero chooses (and the background's), the race's
//!    other choices (a lineage, a skill, the size, the spellcasting ability of its spells) and
//!    level 1's expertise (which needs every skill the hero has), with what the background or the
//!    selected choice gives under them. A project without backgrounds or without ability methods
//!    gets the half it has.
//! 4. *Feats*: what the background's Origin feat and a race's feat (a human's Versatile: the feat
//!    itself chosen here) ask: Skilled's skills and tools, Magic Initiate's spell list, ability,
//!    cantrips and spell.
//! 5. *Spells*: the cantrips and spells a class picks at level 1 (a wizard's spellbook, a
//!    sorcerer's known spells), as a checklist.
//! 6. *Alignment and god* (0.42): the hero's alignment (one of the nine, unless the project
//!    switches the step off: `CharacterCreation::alignment`) and the god the hero worships (when the
//!    project has gods, pantheon by pantheon: a class of `CharacterCreation::god_classes` must
//!    choose one, every other may choose none), the god's holy symbol and what it stands for beside.
//! 7. *Starting equipment*: the starter store (`CharacterCreation::store`, a character's shop):
//!    the cart starts with the class's equipment (`ClassDef::equipment`, as far as the store has
//!    it), and the budget is the class's starting gold (`ClassDef::starting_gold`) or the
//!    equipment's price, whichever is more, so the kit always fits and any part of it can be
//!    swapped; what is left stays in the purse.
//!
//! Keyboard: typing edits the name (page 1; Backspace deletes), Up/Down select a row,
//! Left/Right change it (a store item: one less / more), Enter goes on (a spell: picks it, an
//! item: buys one), Esc goes back. Everything can be clicked; lists scroll with the wheel.

use std::collections::BTreeMap;

use gfx::prelude::*;

use super::skin;

use super::input::{self, Act};
use super::levelup::ChoiceRow;
use super::text::{draw_plain, draw_text, fit_plain, fit_size, measure_plain};
use super::{hints, levelup, paperdoll, shop_ui, text, ui, ui::panel, Game};
use crate::classes::{ClassDef, HeroClass};
use crate::defs::Appearance;
use crate::item_category::StoreTab;
use crate::races::{ChoiceKind, RaceDef};
use crate::srd::abilities::{self, Ability, AbilityMethod};
use crate::srd::Abilities;
use crate::state::Sex;

mod draw;
mod pages;
mod rules;
#[cfg(test)]
mod tests;

use draw::*;
use rules::*;

/// The key prefix under which a member the player made keeps the creator's feats among its class's choices
/// (`origin-feat-0`, `origin-feat-1`: the background's Origin feat, a race's).
const OWN_FEAT_PICKS: &str = "origin-feat-";

const W: f32 = 860.0;
const H: f32 = 640.0;
const MAX_NAME: usize = 16;
const ROW_H: f32 = 54.0;
/// The other pages' rows.
const ROW2_H: f32 = 44.0;
/// A list row (spells, the store).
const LIST_H: f32 = 30.0;

/// Options of a choice: (id, name).
type Options = Vec<(String, String)>;

/// Where a feat the creator asks about comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FeatFrom {
    /// The background's Origin feat.
    Background,
    /// The race's feat choice (a human's Versatile).
    Race,
}

/// A page of the creator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Who,
    Class,
    /// The background and the ability scores (its increase is part of them).
    Background,
    Feats,
    Spells,
    /// The alignment and the god (0.42).
    Beliefs,
    Store,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Who => "Create your character",
            Page::Class => "Class",
            Page::Background => "Background and ability scores",
            Page::Feats => "Feats",
            Page::Spells => "Spells",
            Page::Beliefs => "Alignment and god",
            Page::Store => "Starting equipment",
        }
    }

    /// The page's name in `creator=` (status).
    fn id(self) -> &'static str {
        match self {
            Page::Who => "who",
            Page::Class => "class",
            Page::Background => "background",
            Page::Feats => "feats",
            Page::Spells => "spells",
            Page::Beliefs => "beliefs",
            Page::Store => "store",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Name,
    /// Playable races (only when there is more than one).
    Race,
    Sex,
    /// Playable figures of the chosen sex (only when there is more than one).
    Body,
    /// A colour feature of the chosen figure and its pieces (index into `creator_all_features`)
    /// that offers colours.
    Feature(usize),
    /// A piece the player may choose (index into `CHOSEN_SLOTS`: hair, beard).
    Part(usize),
    /// How the scores are set.
    Method,
    /// An ability's base score (index into `Ability::ALL`).
    Ability(usize),
    /// Roll the six scores again (the *Roll* method).
    Reroll,
    /// A pick of a racial choice (choice index in the merged race, slot).
    Choice(usize, usize),
    /// The background.
    Background,
    /// How the background's increase is placed (index into its `increases`): the split and the
    /// abilities.
    BgIncrease,
    /// The background's equipment or its gold.
    BgGold,
    /// A language the hero chooses (slot): the creation's, then the background's.
    BgLanguage(usize),
    /// A row of the background's feat (index into `creator_feat_rows(.., Origin::Background)`).
    BgFeat(usize),
    /// A row of the race's feat (index into `creator_feat_rows(.., Origin::Race)`).
    RaceFeat(usize),
    /// The class.
    Class,
    /// A skill the class lets the hero choose (slot).
    ClassSkill(usize),
    /// A level 1 choice of the class (index into `creator_level_rows`).
    Level(usize),
    /// A cantrip or spell of the checklist (index into `creator_spell_list`).
    Spell(usize),
    /// An item of the starter store (index into `creator_store`).
    Item(usize),
    /// The hero's alignment (0.42).
    Alignment,
    /// The god the hero worships (0.42).
    God,
    Start,
    Back,
}

#[derive(Clone)]
pub(super) struct Creator {
    name: String,
    /// Chosen race (index into `creator_races`).
    race: usize,
    sex: Sex,
    /// Chosen figure per sex (index into `creator_bodies`).
    body: [usize; 2],
    /// The player chose a body by hand (the *Body* row): the class's build no longer changes it.
    body_by_hand: bool,
    /// Chosen colour per feature (by name) of the figure: 0 = as drawn (or the race's colour),
    /// k = the feature's colour k - 1.
    colors: BTreeMap<String, usize>,
    /// Chosen piece per slot: an index into `creator_part_options` (none = the figure's own).
    parts: BTreeMap<String, usize>,
    row: usize,
    time: f32,
    page: Page,
    /// Index into the project's ability methods.
    method: usize,
    /// Base ability scores (before the race's bonuses).
    base: Abilities,
    /// The class the base scores were placed for (the standard array follows the class).
    placed_for: Option<usize>,
    /// Racial choice index -> the picked option per slot (indices into its options).
    picks: BTreeMap<usize, Vec<usize>>,
    /// Index into the backgrounds (= their number: none).
    background: usize,
    /// The background's page was reached: until then nobody chose it (what it gives doesn't hold a class's skill back).
    background_seen: bool,
    /// Picked languages (indices into `bg_language_options`).
    bg_langs: Vec<usize>,
    /// How the background's increase is placed (index into its `increases`).
    bg_increase: usize,
    /// The background's gold instead of its equipment.
    bg_gold: bool,
    /// The picks of the background's feat's rows and the race's feat's (None = its default).
    bg_feat: Vec<Option<usize>>,
    race_feat: Vec<Option<usize>>,
    /// Index into the classes.
    class: usize,
    /// Picked skills of the class (indices into its options).
    class_skills: Vec<usize>,
    /// Level 1's choices: the picked option of each of `creator_level_rows` (None = its default).
    level: Vec<Option<usize>>,
    /// The cantrips and spells picked (ids).
    spells: Vec<String>,
    /// The alignment (index into `Alignment::NINE`).
    alignment: usize,
    /// The god (k = the k-th of `gods::in_order`, counted from 1; 0 = none).
    god: usize,
    /// The store's cart: item id -> how many.
    cart: BTreeMap<String, u32>,
    /// The class whose equipment the cart was filled with (filled again for another class).
    kit_for: Option<usize>,
    /// The store's filter tab.
    store_tab: StoreTab,
    /// The first list row shown (spells, the store).
    scroll: usize,
    /// A line under the page (a pick that isn't possible) and how long it stays.
    message: Option<(String, f32)>,
    /// What is still to pick or to spend was said: the next press goes on without it.
    go_anyway: bool,
    /// Run again on the step *Your party* for a member the player makes (0.44, `party_builder.rs`): the hero's pages
    /// (its store fills the member's bag), a name of its own, and its end adds the member.
    for_member: bool,
}

impl Creator {
    /// The name typed so far (the step *Your party* shows the hero's).
    pub(super) fn name(&self) -> &str {
        self.name.trim()
    }
}

impl Game {
    /// Name used when the creator is skipped (play-tests, old saves).
    pub(super) fn default_player_name(&self) -> String {
        let c = &self.project.config;
        let name = if c.creation.default_name.trim().is_empty() {
            self.project.db.character(&c.player).map(|d| d.name.clone()).unwrap_or_default()
        } else {
            c.creation.default_name.clone()
        };
        if name.trim().is_empty() { "Hero".into() } else { name }
    }

    /// The player definition's look with the creator's choices (and the race's colours where a
    /// feature is left as drawn).
    fn chosen_appearance(&self, c: &Creator) -> Appearance {
        let mut a = self.project.db.character(&self.project.config.player).map(|d| d.appearance.clone()).unwrap_or_default();
        let body = self.creator_body(c);
        let current = self.look(&a).model;
        if body != current {
            // Another look: the player character's colours were chosen for its own.
            a.colors.clear();
        }
        a.model = body;
        a.parts = self.creator_parts(c);
        let race = self.creator_race(c);
        for (_, name, colors, _) in self.creator_features(c) {
            match c.colors.get(&name).copied().unwrap_or(0) {
                0 => {
                    if let Some(col) = race.as_ref().and_then(|r| r.colors.get(&name)) {
                        a.colors.insert(name, *col);
                    }
                }
                n => {
                    a.colors.insert(name, colors[(n - 1) % colors.len()]);
                }
            }
        }
        // A choice that colours the model: its pick's colours (a dragonborn's ancestry).
        if let Some(r) = &race {
            for ci in self.color_choices(c) {
                if let Some(ch) = r.choices.get(ci) {
                    a.colors.extend(Self::choice_colors(c, ci, ch));
                }
            }
        }
        a
    }

    /// Opens the creator (from the title screen's "New game").
    pub(super) fn open_creator(&mut self) {
        while input::next_char().is_some() {} // drop keys typed before
        let sex = self.project.config.creation.sex.fixed().unwrap_or(Sex::Male);
        // The player character's own race comes first when it is playable.
        let own = self.project.db.character(&self.project.config.player).map(|d| d.race.clone()).unwrap_or_default();
        let race = self.creator_races().iter().position(|r| r.id == own).unwrap_or(0);
        let class = self.project.db.classes.iter().position(|c| c.id == "fighter").unwrap_or(0);
        let cl = self.project.db.classes.get(class);
        let base = self.creator_methods().first().map_or(self.project.config.rules.abilities, |m| Self::method_start(*m, cl));
        self.creator = Some(Creator {
            name: self.default_player_name(),
            race,
            sex,
            body: [0, 0],
            body_by_hand: false,
            colors: BTreeMap::new(),
            parts: BTreeMap::new(),
            row: 0,
            time: 0.0,
            page: Page::Who,
            method: 0,
            base,
            placed_for: Some(class),
            picks: BTreeMap::new(),
            background: 0,
            background_seen: false,
            bg_langs: Vec::new(),
            bg_increase: 0,
            bg_gold: false,
            bg_feat: Vec::new(),
            race_feat: Vec::new(),
            class,
            class_skills: Vec::new(),
            level: Vec::new(),
            spells: Vec::new(),
            // (Neutral, the middle of the nine.)
            alignment: 4,
            god: 0,
            cart: BTreeMap::new(),
            kit_for: None,
            store_tab: StoreTab::All,
            scroll: 0,
            message: None,
            go_anyway: false,
            for_member: false,
        });
        self.suggest_build();
    }

    /// Opens the creator again for a party member the player makes on the step *Your party* (0.44): the same pages,
    /// no name yet.
    pub(super) fn open_member_creator(&mut self) {
        self.open_creator();
        if let Some(c) = &mut self.creator {
            c.for_member = true;
            c.name.clear();
        }
    }

    /// The chosen class's build (`ClassDef::build`) as the body of both sexes, the race's first
    /// when the class names none or the race has no body of it; nothing once the player chose a
    /// body by hand.
    fn suggest_build(&mut self) {
        let Some(c) = self.creator.as_ref().filter(|c| !c.body_by_hand) else { return };
        let build = self.project.db.classes.get(c.class).map(|cl| cl.build.clone()).unwrap_or_default();
        let race = self.creator_race(c);
        let mut body = [0, 0];
        for sex in [Sex::Male, Sex::Female] {
            let want = race.as_ref().and_then(|r| r.body_of_build(sex, &build));
            body[sex as usize] = want.and_then(|w| self.creator_bodies(race.as_ref(), sex).iter().position(|b| b == w)).unwrap_or(0);
        }
        let c = self.creator.as_mut().unwrap();
        if c.body != body {
            // (Another figure: other colours and pieces, as the Body row changes them.)
            c.body = body;
            c.colors.clear();
            c.parts.clear();
        }
    }

    /// Shows a line under the page for a few seconds (a runtime text, translated).
    fn creator_say(&mut self, text: String) {
        if let Some(c) = &mut self.creator {
            c.message = Some((text, 3.0));
        }
    }

    /// Steps the choice of a row.
    fn change_row(&mut self, row: Row, step: i32) {
        // (What was still to choose is asked again after a change.)
        if let Some(c) = self.creator.as_mut().filter(|c| c.go_anyway) {
            (c.message, c.go_anyway) = (None, false);
        }
        match row {
            Row::Ability(i) => return self.change_score(i, step),
            Row::BgIncrease => return self.step_increase(step),
            _ => {}
        }
        let feats = self.feats_picked(row);
        let skills = self.creator.as_ref().map(|c| self.creator_class_skills(c)).unwrap_or_default();
        self.change_row_only(row, step);
        self.keep_feats_picked(feats);
        if row == Row::Background {
            // (What was said of the background before it no longer holds.)
            self.creator.as_mut().unwrap().message = None;
            self.say_skills_moved(&skills);
        }
        // (Another class or race: the class's build, unless a body was chosen by hand.)
        if matches!(row, Row::Class | Row::Race) {
            self.suggest_build();
        }
        // (Other scores, a race's +1 or another background: the increase kept within 20.)
        self.fit_increase();
    }

    /// What was picked by hand for the feats (background's, race's) but the one `row` belongs to: the label and id of each
    /// row. What a feat offers follows what the hero has from elsewhere, and its picks are places in that list.
    fn feats_picked(&self, row: Row) -> [Vec<Option<(String, String)>>; 2] {
        let Some(c) = &self.creator else { return Default::default() };
        [FeatFrom::Background, FeatFrom::Race].map(|from| {
            if matches!((from, row), (FeatFrom::Background, Row::BgFeat(_)) | (FeatFrom::Race, Row::RaceFeat(_))) {
                return Vec::new();
            }
            let rows = self.creator_feat_rows(c, from);
            let picks = if from == FeatFrom::Background { &c.bg_feat } else { &c.race_feat };
            rows.iter().enumerate().map(|(k, r)| picks.get(k).copied().flatten().and_then(|p| r.options.get(p)).map(|(id, _)| (r.label.clone(), id.clone()))).collect()
        })
    }

    /// The feats' picks found again in what is offered now ([`Game::feats_picked`]); one no longer offered is its default.
    fn keep_feats_picked(&mut self, was: [Vec<Option<(String, String)>>; 2]) {
        for (from, was) in [FeatFrom::Background, FeatFrom::Race].into_iter().zip(was) {
            for (k, picked) in was.iter().enumerate() {
                let (Some((label, id)), Some(c)) = (picked, &self.creator) else { continue };
                let rows = self.creator_feat_rows(c, from);
                let now = rows.get(k).filter(|r| r.label == *label).and_then(|r| r.options.iter().position(|(o, _)| o == id));
                let c = self.creator.as_mut().unwrap();
                let picks = if from == FeatFrom::Background { &mut c.bg_feat } else { &mut c.race_feat };
                // (Cleared by the change itself: another class, another background.)
                if let Some(p) = picks.get_mut(k).filter(|p| p.is_some()) {
                    *p = now;
                }
            }
        }
    }

    /// Says which of the class's skills (`was` before) the background gives now, and what is picked in its place.
    fn say_skills_moved(&mut self, was: &[String]) {
        let Some(c) = &self.creator else { return };
        let now = self.creator_class_skills(c);
        let named = |l: Vec<&String>| l.iter().map(|s| crate::lang::tr_ui(&abilities::proficiency_name(&abilities::proficiency_id(s))).into_owned()).collect::<Vec<_>>().join(", ");
        let gone = named(was.iter().filter(|s| !now.contains(s)).collect());
        let new = named(now.iter().filter(|s| !was.contains(s)).collect());
        if !gone.is_empty() && !new.is_empty() {
            let text = crate::lang::tr_ui("{} is the background's now, the class gives {}.").replacen("{}", &gone, 1).replacen("{}", &new, 1);
            self.creator_say(text);
            self.creator.as_mut().unwrap().message.as_mut().unwrap().1 = 8.0;
        }
    }

    fn change_row_only(&mut self, row: Row, step: i32) {
        let Some(c) = self.creator.as_ref() else { return };
        let race = self.creator_race(c);
        let n = match row {
            Row::Race => self.creator_races().len(),
            Row::Body => self.creator_bodies(race.as_ref(), c.sex).len(),
            // "As drawn" and the feature's colours.
            Row::Feature(k) => self.creator_features(c).into_iter().find(|f| f.0 == k).map_or(0, |f| f.2.len() + 1),
            Row::Part(k) => self.creator_part_options(&self.creator_body(c), crate::defs::CHOSEN_SLOTS[k]).0.len(),
            Row::Method => self.creator_methods().len(),
            Row::Background => self.project.db.backgrounds.len() + 1,
            Row::Class => self.project.db.classes.len(),
            Row::Alignment => crate::alignment::Alignment::NINE.len(),
            Row::God => self.project.db.gods.len() + 1,
            _ => 0,
        }
        .max(1) as i32;
        let methods = self.creator_methods();
        let choice = match row {
            Row::Choice(ci, _) => race.as_ref().and_then(|r| r.choices.get(ci).cloned()),
            _ => None,
        };
        let choice_opts = choice.as_ref().map_or(Vec::new(), |ch| self.choice_options(c, ch));
        let choice_picks = match (row, &choice) {
            (Row::Choice(ci, _), Some(ch)) => self.race_picked(c, ci, ch, &choice_opts),
            _ => Vec::new(),
        };
        // (What a skill's row passes over: the hero has it from elsewhere.)
        let held = match (row, &choice) {
            (Row::ClassSkill(_), _) => self.creator_class(c).map_or(Vec::new(), |cl| Self::held_at(&cl.skill_options, &self.held_for_class(c))),
            (Row::Choice(ci, _), Some(ch)) if matches!(ch.kind, ChoiceKind::Skill | ChoiceKind::Tool) => Self::held_at(&choice_opts, &self.held_for_race(c, ci)),
            _ => Vec::new(),
        };
        let class_picks = self.class_skills_picked(c);
        let bg_opts = self.bg_language_options(c, race.as_ref()).len();
        let bg_choose = self.language_count(c);
        // (A feat's rows: their picks so far, distinct among rows of the same kind.)
        let feat_rows = match row {
            Row::BgFeat(_) => self.creator_feat_rows(c, FeatFrom::Background),
            Row::RaceFeat(_) => self.creator_feat_rows(c, FeatFrom::Race),
            _ => Vec::new(),
        };
        let feat_picks: Vec<usize> = (0..feat_rows.len()).map(|k| Self::feat_pick(if matches!(row, Row::BgFeat(_)) { &c.bg_feat } else { &c.race_feat }, &feat_rows, k)).collect();
        let cl_n = self.creator_class(c).map_or(0, |cl| cl.skill_options.len());
        let level = self.creator_level_rows(c);
        let level_picks: Vec<usize> = (0..level.len()).map(|k| Self::level_pick(c, &level, k)).collect();
        let fixed = self.project.config.creation.sex.fixed().is_some();
        let classes = self.project.db.classes.clone();
        let feature = match row {
            Row::Feature(k) => self.creator_features(c).into_iter().find(|f| f.0 == k).map(|f| f.1),
            _ => None,
        };
        let own_part = match row {
            Row::Part(k) => self.creator_part_options(&self.creator_body(c), crate::defs::CHOSEN_SLOTS[k]).1,
            _ => 0,
        };
        let c = self.creator.as_mut().unwrap();
        let cycle = |v: &mut usize| *v = (*v as i32 + step).rem_euclid(n) as usize;
        // The next option no other slot of a choice holds, nor the hero from elsewhere (its own when there is none).
        let next_free = |picks: &[usize], slot: usize, n: usize| {
            let mut k = picks[slot];
            for _ in 0..n {
                k = (k as i32 + step).rem_euclid(n as i32) as usize;
                if !held.contains(&k) && !picks.iter().enumerate().any(|(s, p)| s != slot && *p == k) {
                    return k;
                }
            }
            picks[slot]
        };
        match row {
            Row::Race => {
                cycle(&mut c.race);
                // Another race has other figures, colours and choices.
                c.body = [0, 0];
                c.colors.clear();
                c.parts.clear();
                c.picks.clear();
                c.bg_langs.clear();
                c.level.clear();
                c.race_feat.clear();
            }
            Row::Sex if !fixed => {
                c.sex = if c.sex == Sex::Male { Sex::Female } else { Sex::Male };
                c.colors.clear();
                c.parts.clear();
            }
            Row::Body => {
                cycle(&mut c.body[c.sex as usize]);
                c.body_by_hand = true;
                c.colors.clear();
                c.parts.clear();
            }
            Row::Feature(_) => {
                if let Some(name) = feature {
                    cycle(c.colors.entry(name).or_insert(0));
                }
            }
            Row::Part(k) => cycle(c.parts.entry(crate::defs::CHOSEN_SLOTS[k].to_string()).or_insert(own_part)),
            Row::Method => {
                cycle(&mut c.method);
                c.base = Self::method_start(methods[c.method % methods.len()], classes.get(c.class));
            }
            Row::Reroll => c.base = Self::method_start(AbilityMethod::Roll, classes.get(c.class)),
            Row::Choice(ci, slot) => {
                let Some(ch) = choice else { return };
                let n = choice_opts.len();
                let mut picks = choice_picks;
                if n > picks.len() {
                    picks[slot] = next_free(&picks, slot, n);
                }
                c.picks.insert(ci, picks);
                if ch.kind == ChoiceKind::Language {
                    c.bg_langs.clear();
                }
                if ch.kind == ChoiceKind::Feat {
                    c.race_feat.clear();
                }
                // (Skills picked here change what expertise offers.)
                c.level.clear();
            }
            Row::Background => {
                cycle(&mut c.background);
                c.bg_langs.clear();
                c.bg_increase = 0;
                c.bg_gold = false;
                c.bg_feat.clear();
                // (The race's feat may be the background's now, or no longer.)
                c.race_feat.clear();
                c.level.retain(|_| false);
            }
            Row::BgGold => c.bg_gold = !c.bg_gold,
            Row::Alignment => cycle(&mut c.alignment),
            Row::God => cycle(&mut c.god),
            Row::BgFeat(k) | Row::RaceFeat(k) => {
                let Some(r) = feat_rows.get(k) else { return };
                let n = r.options.len();
                if n == 0 {
                    return;
                }
                let same: Vec<usize> = feat_rows.iter().enumerate().filter(|(_, o)| o.label == r.label).map(|(j, _)| j).collect();
                let picks: Vec<usize> = same.iter().map(|j| feat_picks[*j]).collect();
                let slot = same.iter().position(|j| *j == k).unwrap_or(0);
                let pick = if n > picks.len() { next_free(&picks, slot, n) } else { (feat_picks[k] as i32 + step).rem_euclid(n as i32) as usize };
                let store = if matches!(row, Row::BgFeat(_)) { &mut c.bg_feat } else { &mut c.race_feat };
                if store.len() < feat_rows.len() {
                    store.resize(feat_rows.len(), None);
                }
                store[k] = Some(pick);
                // (Another spell list: other spells.)
                if r.label == "Spell list" {
                    for (j, o) in feat_rows.iter().enumerate() {
                        if o.label != "Spell list" {
                            store[j] = None;
                        }
                    }
                }
            }
            Row::Class => {
                cycle(&mut c.class);
                // Another class: other skills, level 1 choices, spells, gold and its scores.
                c.class_skills.clear();
                c.level.clear();
                c.spells.clear();
                c.cart.clear();
                c.kit_for = None;
                // (The class's skills change what Skilled offers.)
                c.bg_feat.clear();
                c.race_feat.clear();
            }
            Row::ClassSkill(slot) => {
                let mut picks = class_picks;
                if cl_n > picks.len() && slot < picks.len() {
                    picks[slot] = next_free(&picks, slot, cl_n);
                }
                c.class_skills = picks;
                c.level.clear();
            }
            Row::BgLanguage(slot) => {
                let mut picks = Self::bg_picked(c, bg_choose, bg_opts);
                if bg_opts > picks.len() && slot < picks.len() {
                    picks[slot] = next_free(&picks, slot, bg_opts);
                }
                c.bg_langs = picks;
            }
            Row::Level(k) => {
                let Some(r) = level.get(k) else { return };
                let n = r.options.len();
                if n == 0 {
                    return;
                }
                // (Distinct from the other rows of the same feature: two expertise skills.)
                let same: Vec<usize> = level.iter().enumerate().filter(|(_, o)| o.feature == r.feature).map(|(j, _)| j).collect();
                let picks: Vec<usize> = same.iter().map(|j| level_picks[*j]).collect();
                let slot = same.iter().position(|j| *j == k).unwrap_or(0);
                let pick = if n > picks.len() { next_free(&picks, slot, n) } else { (level_picks[k] as i32 + step).rem_euclid(n as i32) as usize };
                if c.level.len() < level.len() {
                    c.level.resize(level.len(), None);
                }
                c.level[k] = Some(pick);
            }
            _ => {}
        }
    }

    /// Picks or drops spell `k` of the checklist.
    fn toggle_spell(&mut self, k: usize) {
        let Some(c) = &self.creator else { return };
        let list = self.creator_spell_list(c);
        let Some((id, cantrip)) = list.get(k).cloned() else { return };
        if let Some((_, whence)) = self.held_cantrips(c).into_iter().find(|(h, _)| cantrip && *h == id) {
            let name = self.project.db.spell(&id).map_or(id.clone(), |s| crate::lang::tr(&s.name));
            self.creator_say(format!("{name}: {}", crate::lang::tr_ui("already yours ({})").replacen("{}", &whence, 1)));
            return;
        }
        let (nc, ns, _, _) = self.creator_spell_choices(c);
        let (pc, ps) = self.creator_spell_counts(c);
        let c = self.creator.as_mut().unwrap();
        if let Some(at) = c.spells.iter().position(|s| *s == id) {
            c.spells.remove(at);
            (c.message, c.go_anyway) = (None, false);
            return;
        }
        let (have, most) = if cantrip { (pc, nc) } else { (ps, ns) };
        if have >= most {
            let what = if cantrip { "You know {} cantrips: drop one first." } else { "You know {} spells: drop one first." };
            let t = crate::lang::tr_ui(what).replacen("{}", &most.to_string(), 1);
            self.creator_say(t);
            return;
        }
        c.spells.push(id);
        (c.message, c.go_anyway) = (None, false);
    }

    /// Buys one more of store item `k` (`more`) or puts one back.
    fn change_cart(&mut self, k: usize, more: bool) {
        let Some(c) = &self.creator else { return };
        let Some((id, price)) = self.creator_store(c).get(k).cloned() else { return };
        // (With the item in the cart: it may make the class's equipment whole.)
        let mut with = c.clone();
        *with.cart.entry(id.clone()).or_insert(0) += 1;
        let (gold, spent) = self.creator_purse(&with);
        debug_assert!(!more || spent >= price);
        let c = self.creator.as_mut().unwrap();
        if more {
            if spent > gold {
                self.creator_say(crate::lang::tr_ui("Not enough money.").into_owned());
                return;
            }
            *c.cart.entry(id).or_insert(0) += 1;
        } else if let Some(n) = c.cart.get_mut(&id) {
            *n -= 1;
            if *n == 0 {
                c.cart.remove(&id);
            }
        }
    }

    /// Next (the last page: start the adventure).
    fn creator_forward(&mut self) {
        let Some(c) = &self.creator else { return };
        if let Some(why) = self.creator_page_missing(c) {
            self.creator_say(why);
            return;
        }
        let pages = self.creator_pages(c);
        let at = pages.iter().position(|p| *p == c.page).unwrap_or(0);
        // Points not spent and picks not made are said once, then the next press goes on without them.
        let left = self.creator_left(c, at + 1 >= pages.len());
        if !left.is_empty() && !c.go_anyway {
            let text = crate::lang::tr_ui("Still to choose: {}. Go on again to leave it so.").replacen("{}", &left, 1);
            let c = self.creator.as_mut().unwrap();
            (c.message, c.go_anyway) = (Some((text, f32::INFINITY)), true);
            return;
        }
        let Some(next) = pages.get(at + 1).copied() else {
            // (A member made on *Your party* joins the list there; the hero goes on to *Your party* when the game has
            // the step, else into the game.)
            if c.for_member {
                self.member_created();
            } else if self.party_step() {
                let hero = self.creator.take();
                self.open_party_builder(hero);
            } else {
                self.start_created();
            }
            return;
        };
        let class = c.class;
        let cl = self.project.db.classes.get(class).cloned();
        let method = self.creator_method(c);
        let kit = (next == Page::Store && c.kit_for != Some(class)).then(|| self.creator_kit(c).0);
        let (skills, feats) = (self.creator_class_skills(c), self.feats_picked(Row::Start));
        let c = self.creator.as_mut().unwrap();
        // The store's cart starts with the class's equipment (again for a class picked since);
        // the player swaps what they like.
        if let Some(kit) = kit {
            c.cart = kit;
            c.kit_for = Some(class);
        }
        // The scores follow the class: placed again for a class picked since.
        if next == Page::Background && c.placed_for != Some(class) {
            if let Some(m) = method {
                c.base = Self::method_start(m, cl.as_ref());
            }
            c.placed_for = Some(class);
        }
        c.page = next;
        c.background_seen |= next == Page::Background;
        c.row = 0;
        c.scroll = 0;
        (c.message, c.go_anyway) = (None, false);
        self.fit_increase();
        // (The background counts from its page on.)
        if next == Page::Background {
            self.keep_feats_picked(feats);
            self.say_skills_moved(&skills);
        }
    }

    /// Back (the first page: to the title screen).
    fn creator_backward(&mut self) {
        let Some(c) = &self.creator else { return };
        let pages = self.creator_pages(c);
        let at = pages.iter().position(|p| *p == c.page).unwrap_or(0);
        match at.checked_sub(1).and_then(|k| pages.get(k)).copied() {
            Some(prev) => {
                let c = self.creator.as_mut().unwrap();
                c.page = prev;
                c.row = 0;
                c.scroll = 0;
                (c.message, c.go_anyway) = (None, false);
            }
            // (The first page: a member's creator goes back to *Your party*, the hero's to the title screen.)
            None => self.creator = None,
        }
    }

    /// Level 1's picks made in the creator (feature -> option ids, `cantrips` and `spells`).
    fn creator_level_picks(&self, c: &Creator) -> BTreeMap<String, Vec<String>> {
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let rows = self.creator_level_rows(c);
        for (k, r) in rows.iter().enumerate() {
            if let Some((id, _)) = r.options.get(Self::level_pick(c, &rows, k)) {
                out.entry(r.feature.clone()).or_default().push(id.clone());
            }
        }
        for (id, cantrip) in self.creator_spells_picked(c) {
            out.entry(if cantrip { "cantrips" } else { "spells" }.to_string()).or_default().push(id);
        }
        out
    }

    pub(super) fn start_created(&mut self) {
        let Some(c) = self.creator.take() else { return };
        let appearance = self.chosen_appearance(&c);
        let race = self.creator_race(&c).map(|r| r.id.clone()).unwrap_or_default();
        let base = self.creator_method(&c).map(|_| c.base);
        let choices = self.creator_choices(&c);
        let background = self.creator_background(&c).map(|b| b.id.clone()).unwrap_or_default();
        let class = self.creator_class(&c).map(|cl| cl.id.clone()).unwrap_or_default();
        let class_skills = self.creator_class_skills(&c);
        let level_picks = self.creator_level_picks(&c);
        // The store: what was bought and the gold left, instead of the class's equipment.
        let store = (!self.creator_store_all(&c).is_empty()).then(|| {
            let (gold, spent) = self.creator_purse(&c);
            (c.cart.iter().map(|(id, n)| (id.clone(), *n)).collect(), gold.saturating_sub(spent))
        });
        let feats = self.creator_feats(&c);
        let background_gold = c.bg_gold && self.creator_background(&c).is_some_and(|b| b.gold > 0);
        let alignment = self.creator_alignment(&c);
        let god = self.creator_god(&c).map(|g| g.id.clone()).unwrap_or_default();
        let name = c.name.trim().to_string();
        self.new_game();
        self.world.person.name = if name.is_empty() { self.default_player_name() } else { name };
        self.world.person.sex = c.sex;
        self.world.person.appearance = Some(appearance);
        self.begin_as_hero(super::races::HeroChoices { race, base, choices, background, class, class_skills, level_picks, store, background_gold, feats });
        self.world.person.alignment = alignment;
        self.world.person.god = god;
        self.close_title();
    }

    /// A member made on *Your party* (0.44): what the game keeps of the creator's choices (`state::OwnMember`, its uid
    /// given when it joins), everything the hero keeps: its definition with the race, the scores with the background's
    /// increase, the proficiencies, the languages and the defenses of the race and the background, the alignment (its
    /// stat block's), the class with level 1's picks and spells, the race's choices and the feats (the background's
    /// Origin feat and a race's, among the class's choices: their benefits count as a member's feats do), the look, the
    /// name, and what it carries: the store's purchases (else the class's equipment) and the background's equipment
    /// (the armor, a weapon and a shield worn, the clothes the player character wears); its background and god; and the
    /// gold it brings to the hero's purse (what the store left, the background's gold).
    fn creator_member_def(&self, c: &Creator) -> super::party_builder::OwnMade {
        let db = &self.project.db;
        let hero = self.creator_hero(c);
        let mut abilities = hero.abilities;
        let race = self.creator_race(c);
        let cl = self.creator_class(c);
        let feats = self.creator_feats(c);
        // (Without a class there are no class choices to keep the feats in: their increases go on the scores.)
        if cl.is_none() {
            for f in &feats {
                crate::feats::raise(db, &mut abilities, &f.as_picks());
            }
        }
        let mut proficiencies: Vec<String> = hero.proficiencies.iter().cloned().collect();
        for s in self.creator_class_skills(c) {
            if !proficiencies.contains(&s) {
                proficiencies.push(s);
            }
        }
        // What it carries: the store's purchases (else the class's equipment), the class's kit order first; and the
        // background's equipment, unless its gold was chosen.
        let background = self.creator_background(c);
        let background_gold = c.bg_gold && background.is_some_and(|b| b.gold > 0);
        let store = !self.creator_store_all(c).is_empty();
        let mut gear: Vec<(String, u32)> = Vec::new();
        let mut add = |item: &str, n: u32| match gear.iter_mut().find(|(i, _)| i == item) {
            Some((_, k)) => *k += n,
            None => gear.push((item.to_string(), n)),
        };
        if store {
            let kit: Vec<String> = cl.map(|cl| cl.equipment.iter().map(|s| s.item.clone()).collect()).unwrap_or_default();
            let mut bought: Vec<(&String, &u32)> = c.cart.iter().collect();
            bought.sort_by_key(|(i, _)| kit.iter().position(|k| k == *i).unwrap_or(usize::MAX));
            for (i, n) in bought.into_iter().filter(|(_, n)| **n > 0) {
                add(i, *n);
            }
        } else {
            for s in cl.into_iter().flat_map(|cl| cl.equipment.iter()).filter(|s| !s.item.is_empty() && s.count > 0) {
                add(&s.item, s.count);
            }
        }
        let mut gifts = background.map(|b| b.equipment.clone()).unwrap_or_default();
        if let Some(cl) = cl {
            let bought: Vec<(String, u32)> = c.cart.iter().map(|(i, n)| (i.clone(), *n)).collect();
            super::races::give_once(db, cl, store.then_some(&bought[..]), &mut gifts);
        }
        if !background_gold {
            for s in gifts.iter().filter(|s| !s.item.is_empty() && s.count > 0) {
                add(&s.item, s.count);
            }
        }
        let mut gold = if store {
            let (budget, spent) = self.creator_purse(c);
            budget.saturating_sub(spent)
        } else {
            cl.map_or(0, |cl| cl.equipment_gold * 100)
        };
        if background_gold {
            gold += background.map_or(0, |b| b.gold * 100);
        }
        let ids: Vec<&str> = gear.iter().map(|(i, _)| i.as_str()).collect();
        let (armor, weapon, shield) = super::races::starting_wear(db, &ids);
        let player = db.character(&self.project.config.player);
        let mut equipment = crate::state::Equipment { clothing: player.and_then(|p| p.equipment.clothing.clone()), ..Default::default() };
        let mut worn = |id: Option<String>, slot: &mut Option<crate::inventory::ItemStack>| {
            if let Some(id) = id {
                *slot = Some(crate::inventory::ItemStack::new(&id, 1));
                if let Some((_, n)) = gear.iter_mut().find(|(i, _)| *i == id) {
                    *n -= 1;
                }
            }
        };
        worn(armor, &mut equipment.body);
        worn(weapon, &mut equipment.weapon);
        worn(shield, &mut equipment.offhand);
        let inventory: Vec<crate::inventory::ItemStack> = gear.iter().filter(|(_, n)| *n > 0).map(|(i, n)| crate::inventory::ItemStack::new(i, *n)).collect();
        // Hit points at level 1 (the class's hit die and CON; the game counts them again by the class).
        let hp = (cl.map_or(8, |cl| cl.hit_die.max(1) as i32) + abilities.modifier(Ability::Con)).max(1);
        let stats = crate::srd::StatBlock {
            name: c.name.trim().to_string(),
            abilities,
            hp,
            ac: 10 + abilities.modifier(Ability::Dex),
            speed_ft: 30,
            darkvision_ft: race.as_ref().map_or(0, |r| r.darkvision_ft),
            proficiencies,
            languages: hero.languages.iter().cloned().collect::<Vec<_>>().join(", "),
            resistances: hero.resistances.iter().cloned().collect(),
            alignment: self.creator_alignment(c),
            creature_type: "humanoid".into(),
            ..Default::default()
        };
        // Its class's choices: level 1's picks and spells, the race's choices (a lineage, an ancestry: a member's race
        // finds them there) and the feats (each under a key of its own: a feat's increase is bounded by its own maximum).
        let class = cl.map(|cl| {
            let mut picks = self.creator_level_picks(c);
            for (k, v) in self.creator_choices(c) {
                if k != crate::backgrounds::ABILITY_POINTS && k != crate::races::CHOSEN_LANGUAGES && !v.is_empty() {
                    picks.entry(k).or_insert(v);
                }
            }
            for (n, f) in feats.iter().enumerate() {
                picks.insert(format!("{}{n}", OWN_FEAT_PICKS), f.as_picks());
            }
            HeroClass { class: cl.id.clone(), picks, ..Default::default() }
        });
        let def = crate::defs::CharacterDef {
            name: c.name.trim().to_string(),
            race: race.as_ref().map(|r| r.id.clone()).unwrap_or_default(),
            sex: Some(c.sex),
            speed: player.map_or(crate::defs::CharacterDef::default().speed, |p| p.speed),
            hitbox: player.map_or(crate::defs::CharacterDef::default().hitbox, |p| p.hitbox),
            combatant: true,
            appearance: self.chosen_appearance(c),
            equipment,
            inventory,
            stats: Some(stats),
            class,
            level: 1,
            ..Default::default()
        };
        let member = crate::state::OwnMember { uid: 0, def, background: background.map(|b| b.id.clone()).unwrap_or_default(), god: self.creator_god(c).map(|g| g.id.clone()).unwrap_or_default() };
        super::party_builder::OwnMade { member, gold }
    }

    /// The member made in the creator joins the list on *Your party* (the creator closes).
    fn member_created(&mut self) {
        let Some(c) = self.creator.take() else { return };
        let made = self.creator_member_def(&c);
        self.add_own_member(made);
    }

    /// Handles the open creator. Returns false when it isn't open.
    pub(super) fn update_creator(&mut self, dt: f32) -> bool {
        let Some(c) = &mut self.creator else { return false };
        c.time += dt;
        if let Some((_, left)) = &mut c.message {
            *left -= dt;
            if *left <= 0.0 {
                c.message = None;
            }
        }
        while let Some(ch) = input::next_char() {
            if c.page == Page::Who && !ch.is_control() && c.name.chars().count() < MAX_NAME {
                c.name.push(ch);
            }
        }
        if c.page == Page::Who && input::pressed(KeyCode::Backspace) {
            c.name.pop();
        }
        // The name field takes typed text: arrows and Enter / Escape navigate.
        if input::act_pressed(Act::Cancel) {
            self.creator_backward();
            return true;
        }
        let Some(c) = &self.creator else { return true };
        let rows = self.creator_rows(c);
        let n = rows.len();
        // A fixed sex can't be changed: its row is skipped.
        let fixed = self.project.config.creation.sex.fixed().is_some();
        let step = |r: usize, d: usize| {
            let k = (r + d) % n;
            if fixed && rows[k] == Row::Sex { (k + d) % n } else { k }
        };
        let mut row = c.row.min(n - 1);
        if input::nav_pressed(Act::Down) {
            row = step(row, 1);
        }
        if input::nav_pressed(Act::Up) {
            row = step(row, n - 1);
        }
        let (left, right) = (input::nav_pressed(Act::Left), input::nav_pressed(Act::Right));
        // The store's filter: Tab / Shift+Tab step through its tabs, 1-6 pick one.
        if c.page == Page::Store {
            let tabs = self.creator_store_tabs(c);
            if !tabs.is_empty() {
                let at = tabs.iter().position(|t| *t == c.store_tab).unwrap_or(0);
                let pick = if input::act_pressed(Act::NextTab) {
                    Some((at + 1) % tabs.len())
                } else if input::act_pressed(Act::PrevTab) {
                    Some((at + tabs.len() - 1) % tabs.len())
                } else {
                    Act::QUICK.iter().position(|a| input::act_pressed(*a)).filter(|k| *k < tabs.len())
                };
                if let Some(k) = pick {
                    self.set_creator_store_tab(tabs[k]);
                    return true;
                }
            }
        }
        if let Some(c) = &mut self.creator {
            c.row = row;
            // The wheel scrolls a list, the selected row along when it would leave the view (on
            // Start / Back the list just scrolls).
            let wheel = input::wheel();
            let lists = rows.iter().filter(|r| matches!(r, Row::Spell(_) | Row::Item(_))).count();
            let shown = Self::creator_list_shown(c.page);
            // (Over a description that scrolls, the wheel scrolls that.)
            if wheel != 0.0 && lists > 0 && !self.windows.scrolls.over(input::mouse_pos()) {
                match rows.get(c.row) {
                    Some(Row::Spell(k) | Row::Item(k)) => {
                        let mut sel = *k;
                        super::ui::wheel_list(&mut sel, &mut c.scroll, lists, shown, wheel);
                        c.row = rows.iter().position(|r| matches!(r, Row::Spell(x) | Row::Item(x) if *x == sel)).unwrap_or(c.row);
                    }
                    _ => {
                        let mut none = c.scroll;
                        super::ui::wheel_list(&mut none, &mut c.scroll, lists, shown, wheel);
                    }
                }
            }
            self.creator_keep_in_view(&rows);
        }
        match rows[row] {
            Row::Start | Row::Back if left || right => {
                let other = rows.iter().position(|r| *r == if rows[row] == Row::Start { Row::Back } else { Row::Start }).unwrap_or(row);
                self.creator.as_mut().unwrap().row = other;
            }
            Row::Spell(k) if left || right => {
                let on = self.creator.as_ref().is_some_and(|c| self.creator_spell_list(c).get(k).is_some_and(|s| c.spells.contains(&s.0)));
                if on != right {
                    self.toggle_spell(k);
                }
            }
            Row::Item(k) if left || right => self.change_cart(k, right),
            r if left => self.change_row(r, -1),
            r if right => self.change_row(r, 1),
            _ => {}
        }
        if input::pressed(KeyCode::Enter) {
            match rows.get(row) {
                Some(Row::Back) => self.creator_backward(),
                Some(Row::Reroll) => self.change_row(Row::Reroll, 1),
                Some(Row::Spell(k)) => self.toggle_spell(*k),
                Some(Row::Item(k)) => self.change_cart(*k, true),
                _ => self.creator_forward(),
            }
            return true;
        }
        // Mouse.
        if input::mouse_pressed(MouseButton::Left) {
            let Some(c) = &self.creator else { return true };
            let choice_rows: Vec<Row> = rows.iter().copied().filter(|r| !matches!(r, Row::Start | Row::Back)).collect();
            let l = self.creator_layout(c, &rows);
            let m = input::mouse_pos();
            let tab_hit = if c.page == Page::Store { self.creator_store_tab_rects(c).into_iter().find(|(_, r)| r.contains(m)).map(|(t, _)| t) } else { None };
            // The background's increase beside an ability (also when the scores are the project's).
            let species = self.origin_species_column(c);
            let chip_hit = if c.page == Page::Background {
                Ability::ALL.into_iter().find(|a| self.creator_increase_pos(a.id()).is_some() && Self::origin_chip(Self::origin_scores(self.origin_scores_top(c))[*a as usize], species).contains(m))
            } else {
                None
            };
            if let Some(a) = chip_hit {
                if let Some(k) = rows.iter().position(|x| *x == Row::Ability(a as usize)) {
                    self.creator.as_mut().unwrap().row = k;
                }
                self.click_increase(a);
                return true;
            }
            for (k, r) in l.rows.iter().enumerate() {
                if r.w <= 0.0 || !r.contains(m) {
                    continue;
                }
                let row = choice_rows[k];
                self.creator.as_mut().unwrap().row = rows.iter().position(|x| *x == row).unwrap_or(0);
                match row {
                    Row::Name => {}
                    Row::Sex if !fixed => {
                        let female = m.x > r.x + r.w / 2.0;
                        let c = self.creator.as_mut().unwrap();
                        let sex = if female { Sex::Female } else { Sex::Male };
                        if c.sex != sex {
                            c.sex = sex;
                            c.colors.clear();
                            c.parts.clear();
                        }
                    }
                    Row::Reroll => self.change_row(Row::Reroll, 1),
                    // (Only the base score's "<" value ">" changes it.)
                    Row::Ability(i) => {
                        let base = Rect::new(r.x, r.y, 120.0, r.h);
                        if base.contains(m) {
                            self.change_row(Row::Ability(i), if arrows(base).0.contains(m) { -1 } else { 1 });
                        }
                    }
                    Row::Spell(k) => self.toggle_spell(k),
                    Row::Item(k) => {
                        let (minus, plus) = Self::cart_buttons(*r);
                        if plus.contains(m) {
                            self.change_cart(k, true);
                        } else if minus.contains(m) {
                            self.change_cart(k, false);
                        }
                    }
                    other => {
                        let (prev, _) = arrows(*r);
                        self.change_row(other, if prev.contains(m) { -1 } else { 1 });
                    }
                }
            }
            if let Some(t) = tab_hit {
                self.set_creator_store_tab(t);
                return true;
            }
            if l.start.contains(m) {
                self.creator_forward();
            } else if l.back.contains(m) {
                self.creator_backward();
            }
        }
        true
    }

    /// Creator state for automated play-throughs: `name|race|sex|look rows …|pN PAGE METHOD
    /// base … total … picks[…] bg:…(gold) feats[id(picks) …] langs[…] class:CLASS(skills)[level
    /// picks] spells[…] gold:LEFT/GOLD cart[item:n …]`.
    pub(super) fn creator_status(&self) -> Option<String> {
        let c = self.creator.as_ref()?;
        let a = self.chosen_appearance(c);
        let rows: Vec<String> = self.creator_rows(c).iter().map(|r| self.creator_label(c, *r)).filter(|l| !l.is_empty()).collect();
        let colors: Vec<String> = a.colors.iter().map(|(k, v)| format!("{k}:{:02x}{:02x}{:02x}", v[0], v[1], v[2])).collect();
        let parts: Vec<String> = a.parts.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        let look = format!("{} colors{{{}}} parts{{{}}} rows {}", a.model, colors.join(" "), parts.join(" "), rows.join("/"));
        let race = self.creator_race(c).map_or("-".to_string(), |r| r.id.clone());
        let hero = self.creator_hero(c);
        let picks: Vec<String> = self.creator_choices(c).iter().map(|(k, v)| format!("{k}={}", v.join("+"))).collect();
        let level: Vec<String> = self.creator_level_picks(c).iter().filter(|(k, _)| *k != "cantrips" && *k != "spells").map(|(k, v)| format!("{k}={}", v.join("+"))).collect();
        let class = self.creator_class(c).map_or("-".to_string(), |cl| format!("{}({})[{}]", cl.id, self.creator_class_skills(c).join("+"), level.join(";")));
        let (gold, spent) = self.creator_purse(c);
        let cart: Vec<String> = c.cart.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        let pages = self.creator_pages(c);
        let at = pages.iter().position(|p| *p == c.page).unwrap_or(0);
        let feats: Vec<String> = self.creator_feats(c).iter().map(|f| format!("{}({})", f.id, f.picks.join(","))).collect();
        let bg = self.creator_background(c).map_or("-".to_string(), |b| if c.bg_gold && b.gold > 0 { format!("{}(gold)", b.id) } else { b.id.clone() });
        let langs: Vec<String> = hero.languages.iter().cloned().collect();
        Some(format!(
            "{}|{}|{:?}|{}|p{}/{} {} {} base {} total {} picks[{}] bg:{} feats[{}] langs[{}] class:{} spells[{}] gold:{}/{} cart[{}] tab:{}/{} align:{} god:{}{}",
            c.name,
            race,
            c.sex,
            look,
            at + 1,
            pages.len(),
            c.page.id(),
            self.creator_method(c).map_or("-", |m| m.label()),
            c.base.text(),
            hero.abilities.text(),
            picks.join(";"),
            bg,
            feats.join(" "),
            langs.join(","),
            class,
            c.spells.join(","),
            gold.saturating_sub(spent),
            gold,
            cart.join(" "),
            c.store_tab.id(),
            self.creator_store(c).len(),
            match self.creator_alignment(c) {
                crate::alignment::Alignment::Unaligned => "-".to_string(),
                x => x.id().replace(' ', "-"),
            },
            self.creator_god(c).map_or("-", |g| g.id.as_str()),
            c.message.as_ref().map_or(String::new(), |(m, _)| format!(" msg:{m}"))
        ) + if c.for_member { " for:member" } else { "" })
    }
}
