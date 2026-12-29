//! Characters use what they carry: a healing item when their health is critical, a cure when
//! they have a condition or ongoing damage, a buff (healing over time, invisibility) in a fight. Companions (items the player
//! gave them) and any other character with items, enemies included. Ranged companions also
//! shoot ammunition from their bag when the player gave them the bow. What an item does comes
//! from its *on use* actions, run with the character as "self" (`healing::redirect_heals`);
//! dialog lines of the item (meant for the player) are left out.

use super::Game;
use super::Source;
use crate::srd::conditions::{ActiveCondition, ConditionSpec};
use crate::srd::Condition;
use crate::events::runner::ActionCtx;
use crate::events::{Action, GameEvent};

/// At or below this share of its HP a character's health is critical.
const CRITICAL: f32 = 0.35;
/// Seconds between two items a character uses.
const USE_COOLDOWN: f32 = 4.0;
/// An enemy hunting this close (tiles) makes a friendly character use a buff.
const BUFF_RANGE: f32 = 5.0;

/// What an item does when used (from its *on use* actions).
#[derive(Default, Debug)]
struct Uses {
    heals: i32,
    cures: Vec<Option<Condition>>,
    buffs: Vec<&'static str>,
}

/// What makes a condition good to have: healing over time, invisibility (`None` = not a buff).
fn buff_of(condition: Option<Condition>, ongoing: Option<&crate::srd::conditions::Ongoing>) -> Option<&'static str> {
    match condition {
        Some(Condition::Invisible) => Some("invisible"),
        None | Some(Condition::Any) if ongoing.is_some_and(|o| o.damage_type.is_none()) => Some("healing"),
        _ => None,
    }
}

fn spec_buff(s: &ConditionSpec) -> Option<&'static str> {
    buff_of(s.condition, s.ongoing.as_ref())
}

fn active_buff(a: &ActiveCondition) -> Option<&'static str> {
    buff_of(a.condition, a.ongoing.as_ref())
}

fn scan(actions: &[Action], u: &mut Uses) {
    crate::events::walk_actions(actions, &mut |a| match a {
        Action::Heal { amount } if *amount > 0 => u.heals += amount,
        Action::CureEffect { target, kind } if target == "player" => u.cures.push(*kind),
        Action::ApplyEffect { target, effect } if target == "player" => u.buffs.extend(spec_buff(effect)),
        _ => {}
    });
}

/// An item's action without what is meant for the player to read (dialogs, choices).
fn silent(a: Action) -> Option<Action> {
    match a {
        Action::Dialog { .. } | Action::Choice { .. } => None,
        Action::If { conditions, then, otherwise } => Some(Action::If { conditions, then: then.into_iter().filter_map(silent).collect(), otherwise: otherwise.into_iter().filter_map(silent).collect() }),
        a => Some(a),
    }
}

impl Game {
    fn item_uses(&self, item: &str) -> Uses {
        let mut u = Uses::default();
        let ev = GameEvent::UseItem { item: item.to_string() };
        if let Some(d) = self.project.db.item(item) {
            for t in d.on_use.iter().filter(|t| t.on.matches(&ev)) {
                scan(&t.actions, &mut u);
            }
        }
        u
    }

    /// Character `i` uses something it carries if that helps now (once per cooldown): health
    /// is critical when at most 35 % is left or the next hit like the last would fell it.
    pub(super) fn npc_use_items(&mut self, i: usize, dt: f32) {
        let down = self.is_down(i);
        let e = &mut self.loaded.entities[i];
        e.fighter.item_cd = (e.fighter.item_cd - dt).max(0.0);
        let e = &self.loaded.entities[i];
        if e.fighter.item_cd > 0.0 || self.bag_of(e).is_empty() || e.max_hp <= 0 || self.hp_of(e) <= 0 || down || !crate::srd::conditions::can_act(self.effects_of(e)) {
            return;
        }
        let e = &self.loaded.entities[i];
        let hurt = self.hp_of(e) < e.max_hp && ((self.hp_of(e) as f32) <= CRITICAL * e.max_hp as f32 || self.hp_of(e) <= e.fighter.last_hit);
        // The bad ones: conditions (Any stands for ongoing damage, which only "all" cures).
        let bad: Vec<Condition> = self.effects_of(e).iter().filter(|a| active_buff(a).is_none()).map(|a| a.condition.unwrap_or(Condition::Any)).collect();
        let ts = self.ts();
        // In a fight: hostile characters hunting the player; friendly ones with a hunting enemy close.
        let danger = if e.hostile { e.ai.aggro > 0.0 } else { self.loaded.entities.iter().any(|o| o.active && o.hostile && o.max_hp > 0 && o.ai.aggro > 0.0 && o.body.pos.distance(e.body.pos) <= BUFF_RANGE * ts) };
        let have: Vec<&str> = self.effects_of(e).iter().filter_map(active_buff).collect();
        let items: Vec<String> = self.bag_of(e).into_iter().map(|s| s.item.clone()).collect();
        let pick = items.into_iter().find(|item| {
            let u = self.item_uses(item);
            (hurt && u.heals > 0)
                || (!bad.is_empty() && u.cures.iter().any(|c| c.is_none_or(|k| k == Condition::Any || bad.contains(&k))))
                || (danger && !u.buffs.is_empty() && u.buffs.iter().any(|b| !have.contains(b)))
        });
        match pick {
            Some(item) => self.npc_use(i, &item),
            // Nothing needed: look again in a quarter second, not every frame (the look scans
            // the inventory and, for friendly characters, every enemy).
            None => self.loaded.entities[i].fighter.item_cd = 0.25,
        }
    }

