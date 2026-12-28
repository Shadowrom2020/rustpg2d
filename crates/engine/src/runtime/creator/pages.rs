//! What the creator's pages offer: the races, figures and pieces, languages, feats, spells and the store's goods, and each page's rows.

use super::*;

impl Game {
    /// Races the player may choose (playable ones and subraces; none = the project has no race
    /// choice).
    pub(super) fn creator_races(&self) -> Vec<&RaceDef> {
        let races = &self.project.db.races;
        let pos = |id: &str| races.iter().position(|r| r.id == id).unwrap_or(usize::MAX);
        let mut v: Vec<(usize, usize, &RaceDef)> = races.iter().enumerate().filter(|(_, r)| r.playable).map(|(k, r)| (if r.parent.is_empty() { k } else { pos(&r.parent).min(k) }, k, r)).collect();
        // A subrace stands where its race stands (the SRD's order: hill dwarf where the dwarf is).
        v.sort_by_key(|(at, k, _)| (*at, *k));
        v.into_iter().map(|(_, _, r)| r).collect()
    }

    /// The chosen race with its parent race folded in (None without playable races).
    pub(super) fn creator_race(&self, c: &Creator) -> Option<RaceDef> {
        let races = self.creator_races();
        (!races.is_empty()).then(|| races[c.race % races.len()]).and_then(|r| self.project.db.race_full(&r.id))
    }

    /// Whether `id` is a look the creator can show: a loaded 3D model.
    fn is_look(&self, id: &str) -> bool {
        self.assets.models.has(id)
    }

    /// Models a player of `sex` may choose: the race's (that exist), else the project's default
    /// for that sex first, then the playable models of that sex.
    pub(super) fn creator_bodies(&self, race: Option<&RaceDef>, sex: Sex) -> Vec<String> {
        if let Some(r) = race {
            let v: Vec<String> = r.bodies(sex).iter().filter(|b| self.is_look(b)).cloned().collect();
            if !v.is_empty() {
                return v;
            }
        }
        let cc = &self.project.config.creation;
        let mut v: Vec<String> = Vec::new();
        let default = cc.body(sex);
        if !default.is_empty() {
            v.push(default.to_string());
        }
        let female = sex == Sex::Female;
        let models = self.project.db.models.iter().filter(|m| m.playable && m.female == female).map(|m| &m.id);
        for id in models {
            if !v.contains(id) {
                v.push(id.clone());
            }
        }
        v.retain(|b| self.is_look(b));
        v
    }

    /// The chosen figure (`""` when none can be chosen: the player character's own).
    pub(super) fn creator_body(&self, c: &Creator) -> String {
        let bodies = self.creator_bodies(self.creator_race(c).as_ref(), c.sex);
        if bodies.is_empty() {
            self.project.db.character(&self.project.config.player).map(|d| self.look(&d.appearance).model).unwrap_or_default()
        } else {
            bodies[c.body[c.sex as usize] % bodies.len()].clone()
        }
    }

    /// The chosen figure's colour features that offer colours: (feature index, name, colours,
    /// label).
    pub(super) fn creator_features(&self, c: &Creator) -> Vec<(usize, String, Vec<[u8; 3]>, String)> {
        let features = self.creator_all_features(c);
        // (Features the pick of a race's choice colours, a dragonborn's ancestry or a drow's lineage, get no row of their own; with
        // another pick, a high elf's, the row is there.)
        let chosen: Vec<String> = self.creator_race(c).map_or(Vec::new(), |r| r.choices.iter().enumerate().flat_map(|(ci, ch)| Self::choice_colors(c, ci, ch).into_keys()).collect());
        features.iter().enumerate().filter(|(_, f)| !f.colors.is_empty() && !chosen.contains(&f.name)).map(|(k, f)| (k, f.name.clone(), f.colors.clone(), f.label())).collect()
    }

