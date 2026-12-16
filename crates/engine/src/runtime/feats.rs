//! Feats at runtime (`feats.rs` has the definitions): a feat given outright (`give_feat`, the
//! action *Give feat*) and the `feats=` status field. Feats taken at a level-up or in the creator
//! are rows of the level-up window (`levelup.rs`); what they do is added to the traits
//! (`classes.rs`).

use super::Game;

impl Game {
    /// Gives the hero feat `id` whatever its prerequisite asks (a repeatable one again, another
    /// only once): its ability points go to the first abilities it allows below its maximum, its
    /// skills or tools to the first the hero lacks, its spells (Magic Initiate) are the first of
    /// the first list, cast with the first ability it allows.
    pub(super) fn give_feat(&mut self, id: &str) {
        let Some(f) = self.project.db.feat(id).cloned() else {
            eprintln!("[feats] no feat '{id}'");
            return;
        };
        if !f.repeatable && self.world.has_feat(id) {
            eprintln!("[feats] the hero has the feat '{id}' already");
            return;
        }
        let mut abilities = *self.world.base_abilities_mut();
        let max = f.ability_increase.max();
        let mut picks = Vec::new();
        for _ in 0..f.ability_increase.points {
            let mut scores = abilities;
            crate::feats::raise(&self.project.db, &mut scores, &std::iter::once(format!("{}{id}", crate::feats::PICK)).chain(picks.iter().cloned()).collect::<Vec<_>>());
            let Some(a) = f.ability_increase.allowed().into_iter().find(|a| scores.score(*a) < max) else { break };
            picks.push(format!("{}{}", crate::feats::ABILITY_PICK, a.id()));
        }
        let skills = crate::srd::abilities::SKILLS.iter().map(|s| s.0).chain(crate::srd::abilities::TOOLS.iter().map(|t| t.0));
        picks.extend(skills.filter(|p| !self.world.is_proficient(p)).take(f.proficiencies as usize).map(str::to_string));
        // Its spells (Magic Initiate): the first list, ability and spells.
        let mut rows = Vec::new();
        let pick = |rows: &[super::levelup::ChoiceRow], k: usize| super::levelup::default_pick(rows, k);
        self.feat_rows(id, &f, &abilities, &[], &[], &mut rows, &pick);
        picks.extend(rows.iter().enumerate().filter(|(_, r)| r.options.first().is_some_and(|o| o.0.contains(':') && !o.0.starts_with(crate::feats::ABILITY_PICK))).filter_map(|(k, r)| r.options.get(super::levelup::default_pick(&rows, k)).map(|o| o.0.clone())));
        let taken = crate::feats::TakenFeat { id: id.to_string(), picks };
        crate::feats::raise(&self.project.db, &mut abilities, &taken.as_picks());
        self.world.abilities = abilities;
        self.world.feats.push(taken);
        self.refresh_training();
        self.ui.toast(format!("{}: {}", crate::lang::tr_ui("New feat"), crate::lang::tr(&f.name)));
    }

    /// `feats=`: the hero's feats (`alert,archery`; `-` = none), then the party members' with
    /// feats (`[finn=defense]`).
    pub(super) fn feats_status(&self) -> String {
        let ids = |v: Vec<crate::feats::TakenFeat>| v.into_iter().map(|f| f.id).collect::<Vec<_>>().join(",");
        let hero = ids(self.world.taken_feats());
        let party: Vec<String> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.companion.is_some())
            .filter_map(|e| {
                let v = ids(self.who_feats(super::turns::Who::Npc(e.uid)));
                (!v.is_empty()).then(|| format!("{}={v}", if e.name.is_empty() { &e.def } else { &e.name }))
            })
            .collect();
        let hero = if hero.is_empty() { "-".to_string() } else { hero };
        if party.is_empty() {
            hero
        } else {
            format!("{hero}[{}]", party.join(" "))
        }
    }
}