    /// In a fight, on its turn: character `i` uses something it carries when its health is
    /// critical or a condition troubles it (the *Utilize* action, SRD 5.2.1); whether it did.
    pub(super) fn npc_drink_now(&mut self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if self.bag_of(e).is_empty() || e.max_hp <= 0 || self.hp_of(e) <= 0 {
            return false;
        }
        let hurt = self.hp_of(e) < e.max_hp && (self.hp_of(e) as f32) <= CRITICAL * e.max_hp as f32;
        let bad: Vec<Condition> = self.effects_of(e).iter().filter(|a| active_buff(a).is_none()).map(|a| a.condition.unwrap_or(Condition::Any)).collect();
        let items: Vec<String> = self.bag_of(e).into_iter().map(|s| s.item.clone()).collect();
        let pick = items.into_iter().find(|item| {
            let u = self.item_uses(item);
            (hurt && u.heals > 0) || (!bad.is_empty() && u.cures.iter().any(|c| c.is_none_or(|k| k == Condition::Any || bad.contains(&k))))
        });
        match pick {
            Some(item) => {
                self.npc_use(i, &item);
                true
            }
            None => false,
        }
    }

    /// Character `i` uses one `item` it carries: its *on use* actions run on it (without the
    /// item's dialog lines, which are written for the player).
    fn npc_use(&mut self, i: usize, item: &str) {
        let uid = self.loaded.entities[i].uid;
        let actions = self.collect(&GameEvent::UseItem { item: item.to_string() }, &Source::Item(item.to_string()));
        for (a, ActionCtx { event, .. }) in actions {
            if let Some(a) = silent(super::healing::redirect_heals(a)) {
                self.events.runner.push(&[a], &ActionCtx { owner: Some(uid), event, ..Default::default() });
            }
        }
        let consumable = self.project.db.item(item).is_some_and(|d| d.consumable);
        if consumable {
            self.bag_remove(super::who::Who::of(uid), item, 1);
        }
        self.loaded.entities[i].fighter.item_cd = USE_COOLDOWN;
        // Companions and friendly characters say what they do; enemies show it on the map.
        let who = self.entity_display_name(uid).unwrap_or_default();
        let what = self.project.db.item(item).map_or(item.to_string(), |d| d.name.clone());
        self.ui.toast(format!("{who} uses {what}."));
    }

    /// The ammunition companion `i`'s ranged weapon needs (only a weapon the player gave it:
    /// a character's own weapon needs none) and how much it carries.
    pub(super) fn companion_ammo(&self, i: usize) -> Option<(String, u32)> {
        let e = &self.loaded.entities[i];
        e.companion.as_ref()?;
        let gear = self.gear_of(e);
        let id = gear.item(crate::defs::EquipSlot::Weapon)?;
        let ammo = self.project.db.item(id)?.weapon.as_ref()?.ranged.as_ref()?.ammo.clone();
        if ammo.is_empty() {
            return None;
        }
        // (What its shots take: its ammunition slot's and its bag's that fit, 0.44.)
        let fits = |id: &str| self.project.db.ammo_fits(id, &ammo);
        let n = gear.ammo.iter().chain(self.bag_of(e)).filter(|s| fits(&s.item)).map(|s| s.count).sum();
        Some((ammo, n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srd::conditions::Ongoing;

    #[test]
    fn item_uses_from_on_use_actions() {
        let mut u = Uses::default();
        let actions = vec![
            Action::Heal { amount: 6 },
            Action::If { conditions: vec![], then: vec![Action::CureEffect { target: "player".into(), kind: Some(Condition::Poisoned) }], otherwise: vec![] },
            Action::ApplyEffect { target: "player".into(), effect: ConditionSpec { condition: None, ongoing: Some(Ongoing { dice: "2".into(), damage_type: None }), ..ConditionSpec::new(Condition::Any, 12.0) } },
            // Not for the user: a condition on someone else, a harmful one, damage.
            Action::ApplyEffect { target: "guard".into(), effect: ConditionSpec::new(Condition::Invisible, 30.0) },
            Action::ApplyEffect { target: "player".into(), effect: ConditionSpec::new(Condition::Poisoned, 5.0) },
            Action::Heal { amount: -2 },
        ];
        scan(&actions, &mut u);
        assert_eq!(u.heals, 6);
        assert_eq!(u.cures, vec![Some(Condition::Poisoned)]);
        assert_eq!(u.buffs, vec!["healing"]);
    }
}