    /// The colour features of the chosen figure and of the pieces it wears: a feature counts once
    /// (the body's, else the first piece's that has it), with the first colours offered for it.
    pub(super) fn creator_all_features(&self, c: &Creator) -> Vec<crate::defs::ColorFeature> {
        let db = &self.project.db;
        let body = self.creator_body(c);
        let mut out: Vec<crate::defs::ColorFeature> = db.model(&body).map_or(Vec::new(), |m| m.features.clone());
        let look = Appearance { model: body.clone(), parts: self.creator_parts(c), ..Default::default() };
        for id in crate::render::model::parts_of(db, &body, &look, &Default::default()) {
            for f in db.model(&id).map_or(&[][..], |m| &m.features[..]) {
                match out.iter_mut().find(|o| o.name == f.name) {
                    Some(o) if o.colors.is_empty() => o.colors = f.colors.clone(),
                    Some(_) => {}
                    None => out.push(f.clone()),
                }
            }
        }
        out
    }

    /// What the player may wear in `slot` on figure `body`: no piece, then the offered pieces
    /// that fit it (model ids); and which of them the figure has of its own.
    pub(super) fn creator_part_options(&self, body: &str, slot: &str) -> (Vec<String>, usize) {
        let db = &self.project.db;
        let mut ids = vec![crate::defs::NO_PART.to_string()];
        ids.extend(db.models.iter().filter(|m| m.part.as_ref().is_some_and(|p| p.slot == slot && p.offer && (p.fits.is_empty() || p.fits.iter().any(|f| f == body)))).map(|m| m.id.clone()));
        let own = db.model(body).and_then(|b| b.parts.iter().find(|id| db.model(id).and_then(|m| m.part.as_ref()).is_some_and(|p| p.slot == slot)).cloned());
        let own = match own {
            Some(o) => ids.iter().position(|i| *i == o).unwrap_or_else(|| {
                ids.push(o);
                ids.len() - 1
            }),
            None => 0,
        };
        (ids, own)
    }

    /// The slots the creator has a row for: those with a piece to choose for the chosen figure.
    fn creator_part_rows(&self, c: &Creator) -> Vec<usize> {
        let body = self.creator_body(c);
        (0..crate::defs::CHOSEN_SLOTS.len()).filter(|k| self.creator_part_options(&body, crate::defs::CHOSEN_SLOTS[*k]).0.len() > 1).collect()
    }

    /// The pieces the player chose that differ from the figure's own (a look's `parts`).
    pub(super) fn creator_parts(&self, c: &Creator) -> BTreeMap<String, String> {
        let body = self.creator_body(c);
        let mut out = BTreeMap::new();
        for (slot, k) in &c.parts {
            let (ids, own) = self.creator_part_options(&body, slot);
            if k % ids.len() != own {
                out.insert(slot.clone(), ids[k % ids.len()].clone());
            }
        }
        out
    }

    /// The name of a piece in the creator's row ("Ponytail"; "None" for no piece).
    pub(super) fn creator_part_label(&self, id: &str) -> String {
        match self.project.db.model(id).and_then(|m| m.part.as_ref()) {
            Some(p) => crate::lang::tr(&p.label()),
            None => crate::lang::tr_ui_in("None (piece)", "None"),
        }
    }

    /// The race's choices that colour the model (picked on page 1): their indices.
    pub(super) fn color_choices(&self, c: &Creator) -> Vec<usize> {
        self.creator_race(c).map_or(Vec::new(), |r| r.choices.iter().enumerate().filter(|(_, ch)| !ch.colors.is_empty() && !ch.options.is_empty()).map(|(ci, _)| ci).collect())
    }

    /// The colours a colour choice's current pick gives: feature -> colour.
    pub(super) fn choice_colors(c: &Creator, ci: usize, ch: &crate::races::RaceChoice) -> std::collections::BTreeMap<String, [u8; 3]> {
        let pick = Self::picked(c, ci, 1, ch.options.len()).first().copied().unwrap_or(0);
        ch.options.get(pick).and_then(|o| ch.colors.get(o)).cloned().unwrap_or_default()
    }

