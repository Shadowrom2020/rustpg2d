//! Saving and loading: the world's state brought up to date and written ([`Game::write_save`], through `writer.rs`), the
//! autosave, a save loaded ([`Game::load_game`]) and the world made ready for the project's rules ([`Game::prepare_world`]).

use super::*;

/// Saving and loading as they go on: the slot, a save that waits, the writer and the thumbnails.
#[derive(Default)]
pub(super) struct Saving {
    /// Save slot the current game was last saved to / loaded from ("Save and quit" uses it).
    pub(super) slot: Option<String>,
    /// Set while a saved game is being loaded (see `enter_map`).
    pub(super) resuming: bool,
    /// An autosave is due (after a map change, or `Autosave`): written once no event runs.
    pub(super) autosave_pending: bool,
    /// A save asked for while a loaded game's map wasn't entered yet (the fade after loading):
    /// its slot, written as soon as the map is entered (`write_save`, `finish_transition`).
    pub(super) waiting: Option<String>,
    /// Save games, their thumbnails and photos written beside the frame (`writer.rs`).
    pub(super) writer: super::writer::Writer,
    /// A save waits for its thumbnail (captured while drawing), and what waits for that.
    pub(super) thumb_request: Option<String>,
    pub(super) after_thumb: Option<super::thumbs::AfterThumb>,
    /// The screen was read back once (`thumbs.rs`, [`Game::warm_read_back`]).
    pub(super) read_back_ready: bool,
}

/// Save slot of the autosaves (after map changes and the `Autosave` action).
pub(super) const AUTOSAVE: &str = "autosave";

impl Game {
    /// Applies project rules (inventory size, stack limits) to the world state, e.g. after loading.
    pub(super) fn prepare_world(&mut self) {
        // (The dead members' bodies as the items they are while carried: the game's own, in no project's files.)
        self.sync_body_defs();
        // (The members the player made: their definitions are the game's, in no project's files.)
        self.sync_own_defs();
        self.world.party.coins = self.coin_kinds();
        // (Coins in the bag go into the purse.)
        self.world.bank_coins();
        // (The race's parent may have changed since the save: a race became a subrace.)
        self.world.person.race_parent = self.project.db.race(&self.world.person.race).map(|r| r.parent.clone()).unwrap_or_default();
        self.init_skills(self.world.clock.play_time == 0.0 && self.world.place.map.is_empty());
        // Games started without the creator (or saved before it existed) get the default name.
        if self.world.person.name.trim().is_empty() {
            self.world.person.name = self.default_player_name();
        }
        // A game that fixes the player's sex always has it (new games, play-tests, saves).
        if let Some(sex) = self.project.config.creation.sex.fixed() {
            self.world.person.sex = sex;
        }
        let limits = self.project.db.stack_limits();
        // (A save whose backpack's slots hold items keeps them: the size never drops items.)
        let cap = self.bag_size(who::Who::HERO);
        self.world.hero.inventory.resize(cap);
        self.world.hero.inventory.set_limits(limits.clone());
        for c in &mut self.world.party.members {
            c.sheet.inventory.set_limits(limits.clone());
        }
        for inv in self.world.maps.containers.values_mut().flat_map(|m| m.values_mut()) {
            inv.set_limits(limits.clone());
        }
        for inv in self.world.party.stores.values_mut() {
            inv.set_limits(limits.clone());
        }
        self.dress_player();
        // (A player definition may start with a backpack on.)
        let cap = self.bag_size(who::Who::HERO);
        self.world.hero.inventory.resize(cap);
        // A new game is the player character's race (the creator may choose another).
        let fresh = self.world.clock.play_time == 0.0 && self.world.place.map.is_empty();
        let player = self.project.db.character(&self.project.config.player);
        let mut race = player.map(|d| d.race.clone()).unwrap_or_default();
        // (Without the creator a race its look's body belongs to, when its form names none.)
        if race.is_empty() && !self.project.config.creation.enabled {
            race = player.and_then(|d| self.project.db.race_of_body(&d.appearance.model)).map(|r| r.id.clone()).unwrap_or_default();
        }
        if fresh && self.world.person.race.is_empty() && !race.is_empty() {
            self.begin_as_race(&race);
        }
        // Without the creator, the player character's class, level and stat block make the hero
        // (with it, the creator does).
        if fresh && !self.project.config.creation.enabled && self.world.hero.class.is_none() && self.world.hero.level == 0 {
            self.begin_as_player_definition();
        }
        self.refresh_player_size();
        // (The rolls the world brings along were shown when they were made.)
        self.seen.rolls = self.world.dice.roll_count;
    }

