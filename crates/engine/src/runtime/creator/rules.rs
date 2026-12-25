//! The rules of a new hero: ability scores and the background's increase, what is picked for each choice, skills, starting equipment and
//! gold, what a page still misses.

use super::*;

/// The abilities in a class's order (best first; the rest in the usual order).
pub(super) fn ability_order(cl: Option<&ClassDef>) -> Vec<Ability> {
    let mut order: Vec<Ability> = cl.map_or(Vec::new(), |c| c.ability_order.iter().filter_map(|a| Ability::parse(a)).collect());
    for a in Ability::ALL {
        if !order.contains(&a) {
            order.push(a);
        }
    }
    order
}

/// Six scores placed by a class's order: the highest on its first ability.
fn place(mut scores: Vec<i32>, cl: Option<&ClassDef>) -> Abilities {
    scores.sort_unstable_by(|a, b| b.cmp(a));
    let mut out = [8; 6];
    for (a, s) in ability_order(cl).iter().zip(scores) {
        out[Ability::ALL.iter().position(|x| x == a).unwrap_or(0)] = s;
    }
    Abilities(out)
}

impl Game {
    /// The project's ability methods.
    pub(super) fn creator_methods(&self) -> Vec<AbilityMethod> {
        self.project.config.creation.ability_methods.clone()
    }

    /// Base scores a method starts with for class `cl`: the standard array placed by the
    /// class's order (also point buy's start: the array costs the whole budget), or six 4d6
    /// rolls placed the same way.
    pub(super) fn method_start(m: AbilityMethod, cl: Option<&ClassDef>) -> Abilities {
        match m {
            AbilityMethod::Standard | AbilityMethod::PointBuy => place(Abilities::STANDARD.0.to_vec(), cl),
            AbilityMethod::Roll => place((0..6).map(|_| abilities::roll_score()).collect(), cl),
        }
    }

    pub(super) fn creator_method(&self, c: &Creator) -> Option<AbilityMethod> {
        let m = self.creator_methods();
        (!m.is_empty()).then(|| m[c.method % m.len()])
    }

    /// A choice's picked option indices, defaulting to the first ones (distinct).
    pub(super) fn picked(c: &Creator, ci: usize, choose: usize, n: usize) -> Vec<usize> {
        let mut v = c.picks.get(&ci).cloned().unwrap_or_default();
        v.truncate(choose);
        while v.len() < choose.min(n) {
            let next = (0..n).find(|k| !v.contains(k)).unwrap_or(0);
            v.push(next);
        }
        v
    }

    pub(super) fn bg_picked(c: &Creator, choose: usize, n: usize) -> Vec<usize> {
        let mut v = c.bg_langs.clone();
        v.truncate(choose);
        while v.len() < choose.min(n) {
            let next = (0..n).find(|k| !v.contains(k)).unwrap_or(0);
            v.push(next);
        }
        v
    }