    /// The languages the hero may choose: the standard languages (every language when the
    /// background gives some of its own) the hero doesn't know already (every hero's, the race's,
    /// the race's language choices' picks).
    pub(super) fn bg_language_options(&self, c: &Creator, race: Option<&RaceDef>) -> Vec<String> {
        let mut known: Vec<String> = self.project.config.creation.languages.clone();
        known.extend(race.map_or(Vec::new(), |r| r.languages.clone()));
        if let Some(r) = race {
            for (ci, ch) in r.choices.iter().enumerate().filter(|(_, ch)| ch.kind == ChoiceKind::Language) {
                known.extend(Self::picked(c, ci, ch.choose as usize, ch.options.len()).iter().filter_map(|k| ch.options.get(*k).cloned()));
            }
        }
        let rare = self.creator_background(c).is_some_and(|b| b.language_choices > 0);
        let pool = if rare { &crate::backgrounds::LANGUAGES[..] } else { &crate::backgrounds::LANGUAGES[..crate::backgrounds::STANDARD_LANGUAGES] };
        pool.iter().map(|(id, _)| id.to_string()).filter(|id| !known.contains(id)).collect()
    }

    /// How many languages the hero chooses: every hero's number and the background's.
    pub(super) fn language_count(&self, c: &Creator) -> usize {
        self.project.config.creation.language_choices as usize + self.creator_background(c).map_or(0, |b| b.language_choices as usize)
    }

    /// The options of a race's choice: its own; for a feat choice the Origin feats the hero may
    /// take (all of them when it names none), never the background's again unless repeatable.
    pub(super) fn choice_options(&self, c: &Creator, ch: &crate::races::RaceChoice) -> Vec<String> {
        if ch.kind != ChoiceKind::Feat {
            return ch.options.clone();
        }
        let bg = self.creator_background(c).map(|b| b.feat.as_str()).unwrap_or("");
        crate::feats::origin_options(&self.project.db, &ch.options, bg)
    }

    /// The feat of `from` and what is chosen with it already (a background's spell list).
    pub(super) fn creator_feat(&self, c: &Creator, from: FeatFrom) -> Option<(crate::feats::FeatDef, Vec<String>)> {
        match from {
            FeatFrom::Background => {
                let b = self.creator_background(c)?;
                Some((self.project.db.feat(&b.feat)?.clone(), b.feat_picks.clone()))
            }
            FeatFrom::Race => {
                let r = self.creator_race(c)?;
                let (ci, ch) = r.choices.iter().enumerate().find(|(_, ch)| ch.kind == ChoiceKind::Feat)?;
                let opts = self.choice_options(c, ch);
                let k = *Self::picked(c, ci, 1, opts.len()).first()?;
                Some((self.project.db.feat(opts.get(k)?)?.clone(), Vec::new()))
            }
        }
    }

    /// The picked option of row `k` of a feat's rows (`picks`; rows of the same kind start on
    /// different options).
    pub(super) fn feat_pick(picks: &[Option<usize>], rows: &[ChoiceRow], k: usize) -> usize {
        let n = rows[k].options.len().max(1);
        match picks.get(k).copied().flatten() {
            Some(p) => p % n,
            None => super::levelup::default_pick(rows, k),
        }
    }

    /// The rows the feat of `from` asks for (Skilled's skills, Magic Initiate's spells).
    pub(super) fn creator_feat_rows(&self, c: &Creator, from: FeatFrom) -> Vec<ChoiceRow> {
        let Some((f, preset)) = self.creator_feat(c, from) else { return Vec::new() };
        let abilities = self.creator_hero(c).abilities;
        // (The race's feat comes after the background's: what that one gave isn't offered again.)
        let mut profs = self.creator_profs(c);
        let mut known = self.class_cantrips(c);
        if from == FeatFrom::Race {
            profs.extend(self.feat_profs(c));
            known.extend(self.feat_cantrips(c, FeatFrom::Background));
        }
        let picks = if from == FeatFrom::Background { &c.bg_feat } else { &c.race_feat };
        let pick = |rows: &[ChoiceRow], k: usize| Self::feat_pick(picks, rows, k);
        let mut rows = Vec::new();
        self.feat_rows(&f.id, &f, &abilities, &profs, &preset, &mut rows, &pick);
        for r in rows.iter_mut().filter(|r| r.label == "Cantrip") {
            r.options.retain(|(id, _)| !known.iter().any(|(k, _)| id.strip_prefix(crate::feats::SPELL_PICK) == Some(k)));
        }
        rows
    }