    /// The player definition's equipment and carried items: a new game starts with them; a save
    /// from before clothing existed gets the clothing once (instead of showing the underwear).
    fn dress_player(&mut self) {
        if self.world.person.dressed {
            return;
        }
        self.world.person.dressed = true;
        let Some(d) = self.project.db.character(&self.project.config.player) else { return };
        let (eq, inv) = (d.equipment.clone(), d.inventory.clone());
        let fresh = self.world.clock.play_time == 0.0 && self.world.place.map.is_empty();
        for slot in crate::defs::EquipSlot::ALL {
            let mine = self.world.hero.equipment.slot_mut(slot);
            if mine.is_none() && (fresh || slot == crate::defs::EquipSlot::Clothing) {
                *mine = eq.get(slot).cloned();
            }
        }
        if fresh {
            for s in inv {
                self.world.give_item(&s.item, s.count);
            }
        }
    }

    fn sync_world(&mut self) {
        self.persist_patrols();
        self.world.place.map = self.loaded.map.name.clone();
        // On furniture, the spot it was used from (the furniture itself is solid).
        let pos = self.furniture.seat.as_ref().map_or(self.player().pos, |s| s.back);
        self.world.place.pos = (pos.x, pos.y);
        self.world.place.facing = self.player().facing;
        self.world.place.music = Some(&self.battle.peace).filter(|m| **m != self.loaded.map.music).cloned();
        self.sync_spawners();
        self.road_sync();
    }

    /// Saves the game in `slot` and returns once its file is written (its thumbnail follows
    /// with the next frame drawn). Right after a load, before its map is entered (the fade), the
    /// save waits and is written as the map is entered ([`Game::save_waiting`]).
    pub fn save_game(&mut self, slot: &str) -> Result<()> {
        let _in = self.put_in_place();
        self.save_beside(slot)?;
        self.saving.writer.wait();
        let mut failed = None;
        for done in self.saving.writer.finished() {
            match done {
                writer::Done::Failed(e) => failed = Some(e),
                other => self.writer_said(other),
            }
        }
        failed.map_or(Ok(()), |e| Err(anyhow!(e)))
    }

    /// Saves the game in `slot`, its file written beside the frame (`writer.rs`): what the
    /// player's saves do (quick save, the menu's, *Save and quit*).
    pub(super) fn save_beside(&mut self, slot: &str) -> Result<()> {
        self.write_save(slot)?;
        self.saving.slot = Some(slot.to_string());
        Ok(())
    }

    /// Whether a loaded game's map isn't entered yet (the fade after loading: the world's map
    /// and the hero's place are the save's, not yet the running game's).
    fn map_not_entered(&self) -> bool {
        self.loaded.map.name.is_empty()
    }

    /// Writes the save file of `slot` (the game keeps its own slot for *Save and quit*). Asked
    /// for while a loaded game's map isn't entered yet (a save taken then would name no map),
    /// it waits for that and is written then (`write_waiting_save`).
    fn write_save(&mut self, slot: &str) -> Result<()> {
        // (An event on the way too, to its last dialog: it isn't saved.)
        // (Nor the zones a teleport just led into, not entered yet.)
        if self.events.runner.busy() || self.zones_waiting() || self.road_event_running() {
            return Err(anyhow!("can't save during an event"));
        }
        // (Fights aren't saved: the save waits for the end of the fight.)
        if self.fight.is_some() {
            return Err(anyhow!("can't save during a fight"));
        }
        if self.anyone_dying() {
            return Err(anyhow!("can't save while someone is dying"));
        }
        if self.map_not_entered() {
            self.saving.waiting = Some(slot.to_string());
            return Ok(());
        }
        self.sync_world();
        if self.hooked("save") {
            self.hook("save", crate::hooks::map([("slot", slot.into())]));
        }
        self.world.saved_at = menu::now_secs();
        let dir = self.project.saves_dir();
        let mut watch = crate::perf::Watch::start();
        let ron = self.world.to_ron()?;
        watch.step("save", "serialise", &format!("slot={slot} bytes={}", ron.len()));
        // (Written whole beside the frame, in order with its thumbnail; a failure is said when known.)
        self.saving.writer.send(writer::Job::File { path: dir.join(format!("{slot}.ron")), bytes: ron.into_bytes(), what: format!("the save {slot}") });
        watch.step("save", "handed", &format!("slot={slot}"));
        self.request_thumbnail(slot);
        Ok(())
    }