    /// The choices as the hero gets them: racial choice id -> picked option ids, with the chosen
    /// languages under `races::CHOSEN_LANGUAGES` and the background's ability points under
    /// `backgrounds::ABILITY_POINTS`.
    pub(super) fn creator_choices(&self, c: &Creator) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        let race = self.creator_race(c);
        if let Some(r) = &race {
            for (ci, ch) in r.choices.iter().enumerate() {
                let opts = self.choice_options(c, ch);
                let picks = Self::picked(c, ci, ch.choose as usize, opts.len());
                let entry: &mut Vec<String> = out.entry(ch.id.clone()).or_default();
                entry.extend(picks.iter().filter_map(|k| opts.get(*k).cloned()));
            }
        }
        if let Some(b) = self.creator_background(c) {
            let inc = b.increases();
            if !inc.is_empty() {
                out.insert(crate::backgrounds::ABILITY_POINTS.to_string(), inc[c.bg_increase % inc.len()].iter().map(|a| a.id().to_string()).collect());
            }
        }
        let n = self.language_count(c);
        // (Chosen on the background page: a project with backgrounds.)
        if n > 0 && !self.project.db.backgrounds.is_empty() {
            let opts = self.bg_language_options(c, race.as_ref());
            let picks = Self::bg_picked(c, n, opts.len());
            out.insert(crate::races::CHOSEN_LANGUAGES.to_string(), picks.iter().filter_map(|k| opts.get(*k).cloned()).collect());
        }
        out
    }

    /// The hero the creator makes so far (for the totals and proficiencies it shows).
    pub(super) fn creator_hero(&self, c: &Creator) -> crate::races::Hero {
        let race = self.creator_race(c);
        let base = self.creator_method(c).map(|_| c.base);
        crate::races::build_hero(race.as_ref(), &self.project.config.rules, base, &self.creator_choices(c), self.creator_background(c), Some(&self.project.config.creation))
    }

    /// The scores before the background's increase: the base (the method's, else the project's
    /// *Rules*) with the race's bonuses and chosen +1s.
    pub(super) fn creator_before_increase(&self, c: &Creator) -> Abilities {
        let mut choices = self.creator_choices(c);
        choices.remove(crate::backgrounds::ABILITY_POINTS);
        let race = self.creator_race(c);
        let base = self.creator_method(c).map(|_| c.base);
        crate::races::build_hero(race.as_ref(), &self.project.config.rules, base, &choices, None, Some(&self.project.config.creation)).abilities
    }

    /// The ways the background's increase can be placed (none without a background).
    pub(super) fn creator_increases(&self, c: &Creator) -> Vec<Vec<Ability>> {
        self.creator_background(c).map(|b| b.increases()).unwrap_or_default()
    }

    /// The background's points as placed now (one ability a point).
    pub(super) fn creator_points(&self, c: &Creator) -> Vec<Ability> {
        let inc = self.creator_increases(c);
        inc.get(c.bg_increase % inc.len().max(1)).cloned().unwrap_or_default()
    }

    /// How much `points` raise each ability (in the order of `Ability::ALL`).
    pub(super) fn increase_of(points: &[Ability]) -> [i32; 6] {
        let mut out = [0; 6];
        for a in points {
            out[*a as usize] += 1;
        }
        out
    }

    /// The ability `points` would raise above 20 from the scores `before` (None: they fit).
    pub(super) fn passes_20(before: &Abilities, points: &[Ability]) -> Option<Ability> {
        let n = Self::increase_of(points);
        Ability::ALL.into_iter().find(|a| n[*a as usize] > 0 && before.score(*a) + n[*a as usize] > 20)
    }

    fn say_above_20(&mut self, a: Ability) {
        self.creator_say(crate::lang::tr_ui("{} can't go above 20.").replacen("{}", &a.shown(), 1));
    }

    /// Keeps the background's increase within 20: the first way that fits when the one placed
    /// doesn't (the scores, the race's choices or the background changed).
    pub(super) fn fit_increase(&mut self) {
        let Some(c) = &self.creator else { return };
        let inc = self.creator_increases(c);
        if inc.is_empty() {
            return;
        }
        let before = self.creator_before_increase(c);
        if Self::passes_20(&before, &inc[c.bg_increase % inc.len()]).is_none() {
            return;
        }
        if let Some(k) = inc.iter().position(|p| Self::passes_20(&before, p).is_none()) {
            self.creator.as_mut().unwrap().bg_increase = k;
        }
    }

    /// Steps the background's increase to the next way of placing it that keeps every score
    /// within 20 (one that wouldn't is passed over, and the line under the page says why).
    pub(super) fn step_increase(&mut self, step: i32) {
        let Some(c) = &self.creator else { return };
        let inc = self.creator_increases(c);
        let n = inc.len() as i32;
        if n == 0 {
            return;
        }
        let before = self.creator_before_increase(c);
        let mut k = (c.bg_increase as i32).rem_euclid(n);
        let mut refused = None;
        for _ in 0..n {
            k = (k + step).rem_euclid(n);
            match Self::passes_20(&before, &inc[k as usize]) {
                None => {
                    self.creator.as_mut().unwrap().bg_increase = k as usize;
                    break;
                }
                Some(a) => {
                    refused.get_or_insert(a);
                }
            }
        }
        if let Some(a) = refused {
            self.say_above_20(a);
        }
    }

    /// A click on ability `a`'s increase (one of the background's three): its +1 becomes the +2
    /// (the +2 the +1), a +2 becomes +1 to each, from +1 to each it takes the +2 and the next of
    /// the three the +1, and an ability without one takes the +1 (the +2 stays). Refused when a
    /// score would pass 20.
    pub(super) fn click_increase(&mut self, a: Ability) {
        let Some(c) = &self.creator else { return };
        let Some(b) = self.creator_background(c) else { return };
        let three: Vec<Ability> = b.ability_scores.iter().copied().take(3).collect();
        let inc = self.creator_increases(c);
        let Some(at) = three.iter().position(|x| *x == a).filter(|_| !inc.is_empty()) else { return };
        let now = Self::increase_of(&self.creator_points(c));
        let two = three.iter().copied().find(|x| now[*x as usize] == 2);
        let one = three.iter().copied().find(|x| now[*x as usize] == 1 && *x != a);
        let mut want = [0; 6];
        match (now[a as usize], two) {
            // +2 -> +1 each (with two abilities: the other one takes the +2).
            (2, _) if three.len() == 3 => three.iter().for_each(|x| want[*x as usize] = 1),
            (2, _) => {
                want[a as usize] = 1;
                if let Some(o) = three.iter().copied().find(|x| *x != a) {
                    want[o as usize] = 2;
                }
            }
            // The +1 of +2 / +1: the two swap.
            (1, Some(t)) => {
                want[a as usize] = 2;
                want[t as usize] = 1;
            }
            // +1 each: this one +2, the next of the three +1.
            (1, None) => {
                want[a as usize] = 2;
                want[three[(at + 1) % three.len()] as usize] = 1;
            }
            // Nothing yet: the +1 moves here.
            (_, Some(t)) => {
                want[t as usize] = 2;
                want[a as usize] = 1;
            }
            (_, None) => {
                want[a as usize] = 2;
                if let Some(o) = one.or_else(|| three.iter().copied().find(|x| *x != a)) {
                    want[o as usize] = 1;
                }
            }
        }
        let Some(k) = inc.iter().position(|p| Self::increase_of(p) == want) else { return };
        if let Some(over) = Self::passes_20(&self.creator_before_increase(c), &inc[k]) {
            self.say_above_20(over);
            return;
        }
        self.creator.as_mut().unwrap().bg_increase = k;
    }

    /// Steps ability `i`'s base score: point buy up or down (within its budget), else a swap with
    /// another ability. Refused when the score would pass 20 with the background's increase.
    pub(super) fn change_score(&mut self, i: usize, step: i32) {
        let Some(c) = &self.creator else { return };
        let mut t = c.clone();
        match self.creator_method(c) {
            Some(AbilityMethod::PointBuy) => {
                t.base.0[i] = (t.base.0[i] + step).clamp(8, 15);
                if !abilities::point_buy_spent(&t.base).is_some_and(|s| s <= abilities::POINT_BUY_BUDGET) {
                    return;
                }
            }
            Some(_) => abilities::swap_assigned(&mut t.base, i, step),
            None => return,
        }
        if let Some(a) = Self::passes_20(&self.creator_before_increase(&t), &self.creator_points(&t)) {
            self.say_above_20(a);
            return;
        }
        self.creator.as_mut().unwrap().base = t.base;
    }

    /// The chosen class (None = the project has none).
    pub(super) fn creator_class(&self, c: &Creator) -> Option<&ClassDef> {
        self.project.db.classes.get(c.class)
    }

    /// The class's skills the creator picked (distinct, as many as the class lets choose).
    pub(super) fn class_skills_picked(c: &Creator, choose: usize, n: usize) -> Vec<usize> {
        let mut picks = c.class_skills.clone();
        picks.truncate(choose.min(n));
        let mut next = 0;
        while picks.len() < choose.min(n) {
            while picks.contains(&next) {
                next += 1;
            }
            picks.push(next);
        }
        picks
    }

    /// The class skills picked (ids).
    pub(super) fn creator_class_skills(&self, c: &Creator) -> Vec<String> {
        self.creator_class(c).map(|cl| Self::class_skills_picked(c, cl.skill_choices as usize, cl.skill_options.len()).iter().filter_map(|k| cl.skill_options.get(*k).cloned()).collect()).unwrap_or_default()
    }

    /// Every proficiency the hero has so far: race, background and rules (the hero), the class's
    /// and the class skills picked.
    pub(super) fn creator_profs(&self, c: &Creator) -> Vec<String> {
        let mut v: Vec<String> = self.creator_hero(c).proficiencies.into_iter().collect();
        if let Some(cl) = self.creator_class(c) {
            v.extend(cl.proficiencies.iter().cloned());
            v.extend(cl.saves.iter().map(|s| format!("save:{s}")));
        }
        v.extend(self.creator_class_skills(c));
        v.sort();
        v.dedup();
        v
    }

    /// Whether level row `r` belongs on the background page (it needs every skill: expertise).
    pub(super) fn on_background_page(r: &ChoiceRow) -> bool {
        r.label == "Expertise"
    }

    /// The picked option of level row `k` (distinct from the rows of the same feature before it
    /// by default).
    pub(super) fn level_pick(c: &Creator, rows: &[ChoiceRow], k: usize) -> usize {
        let n = rows[k].options.len().max(1);
        match c.level.get(k).copied().flatten() {
            Some(p) => p % n,
            None => super::levelup::default_pick(rows, k),
        }
    }

    /// The class's starting equipment the store sells (item id, how many) and its price (cp).
    pub(super) fn creator_kit(&self, c: &Creator) -> (BTreeMap<String, u32>, u32) {
        let prices: BTreeMap<String, u32> = self.creator_store_all(c).into_iter().collect();
        let mut kit = BTreeMap::new();
        let mut value = 0;
        for st in self.creator_class(c).map_or(&[][..], |cl| &cl.equipment[..]) {
            if let Some(price) = prices.get(&st.item) {
                *kit.entry(st.item.clone()).or_insert(0) += st.count.max(1);
                value += price * st.count.max(1);
            }
        }
        (kit, value)
    }

    /// The budget (cp: the starting gold or the class's equipment's price, whichever is more)
    /// and what the cart costs.
    pub(super) fn creator_purse(&self, c: &Creator) -> (u32, u32) {
        let gold = self.creator_class(c).map_or(0, |cl| cl.starting_gold_cp()).max(self.creator_kit(c).1);
        let prices: BTreeMap<String, u32> = self.creator_store_all(c).into_iter().collect();
        let spent = c.cart.iter().map(|(id, n)| prices.get(id).copied().unwrap_or(0) * n).sum();
        (gold, spent)
    }

    /// Why the page can't be left forward yet (the spells not all picked, no god for a class
    /// that must have one).
    pub(super) fn creator_page_missing(&self, c: &Creator) -> Option<String> {
        // A member needs a name of its own: scripts and the party's windows know it by it.
        if c.for_member && c.page == Page::Who {
            let name = c.name.trim();
            if name.is_empty() {
                return Some(crate::lang::tr_ui("Give the new member a name.").into_owned());
            }
            if self.party_name_taken(name) {
                return Some(crate::lang::tr_ui("{} is taken: choose another name.").replacen("{}", name, 1));
            }
        }
        if c.page == Page::Beliefs {
            let must = self.creator_class(c).is_some_and(|cl| self.must_have_god(&cl.id));
            return (must && self.creator_god(c).is_none()).then(|| crate::lang::tr_ui("Your class needs a god: choose one.").into_owned());
        }
        if c.page != Page::Spells {
            return None;
        }
        let (nc, ns, _, _) = self.creator_spell_choices(c);
        let (pc, ps) = self.creator_spell_counts(c);
        if pc < nc {
            return Some(crate::lang::tr_ui("Choose {} more cantrips.").replacen("{}", &(nc - pc).to_string(), 1));
        }
        if ps < ns {
            return Some(crate::lang::tr_ui("Choose {} more spells.").replacen("{}", &(ns - ps).to_string(), 1));
        }
        None
    }
}