    /// The skills and tools picked with the background's feat (Skilled).
    fn feat_profs(&self, c: &Creator) -> Vec<String> {
        let rows = self.creator_feat_rows(c, FeatFrom::Background);
        rows.iter().enumerate().filter(|(_, r)| r.label == "Skill or tool").filter_map(|(k, r)| r.options.get(Self::feat_pick(&c.bg_feat, &rows, k)).map(|o| o.0.clone())).collect()
    }

    /// What the feat row `r` of `from` doesn't offer because the hero has it already: its name and where it is from.
    pub(super) fn feat_row_held(&self, c: &Creator, from: FeatFrom, r: &ChoiceRow) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = Vec::new();
        match r.label.as_str() {
            "Skill or tool" => {
                let mut held = self.held_for_class(c);
                let class = self.creator_class(c).map(|cl| crate::lang::tr(&cl.name)).unwrap_or_default();
                held.extend(self.creator_class_skills(c).iter().map(|s| (abilities::proficiency_id(s), class.clone())));
                if from == FeatFrom::Race {
                    let feat = self.creator_feat(c, FeatFrom::Background).map(|(f, _)| crate::lang::tr(&f.name)).unwrap_or_default();
                    held.extend(self.feat_profs(c).into_iter().map(|s| (s, feat.clone())));
                }
                // (The race's own picks that nobody changed yet.)
                let race = self.creator_race(c).map(|r| crate::lang::tr(&r.name)).unwrap_or_default();
                held.extend(self.creator_hero(c).proficiencies.into_iter().map(|p| (p, race.clone())));
                let offered = abilities::SKILLS.iter().map(|s| s.0).chain(abilities::TOOLS.iter().map(|t| t.0));
                for id in offered {
                    if let Some((_, whence)) = held.iter().find(|(h, _)| h == id) {
                        v.push((crate::lang::tr_ui(&abilities::proficiency_name(id)).into_owned(), whence.clone()));
                    }
                }
            }
            "Cantrip" => {
                let mut held = self.class_cantrips(c);
                if from == FeatFrom::Race {
                    held.extend(self.feat_cantrips(c, FeatFrom::Background));
                }
                v.extend(held.into_iter().map(|(id, whence)| (self.project.db.spell(&id).map_or(id.clone(), |s| crate::lang::tr(&s.name)), whence)));
            }
            _ => {}
        }
        v
    }

    /// The feats the hero starts with (the background's, the race's) with what was chosen.
    pub(super) fn creator_feats(&self, c: &Creator) -> Vec<crate::feats::TakenFeat> {
        [FeatFrom::Background, FeatFrom::Race]
            .into_iter()
            .filter_map(|from| {
                let (f, mut picks) = self.creator_feat(c, from)?;
                let rows = self.creator_feat_rows(c, from);
                let chosen = if from == FeatFrom::Background { &c.bg_feat } else { &c.race_feat };
                picks.extend(rows.iter().enumerate().filter_map(|(k, r)| r.options.get(Self::feat_pick(chosen, &rows, k)).map(|o| o.0.clone())));
                Some(crate::feats::TakenFeat { id: f.id, picks })
            })
            .collect()
    }

    /// The chosen background (None = none or the project has none).
    pub(super) fn creator_background(&self, c: &Creator) -> Option<&crate::backgrounds::BackgroundDef> {
        self.project.db.backgrounds.get(c.background)
    }

    /// The alignment chosen (unaligned when the project has no alignment step).
    pub(super) fn creator_alignment(&self, c: &Creator) -> crate::alignment::Alignment {
        if !self.project.config.creation.alignment {
            return crate::alignment::Alignment::Unaligned;
        }
        crate::alignment::Alignment::NINE[c.alignment % 9]
    }

    /// The god chosen (None: none).
    pub(super) fn creator_god(&self, c: &Creator) -> Option<&crate::gods::GodDef> {
        c.god.checked_sub(1).and_then(|k| crate::gods::in_order(&self.project.db.gods).get(k).copied())
    }

    /// Level 1's choice rows of the class except its spells (a fighting style, a domain,
    /// expertise), as the level-up window shows them.
    pub(super) fn creator_level_rows(&self, c: &Creator) -> Vec<ChoiceRow> {
        let Some(cl) = self.creator_class(c) else { return Vec::new() };
        let hc = HeroClass { class: cl.id.clone(), ..Default::default() };
        let abilities = self.creator_hero(c).abilities;
        let profs = self.creator_profs(c);
        let pick = |rows: &[ChoiceRow], k: usize| Self::level_pick(c, rows, k);
        let known: Vec<String> = self.own_cantrips(c).into_iter().map(|(id, _)| id).collect();
        let r = super::levelup::Reaching { c: cl, hc: &hc, level: 1, abilities: &abilities, profs: &profs, known: &known, held: &[], given: &[] };
        self.level_rows(&r, &pick).into_iter().filter(|r| r.feature != "cantrips" && r.feature != "spells").collect()
    }

    /// Level 1's spell picks: how many cantrips and spells, and the options (id, name) of each.
    pub(super) fn creator_spell_choices(&self, c: &Creator) -> (usize, usize, Options, Options) {
        let Some(cl) = self.creator_class(c) else { return (0, 0, Vec::new(), Vec::new()) };
        let (cantrips, spells) = Self::spell_gains(cl, 1);
        let (co, so) = (self.spell_options(cl, 1, true, &[]), self.spell_options(cl, 1, false, &[]));
        let held = self.held_cantrips(c);
        let free = co.iter().filter(|(id, _)| !held.iter().any(|(h, _)| h == id)).count();
        ((cantrips as usize).min(free), (spells as usize).min(so.len()), co, so)
    }

    /// The checklist: the cantrip options, then the spell options (id, is a cantrip).
    pub(super) fn creator_spell_list(&self, c: &Creator) -> Vec<(String, bool)> {
        let (nc, ns, co, so) = self.creator_spell_choices(c);
        let mut v: Vec<(String, bool)> = Vec::new();
        if nc > 0 {
            v.extend(co.into_iter().map(|(id, _)| (id, true)));
        }
        if ns > 0 {
            v.extend(so.into_iter().map(|(id, _)| (id, false)));
        }
        v
    }

    /// The cantrips and spells picked (id, is a cantrip), without a cantrip the hero has from elsewhere by now.
    pub(super) fn creator_spells_picked(&self, c: &Creator) -> Vec<(String, bool)> {
        let held = self.held_cantrips(c);
        self.creator_spell_list(c).into_iter().filter(|(id, cantrip)| c.spells.contains(id) && !(*cantrip && held.iter().any(|(h, _)| h == id))).collect()
    }

    /// How many cantrips and spells are picked.
    pub(super) fn creator_spell_counts(&self, c: &Creator) -> (usize, usize) {
        let picked = self.creator_spells_picked(c);
        let n = picked.iter().filter(|(_, cantrip)| *cantrip).count();
        (n, picked.len() - n)
    }

    /// The starter store's stock: item id and price in copper pieces (the shop's price, else
    /// the item's cost); empty when the project has no store or the class no starting gold.
    /// The starter store's stock under the chosen filter tab.
    pub(super) fn creator_store(&self, c: &Creator) -> Vec<(String, u32)> {
        let ammo = crate::item_category::ammo_of(&self.project.db);
        let mut v = self.creator_store_all(c);
        v.retain(|(id, _)| c.store_tab.keeps(crate::item_category::category_of(&self.project.db, id, &ammo)));
        v
    }

    /// The filter tabs the starter store offers.
    pub(super) fn creator_store_tabs(&self, c: &Creator) -> Vec<StoreTab> {
        let ammo = crate::item_category::ammo_of(&self.project.db);
        let cats: Vec<_> = self.creator_store_all(c).iter().map(|(id, _)| crate::item_category::category_of(&self.project.db, id, &ammo)).collect();
        StoreTab::offered(&cats)
    }

    /// The starter store's filter tabs on screen.
    pub(super) fn creator_store_tab_rects(&self, c: &Creator) -> Vec<(StoreTab, Rect)> {
        let p = Self::creator_panel();
        super::shop_ui::tab_rects(&self.creator_store_tabs(c), Rect::new(p.x + 30.0, p.y + 110.0, 470.0, 26.0))
    }

    /// Shows the store's items under tab `t` (from the top of the list).
    pub(super) fn set_creator_store_tab(&mut self, t: StoreTab) {
        if let Some(c) = &mut self.creator {
            if c.store_tab != t {
                c.store_tab = t;
                c.scroll = 0;
                c.row = 0;
            }
        }
    }

    /// Screen position of the starter store's filter tab `id` (for automated play-throughs).
    pub fn creator_tab_pos(&self, id: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let c = self.creator.as_ref().filter(|c| c.page == Page::Store)?;
        self.creator_store_tab_rects(c).into_iter().find(|(t, _)| t.id() == id).map(|(_, r)| r.center())
    }

    /// The starter store's whole stock.
    pub(super) fn creator_store_all(&self, c: &Creator) -> Vec<(String, u32)> {
        if self.creator_class(c).is_none_or(|cl| cl.starting_gold_cp() == 0) {
            return Vec::new();
        }
        let Some(shop) = self.project.db.character(&self.project.config.creation.store).and_then(|d| d.shop.as_ref()) else { return Vec::new() };
        shop.items.iter().filter_map(|e| self.project.db.item(&e.item).map(|d| (e.item.clone(), if e.price > 0 { e.price } else { d.cost_cp }))).collect()
    }

    /// The pages the project has: who always; the class with classes; the background and the
    /// scores with backgrounds, ability methods, racial choices (a lineage) or expertise at level 1;
    /// the feats when the race has a feat to choose or the background's feat asks something;
    /// spells when the class picks some at level 1; the store with one and starting gold.
    pub(super) fn creator_pages(&self, c: &Creator) -> Vec<Page> {
        let mut v = vec![Page::Who];
        if !self.project.db.classes.is_empty() {
            v.push(Page::Class);
        }
        if !self.creator_methods().is_empty()
            || !self.project.db.backgrounds.is_empty()
            || self.creator_race(c).is_some_and(|r| r.choices.iter().any(|ch| ch.colors.is_empty() && ch.kind != ChoiceKind::Feat))
            || self.creator_level_rows(c).iter().any(Self::on_background_page)
        {
            v.push(Page::Background);
        }
        if self.creator_race(c).is_some_and(|r| r.choices.iter().any(|ch| ch.kind == ChoiceKind::Feat)) || !self.creator_feat_rows(c, FeatFrom::Background).is_empty() {
            v.push(Page::Feats);
        }
        if !self.creator_spell_list(c).is_empty() {
            v.push(Page::Spells);
        }
        if self.project.config.creation.alignment || !self.project.db.gods.is_empty() {
            v.push(Page::Beliefs);
        }
        if !self.creator_store_all(c).is_empty() {
            v.push(Page::Store);
        }
        v
    }

    /// The label of a row in the player's language (feature rows: the feature's name).
    pub(super) fn creator_label(&self, c: &Creator, row: Row) -> String {
        let ui = |s: &str| crate::lang::tr_ui(s).into_owned();
        match row {
            Row::Name => ui("Name"),
            Row::Race => ui("Race"),
            Row::Sex => ui("Sex"),
            Row::Body => ui("Body"),
            Row::Feature(k) => self.creator_features(c).into_iter().find(|f| f.0 == k).map_or(String::new(), |f| crate::lang::tr(&f.3)),
            Row::Part(k) => ui(if crate::defs::CHOSEN_SLOTS[k] == "hair" { "Hair style" } else { "Beard" }),
            Row::Method => ui("Scores"),
            Row::Ability(i) => Ability::ALL[i].shown(),
            // (Page 1: a choice that colours the model, "Ancestry".)
            Row::Choice(ci, _) if c.page == Page::Who => self.creator_race(c).and_then(|r| r.choices.get(ci).map(|ch| ui(ch.kind.label()))).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The rows of the current page (Race and Body only with a choice; a row per colour feature
    /// that offers colours; what the project, the race and the class offer).
    pub(super) fn creator_rows(&self, c: &Creator) -> Vec<Row> {
        let mut rows = Vec::new();
        let level = self.creator_level_rows(c);
        match c.page {
            Page::Who => {
                rows.push(Row::Name);
                if self.creator_races().len() > 1 {
                    rows.push(Row::Race);
                }
                rows.push(Row::Sex);
                if self.creator_bodies(self.creator_race(c).as_ref(), c.sex).len() > 1 {
                    rows.push(Row::Body);
                }
                rows.extend(self.color_choices(c).into_iter().map(|ci| Row::Choice(ci, 0)));
                rows.extend(self.creator_part_rows(c).into_iter().map(Row::Part));
                rows.extend(self.creator_features(c).into_iter().map(|f| Row::Feature(f.0)));
            }
            Page::Class => {
                if let Some(cl) = self.creator_class(c) {
                    rows.push(Row::Class);
                    rows.extend((0..(cl.skill_choices as usize).min(cl.skill_options.len())).map(Row::ClassSkill));
                    rows.extend(level.iter().enumerate().filter(|(_, r)| !Self::on_background_page(r) && !r.options.is_empty()).map(|(k, _)| Row::Level(k)));
                }
            }
            Page::Background => {
                // The left column, top to bottom: the background, the scores, its increase.
                rows.extend(self.origin_left(c).into_iter().map(|(r, _)| r));
                // The right one: what else the background and the race ask.
                let bg = self.creator_background(c);
                if bg.is_some_and(|b| b.gold > 0) {
                    rows.push(Row::BgGold);
                }
                if !self.project.db.backgrounds.is_empty() {
                    let n = self.language_count(c).min(self.bg_language_options(c, self.creator_race(c).as_ref()).len());
                    rows.extend((0..n).map(Row::BgLanguage));
                }
                if let Some(r) = self.creator_race(c) {
                    for (ci, ch) in r.choices.iter().enumerate().filter(|(_, ch)| ch.colors.is_empty() && ch.kind != ChoiceKind::Feat) {
                        rows.extend((0..(ch.choose as usize).min(ch.options.len())).map(|slot| Row::Choice(ci, slot)));
                    }
                }
                rows.extend(level.iter().enumerate().filter(|(_, r)| Self::on_background_page(r) && !r.options.is_empty()).map(|(k, _)| Row::Level(k)));
            }
            Page::Feats => {
                rows.extend(self.creator_feat_rows(c, FeatFrom::Background).iter().enumerate().filter(|(_, r)| !r.options.is_empty()).map(|(k, _)| Row::BgFeat(k)));
                if let Some(r) = self.creator_race(c) {
                    rows.extend(r.choices.iter().enumerate().filter(|(_, ch)| ch.kind == ChoiceKind::Feat).map(|(ci, _)| Row::Choice(ci, 0)));
                }
                rows.extend(self.creator_feat_rows(c, FeatFrom::Race).iter().enumerate().filter(|(_, r)| !r.options.is_empty()).map(|(k, _)| Row::RaceFeat(k)));
            }
            Page::Spells => rows.extend((0..self.creator_spell_list(c).len()).map(Row::Spell)),
            Page::Beliefs => {
                if self.project.config.creation.alignment {
                    rows.push(Row::Alignment);
                }
                if !self.project.db.gods.is_empty() {
                    rows.push(Row::God);
                }
            }
            Page::Store => rows.extend((0..self.creator_store(c).len()).map(Row::Item)),
        }
        rows.extend([Row::Start, Row::Back]);
        rows
    }
}
