//! The events' actions carried out: the game as the action runner's host ([`ActionHost`]). `execute` does what comes before every
//! action and hands it to its group's file: the groups of the editor's list (`ACTION_GROUPS` in `editor-core/src/events.rs`).
//! A new action: its name in the group's line of `execute` and its arm in the group's file.

use super::*;

mod magic;
mod rules;
mod scenes;
mod state;
mod talking;
mod world;

impl ActionHost for Game {
    fn world(&mut self) -> &mut WorldState {
        &mut self.world
    }

    fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        // (A message of the action says whose event it is.)
        let _about = crate::say::about(ctx.owner.map(|uid| self.loaded.entities.iter().find(|e| e.uid == uid).map_or((uid, String::new()), RtEntity::said_as)));
        if self.on_title() && !action.plays_on_title() {
            crate::say!(Events, "{}: the title screen can't play this action; skipped", action.label());
            return Step::Continue;
        }
        self.world.speaking.name = self.answerer(ctx);
        self.world.speaking.sex = ctx.member().and_then(|uid| self.member_sex(uid));
        match action {
            Action::Dialog { .. } | Action::Choice { .. } | Action::InputNumber { .. } | Action::InputText { .. } | Action::Bark { .. }
            | Action::Emote { .. } | Action::ClearEmote { .. } | Action::Carry { .. } | Action::Mood { .. } => self.execute_talking(action, ctx),
            Action::Heal { .. } | Action::HealCharacter { .. } | Action::CallCommon { .. } | Action::StartTimer { .. } | Action::StopTimer { .. }
            | Action::SetFaction { .. } | Action::ChangeStanding { .. } | Action::Quest { .. } | Action::Parallel { .. } | Action::Autosave
            | Action::GiveXp { .. } | Action::GiveMoney { .. } | Action::TakeMoney { .. } | Action::Fall { .. } | Action::Nourish { .. }
            | Action::SetAlignment { .. } | Action::SetGod { .. } | Action::UnlockAchievement { .. } | Action::Emit { .. } | Action::RunScript { .. } => self.execute_state(action, ctx),
            Action::Teleport { .. } | Action::CompanionOrder { .. } | Action::RushTo { .. } | Action::ShopStock { .. } | Action::OpenCompanion { .. }
            | Action::SetLocked { .. } | Action::SetActive { .. } | Action::SetState { .. } | Action::Patrol { .. } | Action::Companion { .. }
            | Action::Schedule { .. } | Action::SetTime { .. } | Action::PassTime { .. } | Action::PickPocket { .. } | Action::TurnHostile { .. } | Action::SendHome { .. } | Action::UseThing { .. } | Action::PlayerLight { .. } | Action::LightAt { .. } | Action::Equip { .. }
            | Action::Unequip { .. } | Action::GiveItemTo { .. } | Action::TakeItemFrom { .. } | Action::Place { .. } | Action::SetSpawners { .. }
            | Action::DefeatEnemies | Action::SetWeather { .. } | Action::SetWind { .. } | Action::OpenWorldMap { .. }
            | Action::GiveVehicle { .. } | Action::TakeVehicle { .. } | Action::ChangeShape { .. } | Action::Lockpick { .. }
            | Action::OpenCrafting { .. } | Action::OpenShop { .. } | Action::Move { .. } | Action::Face { .. } => self.execute_world(action, ctx),
            Action::PlaySound { .. } | Action::PlayMusic { .. } | Action::PlayMusicEffect { .. } | Action::ShowPicture { .. }
            | Action::MovePicture { .. } | Action::ErasePicture { .. } | Action::Camera { .. } | Action::ScrollText { .. } | Action::MoveRoute { .. }
            | Action::TintScreen { .. } | Action::FlashScreen { .. } | Action::FadeOut { .. } | Action::FadeIn { .. } | Action::ShowImage { .. }
            | Action::HideImage | Action::Aim { .. } | Action::Fly { .. } | Action::Effect { .. } | Action::SetUiVisible { .. }
            | Action::Cutscene { .. } | Action::EndCutscene | Action::WalkTo { .. } | Action::Approach { .. } | Action::Dim { .. }
            | Action::Shake { .. } => self.execute_scenes(action, ctx),
            Action::SetSkill { .. } | Action::DamageAround { .. } | Action::DamageArea { .. } | Action::Douse { .. } | Action::HealArea { .. } | Action::ApplyEffect { .. }
            | Action::CureEffect { .. } | Action::Sleep { .. } | Action::LongRest { .. } | Action::ShortRest | Action::StartCombat
            | Action::SetClass { .. } | Action::HeroicInspiration | Action::GiveFeat { .. } | Action::LiftCurse { .. }
            | Action::ClimbOut { .. } | Action::DisarmTrap { .. } | Action::Poison { .. } | Action::ExposeDisease { .. } | Action::CureDisease { .. }
            | Action::DamageProp { .. } | Action::GroupCheck { .. } | Action::Contest { .. } => self.execute_rules(action, ctx),
            Action::TeachSpell { .. } | Action::LearnSpell { .. } | Action::CastSpell { .. } => self.execute_magic(action, ctx),
            // (The runner skips it; here for anything that executes actions on its own.)
            Action::Off { .. } => Step::Continue,
            // Handled by the runner itself.
            Action::GiveItem { .. }
            | Action::TakeItem { .. }
            | Action::SetFlag { .. }
            | Action::SetVar { .. }
            | Action::Wait { .. }
            | Action::If { .. }
            | Action::Check { .. }
            | Action::Roll { .. } => Step::Continue,
        }
    }

    fn action_begins(&mut self, action: &Action, ctx: &mut ActionCtx) {
        self.record_begins(action, ctx);
    }

    fn action_done(&mut self, _ctx: &ActionCtx, branch: Option<bool>, waits: bool) {
        self.record_done(branch, waits);
    }

    fn blocked(&mut self) -> bool {
        // (Only those that really move: a stale target of one away or inactive would hold it for ever.)
        // (Nor those on a move route the event doesn't wait for: a scene's next line is said while they walk.)
        let walking = self.player().move_target.is_some_and(|to| !self.strolls(Who::HERO, to)) || self.loaded.entities.iter().any(|e| e.walks() && e.body.move_target.is_some_and(|to| !self.strolls(e.who(), to)));
        if !walking {
            // Characters that walked up to someone turn to face them.
            self.apply_face_after();
        }
        self.screen_says(Rule::EventWaits) || !matches!(self.map_change.fade, Fade::None) || walking || self.route_waiting()
    }

    fn script_condition(&mut self, function: &str, ctx: &ActionCtx) -> bool {
        self.sync_script_player();
        self.script_event(ctx);
        self.enter_subject(ctx);
        let holds = self.scripts.condition(&mut self.world, function, ctx.owner);
        self.scripts.set_speaker(None);
        holds
    }

    fn standing(&mut self, faction: &str) -> i32 {
        Game::standing(self, faction)
    }

    fn pose(&mut self, target: &str, ctx: &ActionCtx) -> String {
        if target.eq_ignore_ascii_case("player") {
            return self.pose_name().to_string();
        }
        self.entity_index(target, ctx.owner).map_or(String::new(), |i| self.npc_pose(i).to_string())
    }

    fn prop_state(&mut self, target: &str, ctx: &ActionCtx) -> Option<String> {
        let i = self.entity_index(target, ctx.owner)?;
        let e = &self.loaded.entities[i];
        self.project.db.prop(&e.def).map(|d| d.state_name(e.state).to_string())
    }

    fn item_given(&mut self, item: &str, count: u32, lost: u32) {
        let name = self.project.db.item(item).map_or(item.to_string(), |d| d.name.clone());
        if count > 0 {
            self.audio.play(&self.project.config.sfx.pickup);
            self.ui.toast(if count > 1 { format!("Got {name} x{count}") } else { format!("Got {name}") });
        }
        if lost > 0 {
            self.say_lost(item, lost);
        }
    }

    fn give_event_item(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        // (What an item used gives: said in one line at the frame's end.)
        if !ctx.item.is_empty() {
            self.give_unpacked(ctx, item, count);
            return;
        }
        match ctx.member() {
            Some(m) => self.give_member(m, item, count),
            None => {
                let lost = self.world.give_item(item, count);
                self.item_given(item, count - lost, lost);
            }
        }
    }

    fn give_to_member(&mut self, member: u32, item: &str, count: u32) {
        self.give_member(member, item, count);
    }

    fn take_from_member(&mut self, member: u32, item: &str, count: u32) {
        self.bag_take(who::Who::of(member), item, count);
    }

    fn member_condition(&mut self, member: u32, cond: &crate::events::Cond) -> Option<bool> {
        self.member_cond(member, cond)
    }

    fn hero_has_feature(&mut self, feature: &str) -> bool {
        self.who_features(who::Who::HERO).iter().any(|f| f == feature)
    }

    fn event_check(&mut self, ctx: &ActionCtx, what: &str, save: bool, dc: i32, mode: crate::srd::Mode) -> bool {
        self.check_by_subject(ctx.subject, what, save, dc, mode)
    }
}

