//! The SRD sheet page and spells at runtime: the Sheet (K: ability scores, saving throws, the 18
//! skills, proficiencies, features) and Spells (L: the spellbook: known and prepared spells by
//! level, the slots, casting outside fights) tabs of the character window, learning spells, the
//! light spell's glow and the scripts' magic targeting (`aim()`). Slots, preparation and casting
//! are `spells.rs` and `turns/casting.rs`.

use std::collections::HashMap;

use gfx::prelude::*;

use super::input::{self, Act};
use super::who::Who;
use super::{skin, Game};
use crate::defs::LightSpec;
use crate::srd::abilities::{self, Ability, SKILLS};
use super::text::{draw_text};

const LIST_W: f32 = 300.0;
const PAD: f32 = 16.0;
const ROW: f32 = 40.0;

/// A monster's spellcasting used today: slots spent by level, innate spells' uses by spell.
pub(super) type MonsterSpent = ([u32; 9], HashMap<String, u32>);

/// Runtime state of the systems (not saved except through `WorldState`).
#[derive(Default)]
pub(super) struct Skills {
    open: bool,
    /// 0 = skills, 1 = magic.
    tab: usize,
    sel: [usize; 2],
    /// A "Light" spell around the player: (light, seconds left).
    pub(super) light: Option<(LightSpec, f32)>,
    /// The party member who carries that light (it cast the spell, 0.44); None: the hero.
    pub(super) light_on: Option<u32>,
    /// Magic targeting: waiting for the player to click a target.
    aiming: Option<Aim>,
    /// Characters who are no party member concentrating on a spell: uid -> (its effects' source, seconds left). Not
    /// saved; a member's is in its record (`CharacterState::concentration`).
    pub(super) npc_concentration: HashMap<u32, (String, f32)>,
    /// Monsters' spellcasting used today (by map and uid): slots spent by level, innate spells'
    /// uses. Not saved; dawn gives them back.
    pub(super) monster_spent: HashMap<(String, u32), MonsterSpent>,
    /// The spellbook's slot level for the selected spell (0 = the lowest).
    slot: u32,
}

/// What the player is aiming (a script's `aim()`).
#[derive(Debug)]
struct Aim {
    /// Script function called with the target (tile coordinates).
    script: String,
    /// Whose event asked for it.
    ctx: crate::events::runner::ActionCtx,
}

/// Top of the list and details below the header line.
const LIST_TOP: f32 = 56.0;

fn row_rect(r: Rect, i: usize) -> Rect {
    Rect::new(r.x + PAD, r.y + LIST_TOP + i as f32 * ROW, LIST_W - PAD, ROW - 4.0)
}

/// The sheet's hit points: `12 / 20`, with temporary hit points `12 / 20 (+5)`.
fn hp_shown(hp: i32, max: i32, temp: i32) -> String {
    if temp > 0 {
        format!("{} / {max} (+{temp})", hp.max(0))
    } else {
        format!("{} / {max}", hp.max(0))
    }
}

impl Game {
    /// The Skills tab (the SRD page) is always there.
    pub(super) fn skills_on(&self) -> bool {
        true
    }

    /// The Spells tab: the project has magic, or the hero casts or knows spells.
    pub(super) fn magic_on(&self) -> bool {
        self.project.config.skills.magic_on() || self.spellcasting(self.actor()).is_some() || !self.known_of(self.actor()).is_empty()
    }

    /// The Light spell's light around the hero (not when a party member cast it: [`Self::member_light`]).
    pub(super) fn spell_light(&self) -> Option<LightSpec> {
        self.skills.light.as_ref().filter(|_| self.skills.light_on.is_none()).map(|l| l.0.clone())
    }

    /// The Light spell's light around the party member who cast it: where it stands and the light.
    pub(super) fn member_light(&self) -> Option<(Vec2, LightSpec)> {
        let uid = self.skills.light_on?;
        let l = self.skills.light.as_ref()?;
        let e = self.loaded.entities.iter().find(|e| e.uid == uid && e.active)?;
        Some((e.body.pos, l.0.clone()))
    }

    /// A Light spell's glow carried by `who` (the hero, a party member) for `seconds`.
    pub(super) fn carried_light_for(&mut self, who: Who, radius: f32, seconds: f32, color: [u8; 3], flicker: bool) {
        self.player_light_for(radius, seconds, color, flicker);
        self.skills.light_on = who.npc();
    }

    /// Once per frame: the light spell's timer, concentration outside fights.
    pub(super) fn update_skills(&mut self, dt: f32) {
        self.refresh_armor_training();
        self.refresh_load();
        self.refresh_senses();
        self.update_magic_items();
        if let Some(l) = &mut self.skills.light {
            l.1 -= dt;
            if l.1 <= 0.0 {
                self.skills.light = None;
                self.skills.light_on = None;
            }
        }
        if self.fight.is_none() {
            self.tick_concentration(dt);
            self.tick_shapes(dt, None);
            self.tick_areas(dt, None);
        }
        self.drop_concentration_when_incapacitated();
        self.drop_idle_concentration();
        self.back_in_the_world();
        self.douse_fires();
        self.end_broken_bonds();
    }

    /// A new game or a loaded one: no glow, no aiming, no foe concentrating.
    pub(super) fn init_skills(&mut self, _new_game: bool) {
        self.skills.light = None;
        self.skills.light_on = None;
        self.skills.npc_concentration.clear();
        self.skills.monster_spent.clear();
        self.cancel_aim();
    }

    /// Learns a spell (the *Learn spell* action, `learn_spell`): only a caster whose class list
    /// has it (the strict SRD); a known caster or a wizard adds it to what it knows. Returns
    /// false if it can't be learned.
    pub fn learn_spell(&mut self, id: &str) -> bool {
        let _in = self.put_in_place();
        let Some(d) = self.project.db.spell(id).cloned() else {
            crate::say!(Game, "unknown spell '{id}'");
            return false;
        };
        let name = crate::lang::tr(&d.name);
        if self.world.hero.spells.contains(id) {
            self.ui.toast(crate::lang::tr_ui("You already know {}").replace("{}", &name));
            return false;
        }
        if !self.on_list(Who::HERO, &d) {
            self.ui.toast(crate::lang::tr_ui("You can't make sense of it.").into_owned());
            return false;
        }
        self.add_known(Who::HERO, &[id.to_string()]);
        self.audio.play(&self.project.config.sfx.pickup);
        self.ui.toast(crate::lang::tr_ui("Learned {}").replace("{}", &name));
        true
    }

    /// Casts a spell outside a fight (the Spells tab, the action bar's Cast, `cast_spell`); a heal with
    /// companions around asks whom first. Returns true when it was cast (or the choice opened).
    pub fn cast_spell(&mut self, id: &str) -> bool {
        let _in = self.put_in_place();
        self.cast_spell_at(id, None)
    }

    fn cast_spell_at(&mut self, id: &str, slot: Option<u32>) -> bool {
        if self.events.runner.busy() {
            return false;
        }
        let Some(d) = self.project.db.spell(id).cloned() else { return false };
        if self.fight.is_some() {
            self.ui.toast(crate::lang::tr_ui("In a fight: use the action bar").into_owned());
            return false;
        }
        // (A spell with modes, `SpellPart::Mode`: which one, in the action bar's list; then it is cast.)
        let modes: Vec<String> = d.modes().iter().map(|m| m.to_string()).collect();
        if !modes.is_empty() {
            let level = slot.unwrap_or(d.level);
            self.open_mode_list(self.actor(), &d, level, |k| super::actionbar::BarPick::SpellMode(id.to_string(), k, slot));
            return true;
        }
        self.cast_spell_in_mode(id, slot)
    }