    /// The slot of a save asked for while a loaded game's map isn't entered yet: written as
    /// soon as it is (`None` when no save waits).
    pub fn save_waiting(&self) -> Option<&str> {
        self.saving.waiting.as_deref()
    }

    /// Writes the save asked for while a loaded game's map wasn't entered yet, now that it is.
    pub(super) fn write_waiting_save(&mut self) {
        let Some(slot) = self.saving.waiting.take() else { return };
        if let Err(e) = self.write_save(&slot) {
            crate::say!(Game, "the save {slot} asked for while loading failed: {e:#}");
            self.ui.toast(format!("Save failed: {e}"));
        }
    }

    /// Takes what the writer finished: a save that could not be written is said (a toast and
    /// the log), a photo's place is kept for its line.
    pub(super) fn writer_news(&mut self) {
        for done in self.saving.writer.finished() {
            self.writer_said(done);
        }
    }

    fn writer_said(&mut self, done: writer::Done) {
        match done {
            writer::Done::Failed(e) => self.ui.toast(e),
            writer::Done::Photo(Ok(place)) => self.photo.last = place,
            writer::Done::Photo(Err(e)) => self.photo.last = format!("could not be saved ({e})"),
        }
    }

    /// Waits until the files handed to the writer are written (save games, thumbnails,
    /// photos): before the saves are read, and when the game ends (closing waits for a save in
    /// flight; dropping the game does too).
    pub fn finish_writes(&mut self) {
        let _in = self.put_in_place();
        self.saving.writer.wait();
        self.writer_news();
    }

    /// Writes a due autosave once the game is calm: no event, cut-scene, dialog, fade or
    /// defeat in progress.
    pub(super) fn update_autosave(&mut self) {
        if !self.saving.autosave_pending || self.fight.is_some() || self.anyone_dying() || self.events.runner.busy() || self.zones_waiting() || self.ui.dialog_open() || self.game_over.is_some() || !matches!(self.map_change.fade, Fade::None) || self.on_title() || self.cutscene_active() {
            return;
        }
        // (A fight on the way won: it is saved once the way is clear, one autosave for both.)
        if self.road_fight_unsettled() {
            return;
        }
        self.saving.autosave_pending = false;
        match self.write_save(AUTOSAVE) {
            Ok(()) => self.ui.toast("Autosaved".into()),
            Err(e) => {
                crate::say!(Game, "autosave failed: {e:#}");
                self.ui.toast(format!("Autosave failed: {e}"));
            }
        }
    }