/// An action handed to a group whose file has no arm for it: `execute`'s lines and the files disagree (a test).
fn not_here(action: &Action) -> Step {
    crate::say!(Events, "{}: this action is carried out nowhere", action.label());
    Step::Continue
}

#[cfg(test)]
mod tests {
    /// `Action::NAME`s of `text`'s lines that begin with one (a match's arms), sorted.
    fn arms(text: &str, indent: &str) -> Vec<String> {
        let mut out: Vec<String> = text
            .lines()
            .filter(|l| l.strip_prefix(indent).is_some_and(|l| l.starts_with("Action::") || l.starts_with("| Action::")))
            .flat_map(|l| l.split("=>").next().unwrap_or("").split("Action::").skip(1).map(|n| n.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_string()).collect::<Vec<_>>())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn every_group_has_an_arm_for_what_execute_hands_it() {
        const INDENT: &str = "            ";
        let execute = include_str!("mod.rs").split("match action {").nth(1).unwrap().split("Action::Off").next().unwrap();
        let mut rest = execute;
        for (name, file) in [
            ("talking", include_str!("talking.rs")),
            ("state", include_str!("state.rs")),
            ("world", include_str!("world.rs")),
            ("scenes", include_str!("scenes.rs")),
            ("rules", include_str!("rules.rs")),
            ("magic", include_str!("magic.rs")),
        ] {
            let (group, after) = rest.split_once(&format!(" => self.execute_{name}(action, ctx),")).unwrap_or_else(|| panic!("execute's line of {name}"));
            assert!(!arms(group, INDENT).is_empty());
            assert_eq!(arms(group, INDENT), arms(file, INDENT), "what execute hands to {name}.rs and its arms");
            rest = after;
        }
    }
}
