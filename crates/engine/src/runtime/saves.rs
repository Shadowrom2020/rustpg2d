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
        if self.events.runner.busy() || self.road_event_running() {
            return Err(anyhow!("can't save during an event"));
        }
        // (Fights aren't saved: the save waits for the end of the fight.)
        if self.fight.is_some() {
            return Err(anyhow!("can't save during a fight"));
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
        if !self.saving.autosave_pending || self.fight.is_some() || self.events.runner.busy() || self.ui.dialog_open() || self.game_over.is_some() || !matches!(self.map_change.fade, Fade::None) || self.on_title() || self.cutscene_active() {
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

    pub fn load_game(&mut self, slot: &str) -> Result<()> {
        let _in = self.put_in_place();
        self.finish_writes();
        let s = crate::sys::read_to_string(&self.project.saves_dir().join(format!("{slot}.ron")))?;
        let world = WorldState::from_ron(&s)?;
        // The save's map first: if it can't be read, the running game stays as it is.
        let fresh = self.project.load_map(&world.place.map).with_context(|| format!("loading the save's map '{}'", world.place.map))?;
        self.saving.slot = Some(slot.to_string());
        self.hud.hidden = false;
        self.reset_cutscene();
        let map = world.place.map.clone();
        let pos = vec2(world.place.pos.0, world.place.pos.1);
        self.adopt_world(world);
        self.events.runner.clear();
        // Events queued for the game left (a new game's map enter, its intro) don't run on the
        // loaded one: entering the save's map queues its own.
        self.events.pending.clear();
        self.reset_common_events();
        self.reset_roadside();
        self.reset_camera();
        self.windows.scroll = None;
        self.windows.travel = None;
        self.ui = Ui::default();
        self.inv = Default::default();
        // (A chasm's menu, a leap, a climb of the game left: the save's own come with its world.)
        self.chasms = Default::default();
        self.game_over = None;
        self.saving.autosave_pending = false;
        self.seen.clock = None;
        self.combat.reset();
        self.loaded.entities.hero.fighter.invuln = 0.0;
        // Rebuild the map from scratch so entity states from the save apply.
        self.map_change.cache.clear();
        self.map_change.cache.push_back(fresh);
        self.loaded.map.name.clear();
        self.saving.resuming = true;
        // Loading wins over a fade-out or a "leave them behind?" question already running.
        self.party.leaving = None;
        self.party.leave_hold = 0.0;
        self.start_arrival(&map, &Arrival::Pos(pos));
        self.map_change.fade = Fade::Out { t: 0.0, map, arrival: Arrival::Pos(pos) };
        self.ui.toast("Game loaded".into());
        if self.hooked("load") {
            self.hook("load", crate::hooks::map([("slot", slot.into())]));
        }
        Ok(())
    }
}