    /// For `status()`: "pending", "saved" (the file exists) or "none".
    pub(super) fn autosave_status(&self) -> &'static str {
        // (What was handed to the writer is on disk first: the answer doesn't hang on its speed.)
        self.saving.writer.wait();
        if self.saving.autosave_pending {
            "pending"
        } else if crate::sys::exists(&self.project.saves_dir().join(format!("{AUTOSAVE}.ron"))) {
            "saved"
        } else {
            "none"
        }
    }

    /// Takes a loaded save's world over (a save, or `--load` at the start): the hero's derived
    /// state follows.
    pub(super) fn adopt_world(&mut self, world: WorldState) {
        self.player_mut().facing = world.place.facing;
        self.world = world;
        self.prepare_world();
        // (What the class adds to checks isn't saved: it follows from the class.)
        self.refresh_training();
        if self.world.hero.hp.is_none_or(|hp| hp <= 0) {
            self.world.hero.hp = Some(self.player_max_hp());
        }
    }

    /// A new game or a loaded one took the place of the one played: what the runtime kept of that one goes: its events and
    /// questions, its fight (not wound down: its rounds and falls are not the new world's), its windows, what was
    /// under way. Called once the new [`WorldState`] is in place; the map is entered afterwards ([`Game::enter_map`],
    /// which clears what goes with a map). What stays, and why: the table in `Documentation/architecture.md`,
    /// *What a new game, a load and a map change clear*. New state of the game that isn't saved gets its line here and there.
    pub(super) fn forget_game_left(&mut self) {
        // (Events queued for the game left, a new game's map enter, its intro, don't run on the other one: entering its
        // map queues its own.)
        self.record_forgotten();
        self.events.runner.clear();
        self.events.pending.clear();
        (self.events.put_in, self.events.passed) = Default::default();
        self.reset_common_events();
        self.clear_routes();
        self.reset_cutscene();
        self.quest_watch = Default::default();
        self.reset_roadside();
        self.fight = None;
        self.turns.opening = None;
        (self.turns.dying, self.turns.handed_on) = (Vec::new(), false);
        self.turns.clock = Default::default();
        self.resolving = Default::default();
        self.cancel_aim();
        self.skills = Default::default();
        self.areas.clear();
        (self.battle.threat_t, self.battle.threatened, self.battle.won) = (0.0, false, 0);
        self.item_use = Default::default();
        self.combat.reset();
        self.game_over = None;
        // (Members picked on *Your party* are given to the new game after this: `party_builder.rs`.)
        self.party = Default::default();
        self.your_party.picked = None;
        self.moves = Default::default();
        self.chasms = Default::default();
        self.furniture = Default::default();
        self.gathering = Default::default();
        self.locks = Default::default();
        self.npc_doors.clear();
        self.speaking = Default::default();
        self.ui = Ui::default();
        self.windows = Default::default();
        self.inv = Default::default();
        self.shop = Default::default();
        self.crafting = Default::default();
        self.journal = Default::default();
        self.worldmap_close();
        self.bar = Default::default();
        (self.hud.hidden, self.hud.hidden_by_key) = (false, false);
        self.mouse.order = None;
        self.reset_camera();
        self.effects.entering_map();
        self.forget_shown();
        self.juice.forget();
        // The hero's entity goes from game to game: who it is stands in the world, what it was just doing goes.
        let hero = &mut self.loaded.entities.hero;
        (hero.emote, hero.bark) = (None, None);
        hero.follow = Default::default();
        hero.fighter = Default::default();
        hero.lying = Default::default();
        hero.body.move_target = None;
        // (The hour and the worn magic are looked at afresh.)
        self.seen.magic = 0;
        self.seen.clock = None;
        self.saving.autosave_pending = false;
        self.map_change.cache.clear();
        self.loaded.map.name.clear();
    }

    pub fn load_game(&mut self, slot: &str) -> Result<()> {
        let _in = self.put_in_place();
        self.finish_writes();
        let s = crate::sys::read_to_string(&self.project.saves_dir().join(format!("{slot}.ron")))?;
        let world = WorldState::from_ron(&s)?;
        // The save's map first: if it can't be read, the running game stays as it is.
        let fresh = self.project.load_map(&world.place.map).with_context(|| format!("loading the save's map '{}'", world.place.map))?;
        self.saving.slot = Some(slot.to_string());
        let map = world.place.map.clone();
        let pos = vec2(world.place.pos.0, world.place.pos.1);
        self.adopt_world(world);
        self.forget_game_left();
        // Rebuild the map from scratch so entity states from the save apply.
        self.map_change.cache.push_back(fresh);
        self.saving.resuming = true;
        // (Loading wins over a fade-out already running.)
        self.start_arrival(&map, &Arrival::Pos(pos));
        self.map_change.fade = Fade::Out { t: 0.0, map, arrival: Arrival::Pos(pos) };
        self.ui.toast("Game loaded".into());
        if self.hooked("load") {
            self.hook("load", crate::hooks::map([("slot", slot.into())]));
        }
        Ok(())
    }
}