    /// The action bar's list of the ways of spell `d` (`SpellPart::Mode`) in `who`'s hands at `level`; `pick`: what choosing one does.
    pub(super) fn open_mode_list(&mut self, who: Who, d: &crate::skills::SpellDef, level: u32, pick: impl Fn(usize) -> super::actionbar::BarPick) {
        let modes: Vec<String> = d.modes().iter().map(|m| m.to_string()).collect();
        let rows = modes
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let why = if level < d.mode_from(k) {
                    Some("A higher spell slot is needed")
                } else {
                    self.holds_none(who, &d.in_mode(k)).then_some("It holds nobody")
                };
                super::actionbar::BarRow { label: crate::lang::tr(m), detail: self.mode_summary(who, d, k, level), why, pick: pick(k) }
            })
            .collect();
        self.open_bar_list(crate::menus::BarEntry::Custom { label: format!("{}: {}", crate::lang::tr(&d.name), crate::lang::tr_ui(d.mode_question())), function: String::new(), detail: String::new() }, rows);
    }

    /// Casts spell `id` outside a fight in the mode chosen (`Game.resolving.mode`): [`Self::cast_spell`] past the
    /// choice of a mode.
    pub(super) fn cast_spell_in_mode(&mut self, id: &str, slot: Option<u32>) -> bool {
        let Some(d) = self.project.db.spell(id).map(|d| d.in_mode(self.resolving.mode)) else { return false };
        let who = self.actor();
        if d.heals() && self.can_cast(who, id) && self.start_heal_pick(who, super::healing::HealSource::Spell(id.to_string())) {
            return true;
        }
        // (Not a spell of its class now: a feat's or a species' own healing spell asks whom to heal too.)
        if d.heals() && !self.can_cast(who, id) {
            if let Some(a) = self.trait_spell(who, id).filter(|a| self.has_uses(who, a)) {
                if self.start_heal_pick(who, super::healing::HealSource::ClassAct(a.id)) {
                    return true;
                }
            }
        }
        match self.cast_out_of_fight_by(who, id, slot, false) {
            Ok(()) => true,
            Err(why) => {
                self.resolving.mode = 0;
                self.ui.toast(format!("{}: {}", crate::lang::tr(&d.name), crate::lang::tr_ui(why)));
                false
            }
        }
    }

    /// A healing spell of `by` (the hero, a party member who acts) on whom the heal choice picked (the slot spent then).
    pub(super) fn cast_heal_on(&mut self, id: &str, by: Who, target: Who) -> bool {
        let Some(d) = self.project.db.spell(id).cloned() else { return false };
        let slot = if d.level == 0 {
            0
        } else {
            match self.lowest_slot(by, d.level) {
                Some(s) => s,
                None => {
                    self.ui.toast(crate::lang::tr_ui("No spell slot left").into_owned());
                    return false;
                }
            }
        };
        self.spend_slot(by, slot);
        self.resolve_spell(by, &d, slot, &[target], None);
        self.ui.toast(crate::lang::tr(&d.name));
        true
    }

    /// Starts magic targeting for a script (the Aim action / `aim()`): the chosen target goes
    /// to `function(x, y)`.
    pub(super) fn start_aim(&mut self, function: &str, ctx: &crate::events::runner::ActionCtx) {
        self.skills.aiming = Some(Aim { script: function.to_string(), ctx: ctx.clone() });
        show_mouse(false);
        self.ui.toast(crate::lang::tr_ui("Click a target  (right-click cancels, X: straight ahead)").into_owned());
    }

    pub(super) fn aiming(&self) -> bool {
        self.skills.aiming.is_some()
    }

    pub(super) fn cancel_aim(&mut self) {
        if self.skills.aiming.take().is_some() {
            show_mouse(true);
        }
    }

    /// Fires what is being aimed towards `aim` (world point; `None` = straight ahead).
    fn fire_aim(&mut self, aim: Option<Vec2>) {
        let Some(Aim { script, ctx }) = self.skills.aiming.take() else { return };
        show_mouse(true);
        let origin = self.cast_origin();
        let ts = self.ts();
        // Straight ahead: five tiles in the facing direction.
        let target = aim.unwrap_or_else(|| origin + Vec2::from(self.player().facing.dir()) * 5.0 * ts);
        if let Some(f) = crate::entity::Facing::from_vec(target.x - origin.x, target.y - origin.y) {
            self.player_mut().facing = f;
        }
        let args = vec![rhai::Dynamic::from((target.x / ts) as f64), rhai::Dynamic::from((target.y / ts) as f64)];
        self.sync_script_player();
        self.enter_subject(&ctx);
        let actions = self.scripts.call_args(&mut self.world, &script, args, ctx.owner);
        self.events.runner.push(&actions, &ctx);
    }

    /// Center of the enemy under the mouse while aiming.
    fn aim_target(&self) -> Option<Vec2> {
        let i = self.entity_under(self.mouse_world())?;
        let e = &self.loaded.entities[i];
        (e.hostile && e.max_hp > 0).then(|| e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0))
    }

    /// Aiming: left click fires at the enemy under the cursor (or at the clicked point), X fires
    /// straight ahead, right click / Esc cancel. Returns (key consumed, mouse consumed).
    pub(super) fn update_aim(&mut self, key_consumed: bool, mouse_consumed: bool) -> (bool, bool) {
        if !self.aiming() {
            return (false, false);
        }
        if self.modal() || self.events.runner.busy() {
            // A dialog or window opened meanwhile: the aim waits (the cursor stays normal there).
            return (false, false);
        }
        if !key_consumed && input::act_pressed(Act::Cancel) {
            self.cancel_aim();
            return (true, false);
        }
        if !key_consumed && input::act_pressed(Act::Attack) {
            self.fire_aim(None);
            return (true, false);
        }
        // (Clicks on the HUD aren't aimed into the world under it.)
        if mouse_consumed || self.hud_has_pointer() {
            return (false, false);
        }
        if input::mouse_pressed(MouseButton::Right) {
            self.cancel_aim();
            return (false, true);
        }
        if input::mouse_pressed(MouseButton::Left) {
            let aim = self.aim_target().unwrap_or_else(|| self.mouse_world());
            self.fire_aim(Some(aim));
            return (false, true);
        }
        (false, false)
    }
    /// The magic crosshair that replaces the mouse cursor while aiming (screen space).
    pub(super) fn draw_aim_cursor(&self) {
        if !self.aiming() || self.modal() {
            return;
        }
        let m = input::mouse_pos();
        let t = get_time() as f32;
        let on_enemy = self.aim_target().is_some();
        let col = if on_enemy { Color::new(1.0, 0.85, 0.3, 1.0) } else { Color::new(0.55, 0.75, 1.0, 1.0) };
        let r = if on_enemy { 14.0 } else { 11.0 } + (t * 6.0).sin() * 1.5;
        draw_circle_lines(m.x, m.y, r, 2.0, col);
        draw_circle_lines(m.x, m.y, r * 0.45, 1.5, Color::new(col.r, col.g, col.b, 0.7));
        for k in 0..4 {
            let a = t * 1.5 + k as f32 * std::f32::consts::FRAC_PI_2;
            let (c, s) = (a.cos(), a.sin());
            draw_line(m.x + c * (r + 3.0), m.y + s * (r + 3.0), m.x + c * (r + 9.0), m.y + s * (r + 9.0), 2.0, col);
        }
        draw_circle(m.x, m.y, 2.0, WHITE);
        if let Some(target) = self.aim_target() {
            // The enemy about to be hit gets a glowing ring in world space.
            let p = self.seen_on_screen(target);
            let scale = self.view_scale();
            draw_circle_lines(p.x, p.y, 18.0 * scale, 2.5, Color::new(1.0, 0.85, 0.3, 0.6 + 0.3 * (t * 8.0).sin()));
        }
    }

    /// Damages every character within `radius` tiles of the player (`cast`: the player's spell,
    /// which the characters hurt notice; a scripted blast isn't).
    pub(super) fn damage_around(&mut self, damage: i32, radius: f32, cast: bool, damage_type: Option<crate::srd::DamageType>) {
        self.damage_at(self.player().pos, damage, radius, cast, damage_type);
    }

    /// Damages every character within `radius` tiles of `center` (world pixels); `cast` = the
    /// player's own (see [`Self::damage_around`]).
    pub(super) fn damage_at(&mut self, center: Vec2, damage: i32, radius: f32, cast: bool, damage_type: Option<crate::srd::DamageType>) {
        let ts = self.ts();
        let dmg = damage;
        let targets: Vec<usize> = (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && e.hostile && e.max_hp > 0 && e.fighter.invuln <= 0.0 && e.body.pos.distance(center) <= radius.max(0.5) * ts
            })
            .collect();
        let attacker = cast.then_some(self.player().pos);
        for i in targets {
            // (Gone by the blow before: summoned by a caster whose concentration broke.)
            if !self.loaded.entities[i].active {
                continue;
            }
            self.strike_entity(i, dmg, super::combat::Blow { attacker, damage_type, ..Default::default() });
        }
        self.effects.puffs.push((center, 0.0));
    }

    pub(super) fn player_light_for(&mut self, radius: f32, seconds: f32, color: [u8; 3], flicker: bool) {
        self.skills.light = Some((LightSpec { intensity: 0.9, ..LightSpec::new(radius, color, flicker) }, seconds.max(0.1)));
        self.skills.light_on = None;
    }

    // ---------------------------------------------------------------- screen

    pub(super) fn skills_open(&self) -> bool {
        self.skills.open
    }

    /// 0 = the Skills tab, 1 = the Spells tab.
    pub(super) fn skills_tab(&self) -> usize {
        self.skills.tab
    }

    /// Shows the Skills (0) or Spells (1) tab of the character window.
    pub(super) fn show_skills(&mut self, tab: usize) {
        if self.skills_on() {
            self.skills.open = true;
            self.skills.tab = if self.magic_on() { tab.min(1) } else { 0 };
        }
    }

    pub(super) fn close_skills(&mut self) {
        self.skills.open = false;
    }

    /// The tab's area: the character window's content.
    fn skills_rect(&self) -> Rect {
        self.window_content()
    }

    /// Rows of the current tab: the sheet's features, or the spellbook's spells (by level).
    fn skill_rows(&self) -> Vec<String> {
        if self.skills.tab == 0 {
            // The sheet's rows: its features and traits (Up / Down read them).
            self.sheet_features().into_iter().map(|(name, _)| name).collect()
        } else {
            self.spellbook_rows()
        }
    }

    /// The spellbook's spells: those known, those a preparing caster may prepare and those of a feat or the species;
    /// by level.
    fn spellbook_rows(&self) -> Vec<String> {
        let who = self.actor();
        let mut ids: Vec<String> = self.known_of(who);
        for id in self.preparable(who) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        // (And those a feat or the species casts without a slot.)
        for a in self.class_acts(who) {
            if let crate::classes::ActEffect::Spell { spell, .. } = a.effect {
                if !ids.contains(&spell) {
                    ids.push(spell);
                }
            }
        }
        let mut v: Vec<(u32, String, String)> = ids.into_iter().filter_map(|id| self.project.db.spell(&id).map(|d| (d.level, d.name.clone(), id.clone()))).collect();
        v.sort();
        v.into_iter().map(|(_, _, id)| id).collect()
    }

    /// Handles the open Skills / Spells tab (the keys that open, switch and close tabs are the
    /// character window's). Returns (key consumed, mouse consumed).
    pub(super) fn update_skills_ui(&mut self, allow: bool, _key_consumed: bool) -> (bool, bool) {
        let who = self.actor();
        if !allow || !self.skills_on() || !self.skills.open {
            return (false, false);
        }
        let r = self.skills_rect();
        let m = input::mouse_pos();
        let click = input::mouse_pressed(MouseButton::Left);
        if input::act_pressed(Act::Cancel) || (click && !self.window_rect().contains(m)) {
            self.skills.open = false;
            return (true, true);
        }
        let rows = self.skill_rows();
        let tab = self.skills.tab;
        let before = self.skills.sel[tab];
        let sel = &mut self.skills.sel[tab];
        if input::act_pressed(Act::Down) {
            *sel = (*sel + 1).min(rows.len().saturating_sub(1));
        }
        if input::act_pressed(Act::Up) {
            *sel = sel.saturating_sub(1);
        }
        // The wheel over the window moves the selection (the list follows it); over a text that
        // scrolls (a long description) it scrolls that.
        let wheel = input::wheel();
        if wheel != 0.0 && self.window_rect().contains(m) && !self.windows.scrolls.over(m) {
            let sel = &mut self.skills.sel[tab];
            *sel = if wheel > 0.0 { sel.saturating_sub(1) } else { (*sel + 1).min(rows.len().saturating_sub(1)) };
        }
        if click {
            // (The rows shown: the list scrolls with the selection.)
            let (first, visible) = self.list_window(tab, rows.len());
            for k in 0..visible.min(rows.len().saturating_sub(first)) {
                let hit = if tab == 0 { self.sheet_feature_rect(k) } else { row_rect(r, k) };
                if hit.contains(m) {
                    self.skills.sel[tab] = first + k;
                }
            }
        }
        if self.skills.sel[tab] != before {
            self.skills.slot = 0;
        }
        // The sheet: R takes a short rest.
        if tab == 0 && input::pressed(KeyCode::R) && self.combat.enabled() {
            self.skills.open = false;
            self.open_short_rest();
            return (true, true);
        }
        // M (or its button): the Weapon Mastery list (`mastery.rs`).
        if tab == 0 && (input::pressed(KeyCode::M) || (click && self.mastery_button().is_some_and(|b| b.contains(m)))) && self.mastery_feature(who).is_some() {
            self.skills.open = false;
            self.open_mastery_list();
            return (true, true);
        }
        let sel = self.skills.sel[tab].min(rows.len().saturating_sub(1));
        let Some(id) = rows.get(sel).cloned() else { return (true, true) };
        let enter = input::act_pressed(Act::Confirm) || (click && Self::button_rect(r).contains(m));
        if tab == 1 {
            // Left / right: the slot level to cast it with.
            let level = self.project.db.spell(&id).map_or(1, |d| d.level);
            if level >= 1 {
                let slots: Vec<u32> = (level..=9).filter(|l| self.slots_left(who)[*l as usize - 1] > 0).collect();
                if !slots.is_empty() {
                    let cur = slots.iter().position(|l| *l == self.skills.slot).unwrap_or(0);
                    let step = if input::act_pressed(Act::Right) { 1 } else if input::act_pressed(Act::Left) { slots.len() - 1 } else { 0 };
                    self.skills.slot = slots[(cur + step) % slots.len()];
                }
            }
            if enter {
                let slot = (self.skills.slot >= 1).then_some(self.skills.slot);
                if self.cast_spell_at(&id, slot) {
                    self.skills.open = false;
                }
            }
            // P: prepare or unprepare it.
            // (An always prepared spell has no button: P says why.)
            let button = click && Self::prepare_rect(r).contains(m) && self.spell_prepare_button(&id).is_some();
            if (input::pressed(KeyCode::P) || button) && self.prepare_max(who) > 0 && level >= 1 {
                let on = !self.prepared_of(who).contains(&id);
                if let Err(why) = self.set_prepared(who, &id, on) {
                    self.ui.toast(crate::lang::tr_ui(why).into_owned());
                }
            }
        }
        (true, true)
    }

    /// The first row shown of tab `tab`'s list of `len` and how many rows fit: a long list
    /// scrolls with the selection (the Sheet's features, the Spells).
    fn list_window(&self, tab: usize, len: usize) -> (usize, usize) {
        let r = self.skills_rect();
        let visible = if tab == 0 {
            let bottom = r.bottom() - 132.0;
            (((bottom - self.sheet_feature_rect(0).y) / 22.0).floor() as usize).max(1)
        } else {
            (((r.h - 44.0 - LIST_TOP) / ROW).floor() as usize).max(1)
        };
        let sel = self.skills.sel[tab].min(len.saturating_sub(1));
        (sel.saturating_sub(visible - 1), visible)
    }

    /// The sheet's *Weapon mastery (M)* button, for whoever acts and has the feature: right of the selected
    /// feature's name.
    fn mastery_button(&self) -> Option<Rect> {
        self.mastery_feature(self.actor())?;
        let r = self.skills_rect();
        Some(Rect::new(r.right() - PAD - 240.0, r.bottom() - 132.0 + 12.0, 240.0, 26.0))
    }

    fn button_rect(r: Rect) -> Rect {
        Rect::new(r.x + LIST_W + 26.0, r.y + r.h - 70.0, 200.0, 30.0)
    }

    fn prepare_rect(r: Rect) -> Rect {
        Rect::new(r.x + LIST_W + 240.0, r.y + r.h - 70.0, 200.0, 30.0)
    }

    pub(super) fn draw_skills_ui(&self) {
        let who = self.actor();
        if !self.skills.open {
            return;
        }
        // The window frame (panel, tabs, close button) is drawn by `draw_window_frame`.
        if self.skills.tab == 0 {
            self.draw_srd_page();
            return;
        }
        let r = self.skills_rect();
        let m = input::mouse_pos();
        // The slots, the DC and attack bonus, the prepared count.
        let (max, left) = (self.slot_max(who), self.slots_left(who));
        let mut head = String::new();
        if self.spellcasting(who).is_some() {
            let slots: Vec<String> = (0..9).filter(|k| max[*k] > 0).map(|k| format!("{}: {}/{}", k + 1, left[k], max[k])).collect();
            let casters = self.casting_classes(who);
            if casters.len() > 1 {
                // (Several casting classes: each its DC and attack bonus by its ability, its prepared spells.)
                let by_class = self.prepared_by_class(who);
                let parts: Vec<String> = casters
                    .iter()
                    .map(|(c, sc, l)| {
                        let (dc, attack) = self.class_spell_numbers(who, sc.ability);
                        let mut part = format!("{} {} {dc} {attack:+}", crate::lang::tr(&c.name), crate::lang::tr_ui("DC"));
                        let pm = self.class_prepare_max(who, c, sc, *l);
                        if pm > 0 {
                            let n = by_class.iter().find(|x| x.0 == c.id).map_or(0, |x| x.1.len());
                            part += &format!(" {} {n}/{pm}", crate::lang::tr_ui("prepared"));
                        }
                        part
                    })
                    .collect();
                head = format!("{} {}   {}", crate::lang::tr_ui("Slots"), if slots.is_empty() { "-".into() } else { slots.join("  ") }, parts.join("   "));
            } else {
                head = format!("{} {}   {} {}  {:+}", crate::lang::tr_ui("Slots"), if slots.is_empty() { "-".into() } else { slots.join("  ") }, crate::lang::tr_ui("DC"), self.spell_dc(who), self.spell_attack_bonus(who));
                let pm = self.prepare_max(who);
                if pm > 0 {
                    // (The always prepared ones don't count against the class's number.)
                    let always = self.always_prepared(who);
                    let chosen = self.prepared_of(who).iter().filter(|s| !always.contains(s)).count();
                    head += &format!("   {} {chosen}/{pm}", crate::lang::tr_ui("prepared"));
                }
            }
            if let Some(c) = self.concentration_of(who) {
                let name = self.project.db.spell(c.split('@').next().unwrap_or("")).map_or(String::new(), |d| crate::lang::tr(&d.name));
                head += &format!("   {}: {name}", crate::lang::tr_ui("Concentration"));
            }
        }
        // (A party member's spells, 0.44: its name first.)
        if who != Who::HERO {
            head = format!("{}   {head}", self.who_name(who));
        }
        super::text::draw_plain(&head, r.x + PAD, r.y + 32.0, super::text::fit_size(&head, 19.0, r.w - 2.0 * PAD, 13.0), skin::dim());
        let help = "{key:up}/{key:down}: select   {key:left}/{key:right}: slot   {key:confirm}: cast   P: prepare   {key:spells} / {key:cancel}: close";
        super::hints::draw_hint_in(help, r.x + PAD, skin::hint_baseline(r.y + r.h), 16.0, r.w - 2.0 * PAD, skin::disabled());
        draw_line(r.x + LIST_W + 8.0, r.y + LIST_TOP, r.x + LIST_W + 8.0, r.y + r.h - 40.0, 1.0, skin::line(0.4));

        let rows = self.skill_rows();
        let sel = self.skills.sel[1].min(rows.len().saturating_sub(1));
        if rows.is_empty() {
            let t = if self.spellcasting(who).is_some() { "No spells yet: your level-ups choose them." } else { "Your class casts no spells." };
            draw_text(t, r.x + PAD, r.y + LIST_TOP + 26.0, 20.0, skin::dim());
            return;
        }
        let prepared = self.prepared_of(who);
        // (Several preparing classes: the class each is prepared for.)
        let by_class = if self.casting_classes(who).len() > 1 { self.prepared_by_class(who) } else { Vec::new() };
        let castable: Vec<String> = self.cast_options(who).into_iter().map(|o| o.0).collect();
        let (first, _) = self.list_window(1, rows.len());
        for (i, id) in rows.iter().enumerate().skip(first) {
            let rr = row_rect(r, i - first);
            if rr.y + rr.h > r.y + r.h - 44.0 {
                break;
            }
            let on = i == sel;
            if on {
                if !skin::cursor(rr, Color::new(0.85, 0.7, 0.3, 0.22)) {
                    draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 2.0, skin::highlight());
                }
            } else if rr.contains(m) {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, Color::new(1.0, 1.0, 1.0, 0.08));
            }
            let Some(d) = self.project.db.spell(id) else { continue };
            // (A feat's or a species' spell: its uses, cast without a slot.)
            let act = self.trait_spell(who, id);
            let ready = castable.contains(id) || act.as_ref().is_some_and(|a| self.trait_spell_refusal(who, a).is_none());
            let col = if ready { skin::normal() } else { skin::disabled() };
            self.assets.draw_icon_in(&d.icon, Rect::new(rr.x + 4.0, rr.y + 4.0, 28.0, 28.0), Color::new(1.0, 1.0, 1.0, if ready { 1.0 } else { 0.4 }));
            super::text::draw_plain(&crate::lang::tr(&d.name), rr.x + 38.0, rr.y + 17.0, 19.0, col);
            let mut sub = if d.level == 0 { crate::lang::tr_ui("Cantrip").into_owned() } else { format!("{} {}", crate::lang::tr_ui("Level"), d.level) };
            if prepared.contains(id) {
                sub += &format!("  -  {}", crate::lang::tr_ui("prepared"));
                if let Some(c) = by_class.iter().find(|x| x.1.contains(id)).and_then(|x| self.project.db.class(&x.0)) {
                    sub += &format!(" ({})", crate::lang::tr(&c.name));
                }
            }
            if let Some((left, max)) = act.filter(|a| !a.resource.is_empty()).and_then(|a| self.uses(who, &a.resource)) {
                sub += &format!("  -  {left}/{max}");
            }
            if d.ritual {
                sub += &format!("  -  {}", crate::lang::tr_ui_in("R (ritual)", "R"));
            }
            if d.concentration {
                sub += &format!("  -  {}", crate::lang::tr_ui_in("C (concentration)", "C"));
            }
            draw_text(&sub, rr.x + 38.0, rr.y + 32.0, 14.0, skin::disabled());
        }

        // Details.
        let x = r.x + LIST_W + 26.0;
        let w = r.x + r.w - PAD - x;
        let mut y = r.y + LIST_TOP + 24.0;
        let id = &rows[sel];
        let Some(d) = self.project.db.spell(id) else { return };
        super::text::draw_plain(&crate::lang::tr(&d.name), x, y, 28.0, skin::highlight());
        y += 26.0;
        let school = crate::lang::tr_ui(&d.school);
        let level = if d.level == 0 { format!("{school} {}", crate::lang::tr_ui("cantrip")) } else { format!("{} {}, {school}", crate::lang::tr_ui("Level"), d.level) };
        let mut info = vec![level, crate::lang::tr_ui(&d.casting.label()).into_owned(), crate::lang::tr_ui(&d.range.label()).into_owned()];
        if let Some(a) = d.area {
            info.push(a.label());
        }
        // (Components and duration are the game's own texts, translated as content.)
        if !d.components.is_empty() {
            info.push(crate::lang::tr(&d.components));
        }
        if !d.duration.is_empty() {
            info.push(crate::lang::tr(&d.duration));
        }
        // (Both lines wrap: a long duration or a spell of many parts is wider than the page.)
        for line in super::text::wrap(&info.join("  -  "), 17.0, w) {
            super::text::draw_plain(&line, x, y, 17.0, skin::dim());
            y += 22.0;
        }
        // (What isn't a spell of its class: the feat's or the species' ability counts.)
        let act = self.trait_spell(who, id).filter(|_| !castable.contains(id));
        if let Some(crate::classes::ActEffect::Spell { ability, .. }) = act.as_ref().map(|a| &a.effect) {
            self.resolving.ability.set(*ability);
        }
        let summary = self.spell_summary(who, d, if act.is_some() { d.level } else { self.skills.slot.max(d.level) });
        self.resolving.ability.set(None);
        if !summary.is_empty() {
            let lines = super::text::wrap(&summary, 17.0, w);
            let n = lines.len();
            for (i, line) in lines.into_iter().enumerate() {
                super::text::draw_plain(&line, x, y, 17.0, skin::text(skin::Text::Dim, Color::new(0.85, 0.8, 0.6, 1.0)));
                if i + 1 < n {
                    y += 22.0;
                }
            }
            y += 6.0;
        }
        // The description below, down to the button: a longer one scrolls.
        let bottom = Self::button_rect(r).y - 10.0;
        let text = self.world.expand_text(&crate::lang::tr(&d.description));
        self.windows.scrolls.text("spell", id, Rect::new(x, y, w, bottom - y), x, y + 22.0, bottom, w, &text, 18.0, 22.0, skin::normal());
        let b = Self::button_rect(r);
        let refused = act.as_ref().map(|a| self.trait_spell_refusal(who, a));
        let ready = castable.contains(id) || refused == Some(None);
        if !skin::button_picture(b, ready && b.contains(m)) {
            draw_rectangle(b.x, b.y, b.w, b.h, if ready { Color::new(0.4, 0.5, 0.9, 0.35) } else { Color::new(1.0, 1.0, 1.0, 0.06) });
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.5, if ready { Color::new(0.6, 0.7, 1.0, 1.0) } else { skin::disabled() });
        }
        let slot = if d.level == 0 { 0 } else { (self.skills.slot >= d.level).then_some(self.skills.slot).or_else(|| self.lowest_slot(who, d.level)).unwrap_or(d.level) };
        let label = if let Some(refused) = refused {
            crate::lang::tr_ui(refused.unwrap_or("Cast")).into_owned()
        } else if !ready {
            crate::lang::tr_ui(self.cast_refusal(who, id, "Not prepared")).into_owned()
        } else if slot >= 1 {
            format!("{}  ({} {slot})", crate::lang::tr_ui("Cast"), crate::lang::tr_ui("slot"))
        } else {
            crate::lang::tr_ui("Cast").into_owned()
        };
        // (A long refusal, "Needs a component pouch or a spellcasting focus", is made smaller to stay in its button.)
        let size = super::text::fit_size(&label, 18.0, b.w - 16.0, 12.0);
        let label = super::text::fit_plain(&label, size, b.w - 16.0);
        super::text::draw_plain(&label, b.x + 8.0, b.y + 21.0, size, if ready { skin::normal() } else { skin::disabled() });
        if self.prepare_max(who) > 0 && d.level >= 1 {
            let p = Self::prepare_rect(r);
            match self.spell_prepare_button(id) {
                Some(t) => {
                    draw_rectangle_lines(p.x, p.y, p.w, p.h, 1.5, skin::dim());
                    draw_text(t, p.x + 12.0, p.y + 21.0, 18.0, skin::normal());
                }
                None => {
                    // (A subclass's, a feat's or a species' spell: always prepared, nothing to press.)
                    let t = crate::lang::tr_ui("This spell is always prepared");
                    let size = super::text::fit_size(&t, 16.0, r.right() - PAD - p.x - 4.0, 11.0);
                    super::text::draw_plain(&t, p.x + 4.0, p.y + 21.0, size, skin::disabled());
                }
            }
        }
    }

    /// The sheet's Conditions line, an entry each: a condition's name (exhaustion with its level),
    /// a curse's ("Cursed: NAME"), else the boon's short badge. The one who acts: the hero, or a member walked alone
    /// (0.44: its own conditions, kept across maps and saves).
    pub fn sheet_conditions(&self) -> Vec<String> {
        let _in = self.put_in_place();
        // (The magical contagions whose effects show, by their names: the HUD has only their badge.)
        let sick = self.diseases_of(self.actor()).iter().filter(|d| d.sick).filter_map(|d| self.project.db.disease(&d.id));
        let sick: Vec<String> = sick.map(|d| crate::lang::tr_ui("Contagion: {}").replacen("{}", &crate::lang::tr(&d.name), 1)).collect();
        let conditions = self.who_conditions(self.actor());
        sick.into_iter()
            .chain(conditions.iter().map(|a| match a.condition {
                Some(crate::srd::Condition::Exhaustion) => format!("{} {}", crate::lang::tr_ui("Exhaustion"), a.level),
                Some(c) if c != crate::srd::Condition::Any => crate::lang::tr_ui(c.name()).into_owned(),
                // (A curse by its name; the HUD's badge stays short.)
                _ => match &a.buff {
                    Some(crate::srd::conditions::Buff::Curse { name, .. }) => crate::lang::tr_ui("Cursed: {}").replacen("{}", &self.curse_name(name), 1),
                    Some(b @ crate::srd::conditions::Buff::LessMaxHp { .. }) => Self::buff_summary(b),
                    _ => a.badge().split(' ').next().unwrap_or("").to_string(),
                },
            }))
            .collect()
    }

    /// What the Spells tab offers for spell `id` beside *Cast*: *Prepare (P)* / *Unprepare (P)*,
    /// `None` for a spell always prepared (a subclass's, a feat's, a species') or one nothing prepares.
    pub fn spell_prepare_button(&self, id: &str) -> Option<&'static str> {
        let _in = self.put_in_place();
        let who = self.actor();
        let level = self.project.db.spell(id)?.level;
        if self.prepare_max(who) == 0 || level == 0 || self.always_prepared(who).iter().any(|s| s == id) {
            return None;
        }
        Some(if self.prepared_of(who).iter().any(|s| s == id) { "Unprepare (P)" } else { "Prepare (P)" })
    }

    /// The Skills tab: the hero's ability scores with modifiers and saving throws, the 18 skills
    /// with their bonuses (proficient ones marked), the proficiency bonus and other proficiencies.
    /// The sheet's features and traits: the conditions, the class's features and feats, the
    /// race's traits (name, rules text).
    pub(super) fn sheet_features(&self) -> Vec<(String, String)> {
        use super::levelup::told;
        // (The one who acts: the hero, or a party member walked alone, 0.44.)
        let who = self.actor();
        // The class's and subclass's features at its level (and the options picked), the race's traits, the feats.
        // Its conditions first, with what they do (SRD 5.2.1, the game's own short words): the rules at the bottom.
        let mut seen = Vec::new();
        let mut v: Vec<(String, String)> = self
            .who_conditions(who)
            .iter()
            .filter_map(|a| a.condition)
            .filter(|c| *c != crate::srd::Condition::Any && !seen.contains(c) && {
                seen.push(*c);
                true
            })
            .map(|c| (crate::lang::tr_ui(c.name()).into_owned(), crate::lang::tr_ui(c.rules_text()).into_owned()))
            .collect();
        // (Every class's features: several classes, each by its own level.)
        let defs: Vec<&crate::classes::ClassDef> = self.who_classes(who).iter().filter_map(|(hc, _)| self.project.db.class(&hc.class)).collect();
        v.extend(match (defs.first(), self.who_traits(who)) {
            (Some(_), Some(t)) => t
                .features
                .iter()
                .filter_map(|id| defs.iter().find_map(|c| c.feature(id)))
                .filter(|f| f.choice.is_none() || !f.effects.is_empty() || !f.text.is_empty())
                .map(|f| {
                    // (A feature with uses shows those left: "Rage 2/3".)
                    let uses = f.effects.iter().find_map(|e| if let crate::classes::FeatureEffect::Resource { id, .. } = e { self.uses(who, id) } else { None });
                    let name = crate::lang::tr(&f.name);
                    // (Weapon Mastery: the kinds chosen first.)
                    let chosen = f.effects.iter().any(|e| matches!(e, crate::classes::FeatureEffect::WeaponMastery { .. })).then(|| self.mastery_sheet_line(who)).flatten();
                    let text = told(f.text_only, chosen.map_or_else(|| crate::lang::tr(&f.text), |l| format!("{l} {}", crate::lang::tr(&f.text))));
                    (uses.map_or(name.clone(), |(l, m)| format!("{name}  {l}/{m}")), text)
                })
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        });
        // (The race's traits it has: of the lineage picked, of the levels reached.)
        if let Some((r, choices)) = self.race_of(who) {
            v.extend(r.active_traits(&choices, self.who_class_level(who)).map(|t| (crate::lang::tr(&t.name), told(t.text_only, crate::lang::tr(&t.description)))));
        }
        // (The feats taken: the background's Origin feat, a human's, those of level-ups.)
        // (And those of class choices: a Fighting Style, a level's General feat.)
        let mut seen: Vec<String> = Vec::new();
        for f in self.who_feats(who) {
            if seen.contains(&f.id) {
                continue;
            }
            if let Some(d) = self.project.db.feat(&f.id) {
                v.push((crate::lang::tr(&d.name), told(d.text_only, crate::lang::tr(&d.description))));
            }
            seen.push(f.id);
        }
        // The magic items at work (attuned ones marked n/3), then those attuned but not worn.
        let attuned = self.attuned_of(who);
        let n = attuned.len();
        let mark = |id: &str| if attuned.iter().any(|a| a == id) { format!("  ({} {n}/{})", crate::lang::tr_ui("attuned"), crate::srd::magic_items::MAX_ATTUNED) } else { String::new() };
        let working: Vec<String> = self.magic_in_effect(who).iter().map(|d| d.id.clone()).collect();
        for id in working.iter().chain(attuned.iter().filter(|a| !working.contains(a))) {
            if let Some(d) = self.project.db.item(id) {
                v.push((format!("{}{}", crate::lang::tr(&d.name), mark(id)), crate::lang::tr(&d.description)));
            }
        }
        v
    }

    /// `who`'s bonus to check or save `what` and whether it is proficient in it: the hero's own, a party member's by its
    /// stat block (as its rolls count them, `Game::who_check`).
    fn sheet_bonus(&self, who: Who, what: &str, save: bool) -> (i64, bool) {
        let id = if save { format!("save:{what}") } else { what.to_string() };
        let Some(_) = who.npc() else {
            return (self.world.check_bonus(what, save).unwrap_or(0), self.world.is_proficient(&id));
        };
        let Some(block) = self.who_block(who) else { return (0, false) };
        let profs: std::collections::BTreeSet<String> = block.proficiencies.iter().map(|p| abilities::proficiency_id(p)).collect();
        let roller = crate::srd::check::Roller { abilities: &block.abilities, proficiencies: &profs, level: block.proficiency_level(), training: None };
        let bonus = crate::srd::Spec::parse(what, save).map_or(0, |s| s.modifier(&roller));
        (bonus, profs.contains(&abilities::proficiency_id(&id)))
    }

    /// The hero's initiative bonus: the DEX modifier, and the proficiency bonus with Alert.
    pub(super) fn hero_initiative_bonus(&self) -> i32 {
        let who = super::who::Who::HERO;
        let prof = if self.who_traits(who).is_some_and(|t| t.initiative_prof) { self.who_prof(who) } else { 0 };
        abilities::modifier(self.world.person.abilities.score(Ability::Dex)) + prof
    }

    /// The sheet's columns: (left x, middle x, right x, top y).
    fn sheet_columns(&self) -> (f32, f32, f32, f32) {
        let r = self.skills_rect();
        (r.x + PAD, r.x + 282.0, r.x + 532.0, r.y + 78.0)
    }

    /// Where feature `k` is listed (the right column, under languages and proficiencies).
    fn sheet_feature_rect(&self, k: usize) -> Rect {
        let r = self.skills_rect();
        let (_, _, x, top) = self.sheet_columns();
        Rect::new(x - 6.0, top + 238.0 + k as f32 * 22.0, r.right() - x - PAD + 6.0, 21.0)
    }

    /// The character sheet (K): who the hero is, the abilities and saving throws, AC, initiative,
    /// speed, hit points and hit dice, passive Perception, the 18 skills, languages,
    /// proficiencies, and the features and traits (the selected one's text at the bottom).
    fn draw_srd_page(&self) {
        // (The one who acts: the hero, or a party member walked alone, 0.44: its own sheet.)
        let actor = self.actor();
        let member = match actor.npc() {
            Some(uid) => self.uid_index(uid),
            None => None,
        };
        let r = self.skills_rect();
        let w = &self.world;
        let gold = skin::highlight();
        let (lx, mx, rx, top) = self.sheet_columns();
        // Who.
        let race = self.race_of(actor).map(|(r, _)| r);
        let mut who = vec![if member.is_some() { self.who_name(actor) } else { w.person.name.clone() }];
        if let Some(r) = &race {
            who.push(r.name.clone());
        }
        if let Some(b) = self.project.db.background(&w.person.background).filter(|_| member.is_none()) {
            who.push(b.name.clone());
        }
        // (Several classes: each with its level, "Fighter 3 / Wizard 2".)
        let classes = self.who_classes(actor);
        let shown: Vec<String> = classes
            .iter()
            .filter_map(|(hc, l)| {
                let c = self.project.db.class(&hc.class)?;
                let sub = c.subclass(&hc.subclass).map_or(String::new(), |s| format!(" ({})", crate::lang::tr(&s.name)));
                Some(if classes.len() > 1 { format!("{} {l}{sub}", crate::lang::tr(&c.name)) } else { format!("{}{sub}", crate::lang::tr(&c.name)) })
            })
            .collect();
        if !shown.is_empty() {
            who.push(shown.join(" / "));
        }
        // (0.42: the alignment, when the hero has one; a member's, its stat block's.)
        match member {
            None if !w.person.alignment.is_unaligned() => who.push(w.person.alignment.shown()),
            Some(i) => who.extend(self.companion_alignment(i).map(|a| a.shown())),
            None => {}
        }
        let who = who.join("  -  ");
        super::text::draw_plain(&who, r.x + PAD, r.y + 32.0, super::text::fit_size(&who, 22.0, r.w - 2.0 * PAD, 15.0), gold);
        let level = self.who_class_level(actor);
        let prof = if member.is_some() { self.who_prof(actor) } else { abilities::proficiency_bonus(level) };
        let mut line = crate::lang::tr_ui(&format!("Level {}   -   Proficiency bonus {}", level, abilities::signed(prof as i64))).into_owned();
        // (The god the hero worships, 0.42.)
        let god = if member.is_none() { self.god_shown() } else { String::new() };
        if !god.is_empty() {
            line = format!("{line}   -   {}: {god}", crate::lang::tr_ui("God"));
        }
        super::text::draw_plain(&line, r.x + PAD, r.y + 56.0, 17.0, skin::dim());
        if self.progression_on() && member.is_none() {
            let p = &self.project.config.progression;
            let xp = format!("XP {} / {}", w.hero.xp, p.xp_for_level(w.player_level() + 1));
            let tw = super::text::measure_text(&xp, None, 17, 1.0).width;
            draw_text(&xp, r.right() - PAD - tw, r.y + 56.0, 17.0, skin::dim());
        }
        super::hints::draw_hint_in("{key:up}/{key:down}: features   R: short rest   {key:next_tab}: next tab   {key:skills} / {key:cancel}: close", r.x + PAD, skin::hint_baseline(r.y + r.h), 16.0, r.w - 2.0 * PAD, skin::disabled());

        // Left: abilities with modifier and save, then the numbers of a stat block.
        let mut y = top;
        draw_text("Ability", lx, y, 15.0, skin::disabled());
        // (Smaller when a translation would reach the skills column: "Jet de sauvegarde".)
        let save_head = crate::lang::tr_ui("Saving throw");
        super::text::draw_plain(&save_head, lx + 170.0, y, super::text::fit_size(&save_head, 15.0, mx - lx - 180.0, 11.0), skin::disabled());
        let scores = if member.is_some() { self.who_abilities(actor) } else { w.person.abilities };
        for a in Ability::ALL {
            y += 28.0;
            let score = scores.score(a);
            draw_text(a.short(), lx, y, 21.0, gold);
            draw_text(format!("{score}"), lx + 50.0, y, 21.0, skin::normal());
            draw_text(format!("({})", abilities::signed(abilities::modifier(score) as i64)), lx + 84.0, y, 18.0, skin::dim());
            let (save, proficient) = self.sheet_bonus(actor, a.id(), true);
            draw_text(abilities::signed(save), lx + 178.0, y, 19.0, if proficient { gold } else { skin::dim() });
            if proficient {
                draw_circle(lx + 168.0, y - 6.0, 3.5, gold);
            }
        }
        y += 36.0;
        let hp_max = self.player_max_hp();
        let cond = crate::srd::conditions::rules(self.who_conditions(actor));
        // (The purse, when the project has coins: money isn't carried in the bag.)
        let money = if w.party.coins.is_empty() { None } else { Some(("Money", Self::format_cp(self.money_cp()))) };
        let facts = if let Some(i) = member {
            // (A party member's: its stat block's numbers, its own load; the purse is the party's.)
            let (hp, max) = self.who_hp(actor);
            let (carried, cap, _) = self.member_load(i);
            let passive = 10 + self.sheet_bonus(actor, "perception", false).0;
            let inspired = self.holds_inspiration(actor);
            vec![
                ("Armor class", self.who_ac(actor).to_string()),
                ("Initiative", abilities::signed(self.who_initiative(actor) as i64)),
                ("Speed", crate::lang::feet(self.who_speed(actor) as f32)),
                ("Hit points", hp_shown(hp, max, self.temp_hp_of(actor))),
                ("Hit dice", self.hit_dice_shown(actor)),
                ("Passive Perception", passive.to_string()),
                ("Heroic Inspiration", crate::lang::tr_ui(if inspired { "Yes" } else { "No" }).into_owned()),
                ("Carried", format!("{} / {}", crate::lang::pounds_number(carried.round()), crate::lang::pounds(cap as i64 as f32))),
            ]
        } else {
            vec![
            ("Armor class", self.armor_class().to_string()),
            ("Initiative", abilities::signed(self.hero_initiative_bonus() as i64)),
            ("Speed", crate::lang::feet((self.hero_speed_ft().saturating_sub(cond.speed_less_ft) as f32 * cond.speed).round())),
            ("Hit points", if hp_max > 0 { hp_shown(w.hero.hp.unwrap_or(hp_max), hp_max, w.hero.temp_hp) } else { "-".into() }),
            ("Hit dice", self.hit_dice_shown(actor)),
            // (Disadvantage -5, darkness 0, the fast pace -5: WorldState::passive.)
            ("Passive Perception", self.hero_passive_perception().to_string()),
            // (SRD 5.2.1: held or not; "Armed" once armed by hand.)
            ("Heroic Inspiration", crate::lang::tr_ui(if !w.hero.inspiration { "No" } else if self.settings.keep_inspiration && w.hero.inspiration_armed { "Armed" } else { "Yes" }).into_owned()),
            ]
        };
        // What the hero carries (pounds / capacity), and today's food and water when they count.
        let load = member.is_none().then(|| ("Carried", format!("{} / {}", crate::lang::pounds_number(self.moves.carried.round()), crate::lang::pounds(self.hero_capacity() as i64 as f32))));
        // (A party member's own, 0.44.)
        let survival = member.and_then(|i| self.member_save_index(self.loaded.entities[i].uid)).map_or(&w.hero.survival, |k| &w.party.members[k].sheet.survival);
        let fed = self.project.config.rules.food_water.then(|| ("Food / water today", format!("{} / {}", crate::lang::number(survival.food, 1), crate::lang::number(survival.water, 1))));
        let loaded = match member {
            Some(i) => self.member_load(i).2 != crate::srd::survival::Load::Light,
            None => self.moves.load != crate::srd::survival::Load::Light,
        };
        for (label, value) in facts.into_iter().chain(money).chain(load).chain(fed) {
            draw_text(label, lx, y, 17.0, skin::dim());
            let vw = super::text::measure_text(&value, None, 19, 1.0).width;
            let warn = (label == "Carried" && loaded) || (label == "Food / water today" && survival.unfed > 0.0);
            draw_text(&value, mx - 24.0 - vw, y, 19.0, if warn { skin::highlight() } else { skin::normal() });
            y += 23.0;
        }
        // The conditions (exhaustion with its level) and what goes on every round.
        y += 6.0;
        draw_text("Conditions", lx, y, 15.0, skin::disabled());
        let names = self.sheet_conditions();
        let text = if names.is_empty() { crate::lang::tr_ui_in("None (conditions)", "None") } else { names.join(", ") };
        for l in super::text::wrap(&text, 16.0, mx - lx - 24.0).into_iter().take(2) {
            y += 19.0;
            super::text::draw_plain(&l, lx, y, 16.0, if names.is_empty() { skin::dim() } else { skin::highlight() });
        }

        // Middle: the 18 skills, the bonus, the ability and the name (a dot = proficient).
        draw_line(mx - 12.0, top - 10.0, mx - 12.0, r.bottom() - 132.0, 1.0, skin::line(0.4));
        let step = ((r.bottom() - 140.0 - top) / SKILLS.len() as f32).clamp(18.0, 24.0);
        for (i, (id, name, a)) in SKILLS.iter().enumerate() {
            let cy = top + 4.0 + i as f32 * step;
            let (bonus, proficient) = self.sheet_bonus(actor, id, false);
            if proficient {
                draw_circle(mx + 4.0, cy - 6.0, 3.0, gold);
            }
            draw_text(abilities::signed(bonus), mx + 12.0, cy, 17.0, if proficient { gold } else { skin::dim() });
            draw_text(a.short(), mx + 46.0, cy, 13.0, skin::disabled());
            draw_text(name, mx + 82.0, cy, 17.0, skin::normal());
        }

        // Right: languages, proficiencies (tools, weapons, armor), features and traits.
        draw_line(rx - 12.0, top - 10.0, rx - 12.0, r.bottom() - 132.0, 1.0, skin::line(0.4));
        let cw = r.right() - rx - PAD;
        let block = member.and(self.who_block(actor));
        let langs: Vec<String> = match &block {
            Some(b) => b.languages.split(',').map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
            None => w.person.languages.iter().map(|id| crate::backgrounds::language_label(id)).collect(),
        };
        draw_text("Languages", rx, top, 15.0, skin::disabled());
        let mut yy = top + 20.0;
        for l in super::text::wrap(&if langs.is_empty() { "-".to_string() } else { langs.join(", ") }, 16.0, cw).into_iter().take(3) {
            super::text::draw_plain(&l, rx, yy, 16.0, skin::normal());
            yy += 18.0;
        }
        let own: Vec<String> = match &block {
            Some(b) => b.proficiencies.iter().map(|p| abilities::proficiency_id(p)).collect(),
            None => w.person.proficiencies.iter().cloned().collect(),
        };
        let profs: Vec<String> = own.iter().filter(|p| abilities::skill(p).is_none() && !p.starts_with("save:")).map(|p| crate::lang::tr_ui(&abilities::proficiency_name(p)).into_owned()).collect();
        draw_text("Proficiencies", rx, top + 84.0, 15.0, skin::disabled());
        let mut yy = top + 104.0;
        for l in super::text::wrap(&if profs.is_empty() { "-".to_string() } else { profs.join(", ") }, 15.0, cw).into_iter().take(6) {
            super::text::draw_plain(&l, rx, yy, 15.0, skin::normal());
            yy += 17.0;
        }
        draw_text("Features and traits", rx, top + 226.0, 15.0, skin::disabled());
        let features = self.sheet_features();
        let sel = self.skills.sel[0].min(features.len().saturating_sub(1));
        let bottom = r.bottom() - 132.0;
        // (A long list scrolls with the selection.)
        let (first, _) = self.list_window(0, features.len());
        for (k, (name, _)) in features.iter().enumerate().skip(first) {
            let fr = self.sheet_feature_rect(k - first);
            if fr.bottom() > bottom {
                break;
            }
            if k == sel && !skin::cursor(fr, Color::new(0.85, 0.7, 0.3, 0.22)) {
                draw_rectangle_lines(fr.x, fr.y, fr.w, fr.h, 1.5, gold);
            }
            super::text::draw_plain(name, fr.x + 6.0, fr.y + 16.0, 17.0, if k == sel { gold } else { skin::normal() });
        }
        // The selected feature's rules at the bottom.
        draw_line(r.x + PAD, bottom + 6.0, r.right() - PAD, bottom + 6.0, 1.0, skin::line(0.4));
        if let Some(b) = self.mastery_button() {
            let hot = b.contains(input::mouse_pos());
            if !skin::button_picture(b, hot) {
                draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot, Color::new(0.12, 0.12, 0.18, 0.92)));
                draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.5, skin::dim());
            }
            draw_text("Weapon mastery (M)", b.x + 12.0, b.y + 19.0, 17.0, skin::normal());
        }
        if let Some((name, text)) = features.get(sel) {
            super::text::draw_plain(name, r.x + PAD, bottom + 28.0, 18.0, gold);
            // Up to four lines of it, clear of the help line (a skin's thick frame leaves three); a
            // longer one scrolls.
            let first = bottom + 48.0;
            let last = (first + 3.0 * 17.0).min(skin::hint_baseline(r.y + r.h) - 18.0);
            let panel = Rect::new(r.x + PAD, bottom + 10.0, r.w - 2.0 * PAD, last + 6.0 - (bottom + 10.0));
            self.windows.scrolls.text("feature", name, panel, r.x + PAD, first, last, r.w - 2.0 * PAD, text, 15.0, 17.0, skin::dim());
        }
    }

    /// The names of the character sheet's features and traits (for tests).
    pub fn sheet_feature_names(&self) -> Vec<String> {
        let _in = self.put_in_place();
        self.sheet_features().into_iter().map(|(name, _)| name).collect()
    }

    /// What the character sheet says of its feature, trait or feat of that name (for tests).
    pub fn sheet_feature_text(&self, name: &str) -> Option<String> {
        let _in = self.put_in_place();
        self.sheet_features().into_iter().find_map(|(n, text)| (n == name).then_some(text))
    }

    /// `spellbook=` in `skills={…}`: whose the Spells tab is (the actor: `player` or a member's name), the spells it
    /// lists and its slots left, `lin[magic-missile,shield]1:1/2` (0.44).
    fn spellbook_status(&self) -> String {
        let who = self.actor();
        let (max, left) = (self.slot_max(who), self.slots_left(who));
        let slots: Vec<String> = (0..9).filter(|k| max[*k] > 0).map(|k| format!("{}:{}/{}", k + 1, left[k], max[k])).collect();
        format!("{}[{}]{}", self.who_key(who), self.spellbook_rows().join(","), slots.join(","))
    }

    /// For automated play-throughs.
    pub fn skills_status(&self) -> String {
        let _in = self.put_in_place();
        // (The character window's Sheet / Spells selections: `listsel=feature:K/ROWS,spell:K/ROWS`.)
        format!(
            "spells={:?} {} spellbook={} light={} aiming={:?} listsel=feature:{}/{},spell:{}/{}",
            self.world.hero.spells,
            self.spells_status(),
            self.spellbook_status(),
            self.skills.light.is_some(),
            self.skills.aiming.as_ref().map(|a| a.script.clone()),
            self.skills.sel[0],
            self.sheet_features().len(),
            self.skills.sel[1],
            self.spellbook_rows().len()
        )
    }
}
