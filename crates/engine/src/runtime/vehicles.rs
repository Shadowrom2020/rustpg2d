//! Vehicles in play (0.38, `vehicles.rs`): the ways the travel screen (`travel.rs`) offers from the
//! place the party is at — on foot, a vehicle of the party's lying there, passage or a hired mount
//! sold there — each with the route its kind can travel, its hours and its cost; paying for one
//! (the fare, or with the rules' upkeep the vehicle's days); the vehicles given, taken and bought
//! (a shop's ware: `shop_ui.rs`), each lying where the party left it and moving with the journeys
//! made with it; and the upkeep of the vehicles that wait, settled at each day's end.
//!
//! What happens when the party can't pay: a journey is refused before it starts (the travel
//! screen says what it costs); a waiting vehicle's unpaid days are owed (a toast says so, the
//! travel screen shows the debt) and paid with its next journey, which is refused until they can be.

use super::Game;
use crate::vehicles::{JourneyVehicle, OwnedVehicle, VehicleDef, FOOT, LAND, RIVER, SEA};
use crate::worldmaps::{Route, WorldMapDef, WorldPlace};

/// A way to travel from the place the party is at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// The party walks.
    Foot,
    /// A vehicle of the party's lying here (its definition).
    Owned(String),
    /// Passage sold here, or a vehicle hired out (its definition).
    Passage(String),
}

impl Way {
    /// How status lines and autoplay name it: `foot`, `own:boat`, `passage:ship`.
    pub fn id(&self) -> String {
        match self {
            Way::Foot => FOOT.into(),
            Way::Owned(v) => format!("own:{v}"),
            Way::Passage(v) => format!("passage:{v}"),
        }
    }

    pub fn vehicle(&self) -> Option<&str> {
        match self {
            Way::Foot => None,
            Way::Owned(v) | Way::Passage(v) => Some(v),
        }
    }
}

/// A way there: the route it takes, the hours, what it costs, and why it can't be taken (`refused`).
#[derive(Clone, Debug)]
pub(super) struct WayThere {
    pub way: Way,
    pub route: Route,
    /// The clock's hours of the journey with it.
    pub hours: f32,
    /// What it costs in copper pieces (the fare, or the upkeep owed and for the journey's days).
    pub cost: u32,
    /// The items it uses up (the upkeep's).
    pub items: Vec<(String, u32)>,
    /// A hired mount (the screen's word), else passage.
    pub hire: bool,
    pub refused: Option<String>,
}

/// The days of upkeep a journey of `hours` costs (a day begun counts).
fn days_of(hours: f32) -> u32 {
    ((hours / 24.0).ceil() as u32).max(1)
}

/// A kind as players read it ("by ship"): the given kinds in words, the creator's own as named.
fn kind_words(kind: &str) -> String {
    match kind {
        FOOT => crate::lang::tr_ui("on foot").into_owned(),
        LAND => crate::lang::tr_ui("mounted").into_owned(),
        RIVER => crate::lang::tr_ui("by boat").into_owned(),
        SEA => crate::lang::tr_ui("by ship").into_owned(),
        other => crate::lang::tr(other),
    }
}

impl Game {
    /// What a vehicle can't carry: too many in the party, too heavy a load.
    fn vehicle_refusal(&self, v: &VehicleDef) -> Option<String> {
        let party = 1 + self.world.party.members.len() as u32;
        if v.seats > 0 && party > v.seats {
            return Some(crate::lang::tr_ui("Too many for {}.").replacen("{}", &v.name, 1));
        }
        if v.load > 0.0 && self.carried_weight() > v.load {
            return Some(crate::lang::tr_ui("Too heavy a load for {}.").replacen("{}", &v.name, 1));
        }
        None
    }

    /// Whether the party can pay `cp` and `items` (the purse, the bag).
    fn can_pay(&self, cp: u32, items: &[(String, u32)]) -> bool {
        self.money_cp() >= cp && items.iter().all(|(i, n)| self.world.item_count(i) >= *n)
    }

    /// Pays `cp` and `items`; false (nothing taken) when the party can't.
    fn pay(&mut self, cp: u32, items: &[(String, u32)]) -> bool {
        if !self.can_pay(cp, items) || !self.pay_cp(cp) {
            return false;
        }
        for (i, n) in items {
            self.world.take_item(i, *n);
        }
        true
    }

    /// The upkeep of `days` days of `v` (with `owed` days owed before): (cp, items). Nothing while
    /// the rules don't count upkeep.
    fn upkeep_of(&self, v: &VehicleDef, days: u32) -> (u32, Vec<(String, u32)>) {
        if !self.project.config.rules.upkeep || v.upkeep.is_empty() {
            return (0, Vec::new());
        }
        let items = v.upkeep.items.iter().filter(|s| !s.item.is_empty() && s.count > 0).map(|s| (s.item.clone(), s.count * days)).collect();
        (v.upkeep.money * days, items)
    }

    /// What the cost of a way reads: `2 sp`, `2 sp, 2 rations`.
    pub(super) fn cost_text(&self, cp: u32, items: &[(String, u32)]) -> String {
        let mut parts = Vec::new();
        if cp > 0 {
            parts.push(Self::format_cp(cp));
        }
        parts.extend(items.iter().map(|(i, n)| format!("{n} {}", self.item_name(i))));
        parts.join(", ")
    }

    /// The ways from place `at` of world map `w` to `to`: on foot, each vehicle of the party's
    /// lying at `at`, each passage sold there — each with the first route between the places its
    /// kind can travel (ways without one are left out), the hours it takes and what it costs.
    pub(super) fn ways_there(&self, w: &WorldMapDef, at: &str, to: &str) -> Vec<WayThere> {
        let db = &self.project.db;
        let mut out = Vec::new();
        let needs = |r: &Route| self.route_refusal(r);
        if let Some(r) = w.route_for(at, to, FOOT) {
            out.push(WayThere { way: Way::Foot, route: r.clone(), hours: r.hours(), cost: 0, items: Vec::new(), hire: false, refused: needs(r) });
        }
        let mut seen = Vec::new();
        for o in self.world.vehicles_at(&w.id, at) {
            // (Two of a kind lying here go as one.)
            if seen.contains(&o.vehicle) {
                continue;
            }
            seen.push(o.vehicle.clone());
            let Some(v) = db.vehicle(&o.vehicle) else { continue };
            let Some(r) = w.route_for(at, to, &v.kind) else { continue };
            let hours = v.hours(r.hours());
            let (cost, items) = self.upkeep_of(v, o.owed + days_of(hours));
            let refused = needs(r).or_else(|| self.vehicle_refusal(v)).or_else(|| {
                (!self.can_pay(cost, &items)).then(|| crate::lang::tr_ui("Upkeep: {}. You can't pay it.").replacen("{}", &self.cost_text(cost, &items), 1))
            });
            out.push(WayThere { way: Way::Owned(o.vehicle.clone()), route: r.clone(), hours, cost, items, hire: false, refused });
        }
        for p in w.place(at).map(|p| p.passage.as_slice()).unwrap_or_default() {
            let Some(v) = db.vehicle(&p.vehicle) else { continue };
            let Some((r, hours, cost)) = p.way(w, v, at, to) else { continue };
            let refused = needs(r).or_else(|| self.vehicle_refusal(v)).or_else(|| (self.money_cp() < cost).then(|| crate::lang::tr_ui("The fare is {}: you can't pay it.").replacen("{}", &Self::format_cp(cost), 1)));
            out.push(WayThere { way: Way::Passage(p.vehicle.clone()), route: r.clone(), hours, cost, items: Vec::new(), hire: p.hire, refused });
        }
        out
    }

    /// Why no way leads from `at` to `to` although routes do: the kinds those routes take ("Only
    /// by ship.").
    pub(super) fn no_way_text(&self, w: &WorldMapDef, at: &str, to: &str) -> String {
        let mut kinds: Vec<String> = Vec::new();
        for r in w.routes_between(at, to) {
            for k in r.kinds() {
                if !kinds.contains(&k) && k != LAND {
                    kinds.push(k);
                }
            }
        }
        let words: Vec<String> = kinds.iter().map(|k| kind_words(k)).collect();
        crate::lang::tr_ui("Only {}: you have no way to go there.").replacen("{}", &words.join(" / "), 1)
    }

    /// The name of a way as the travel screen says it: "On foot", "Your river boat", "Passage:
    /// The Gull", "Hire: Riding horse".
    pub(super) fn way_name(&self, w: &WayThere) -> String {
        let name = |id: &str| self.project.db.vehicle(id).map_or(id.to_string(), |v| v.name.clone());
        match &w.way {
            Way::Foot => crate::lang::tr_ui("On foot").into_owned(),
            Way::Owned(v) => crate::lang::tr_ui("Yours: {}").replacen("{}", &name(v), 1),
            Way::Passage(v) if w.hire => crate::lang::tr_ui("Hire: {}").replacen("{}", &name(v), 1),
            Way::Passage(v) => crate::lang::tr_ui("Passage: {}").replacen("{}", &name(v), 1),
        }
    }

    /// Pays for way `w` (the fare; an owned vehicle's upkeep, its debt cleared): the vehicle the
    /// journey is made with (`Some(None)` on foot). `None` when the party can't pay.
    pub(super) fn pay_way(&mut self, w: &WayThere, world: &str, at: &str) -> Option<Option<JourneyVehicle>> {
        let Some(vehicle) = w.way.vehicle().map(str::to_string) else { return Some(None) };
        if !self.pay(w.cost, &w.items) {
            return None;
        }
        let owned = matches!(w.way, Way::Owned(_));
        if owned {
            if let Some(o) = self.world.travel.vehicles.iter_mut().find(|o| o.vehicle == vehicle && o.world == world && o.place == at) {
                o.owed = 0;
            }
            self.world.travel.upkeep_paid = self.world.travel.upkeep_paid.saturating_add(w.cost);
        }
        if w.cost > 0 || !w.items.is_empty() {
            self.ui.toast(crate::lang::tr_ui("Paid {}").replacen("{}", &self.cost_text(w.cost, &w.items), 1));
        }
        Some(Some(JourneyVehicle { vehicle, owned, paid: w.cost }))
    }

    /// The vehicle definition the journey under way is made with.
    pub(super) fn journey_vehicle_def(&self) -> Option<&VehicleDef> {
        let id = &self.world.travel.journey.as_ref()?.vehicle.as_ref()?.vehicle;
        self.project.db.vehicle(id)
    }

    /// The journey ended (or turned back to its start): the party's vehicle it was made with lies
    /// at its end now.
    pub(super) fn vehicle_arrived(&mut self, j: &crate::worldmaps::Journey) {
        let Some(v) = j.vehicle.as_ref().filter(|v| v.owned) else { return };
        let o = self.world.travel.vehicles.iter().position(|o| o.vehicle == v.vehicle && o.world == j.world && o.place == j.from).or_else(|| self.world.travel.vehicles.iter().position(|o| o.vehicle == v.vehicle));
        if let Some(k) = o {
            let o = &mut self.world.travel.vehicles[k];
            (o.world, o.place) = (j.world.clone(), j.to.clone());
        }
    }

    /// Where the party is on a world map: its place, else the place of the first world map whose
    /// map this is (("", "") for none).
    fn party_place(&self) -> (String, String) {
        if let Some(WorldPlace { world, place }) = &self.world.travel.place {
            return (world.clone(), place.clone());
        }
        let map = &self.loaded.map.name;
        self.project.db.world_maps.iter().find_map(|w| w.place_on_map(map).map(|p| (w.id.clone(), p.id.clone()))).unwrap_or_default()
    }

    /// A vehicle bought or given here: the party's, lying where the party is.
    pub(super) fn give_vehicle_here(&mut self, vehicle: &str) {
        let (world, place) = self.party_place();
        self.world.give_vehicle(vehicle, &world, &place);
    }

    /// *Give vehicle*: the party gets `vehicle`, at `place` of `world` (both empty: where the party
    /// is; a place alone: on the world map the party is on).
    pub(super) fn give_vehicle_action(&mut self, vehicle: &str, world: &str, place: &str) {
        let Some(name) = self.project.db.vehicle(vehicle).map(|v| v.name.clone()) else {
            crate::say!(Events, "Give vehicle: there is no vehicle '{vehicle}'");
            return;
        };
        let (here_world, here_place) = self.party_place();
        let (w, p) = match (world.is_empty(), place.is_empty()) {
            (true, true) => (here_world, here_place),
            (true, false) => (here_world, place.to_string()),
            _ => (world.to_string(), if place.is_empty() { here_place } else { place.to_string() }),
        };
        if !w.is_empty() && self.project.db.world_map(&w).is_none_or(|m| m.place(&p).is_none()) {
            crate::say!(Events, "Give vehicle: world map '{w}' has no place '{p}': {vehicle} lies nowhere until the party is on a world map");
        }
        self.world.give_vehicle(vehicle, &w, &p);
        self.audio.play(&self.project.config.sfx.pickup);
        self.ui.toast(crate::lang::tr_ui("Got {}").replacen("{}", &name, 1));
    }

    /// *Take vehicle*: the party loses `vehicle` (the one lying where it is, else the first).
    pub(super) fn take_vehicle_action(&mut self, vehicle: &str) {
        let (world, place) = self.party_place();
        if !self.world.take_vehicle(vehicle, &world, &place) {
            crate::say!(Events, "Take vehicle: the party has no '{vehicle}'");
        }
    }

    /// Vehicles given "where the party is" while it was on no world map lie at the first place it
    /// reaches on one.
    pub(super) fn place_unplaced_vehicles(&mut self) {
        let Some(WorldPlace { world, place }) = self.world.travel.place.clone() else { return };
        for o in self.world.travel.vehicles.iter_mut().filter(|o| o.world.is_empty()) {
            (o.world, o.place) = (world.clone(), place.clone());
        }
    }

    /// Whether `o` is the vehicle the journey under way is made with (its upkeep is paid for it).
    fn travelling(&self, o: &OwnedVehicle) -> bool {
        self.world.travel.journey.as_ref().is_some_and(|j| j.vehicle.as_ref().is_some_and(|v| v.owned && v.vehicle == o.vehicle) && j.world == o.world && j.from == o.place)
    }

    /// Once a frame (and on the road): at the end of each day that passed, the vehicles that wait
    /// cost their upkeep (those whose definition says so, while the rules count upkeep); a day the
    /// party can't pay is owed.
    pub(super) fn update_upkeep(&mut self) {
        let today = self.world.clock.day;
        if !self.project.config.rules.upkeep || self.on_title() {
            self.world.travel.upkeep_day = Some(today);
            return;
        }
        let Some(mut day) = self.world.travel.upkeep_day else {
            self.world.travel.upkeep_day = Some(today);
            return;
        };
        while day < today {
            day += 1;
            for k in 0..self.world.travel.vehicles.len() {
                let o = self.world.travel.vehicles[k].clone();
                let Some(v) = self.project.db.vehicle(&o.vehicle).filter(|v| v.upkeep.waiting).cloned() else { continue };
                if self.travelling(&o) {
                    continue;
                }
                let (cp, items) = self.upkeep_of(&v, 1);
                if cp == 0 && items.is_empty() {
                    continue;
                }
                if self.pay(cp, &items) {
                    self.world.travel.upkeep_paid = self.world.travel.upkeep_paid.saturating_add(cp);
                } else {
                    self.world.travel.vehicles[k].owed += 1;
                    let place = self.project.db.world_map(&o.world).and_then(|w| w.place(&o.place)).map_or(o.place.clone(), |p| p.name.clone());
                    self.ui.toast(crate::lang::tr_ui("Upkeep unpaid: {} at {} (owed)").replacen("{}", &v.name, 1).replacen("{}", &place, 1));
                }
            }
        }
        self.world.travel.upkeep_day = Some(today);
    }

    /// `vehicles=`: `-`, or the vehicles owned and where they lie: `boat@region/harbour,ship@region/isle:owed=2`.
    pub(super) fn vehicles_status(&self) -> String {
        if self.world.travel.vehicles.is_empty() {
            return "-".into();
        }
        let list: Vec<String> = self.world.travel.vehicles.iter().map(|o| format!("{}@{}/{}{}", o.vehicle, if o.world.is_empty() { "-" } else { &o.world }, if o.place.is_empty() { "-" } else { &o.place }, if o.owed > 0 { format!(":owed={}", o.owed) } else { String::new() })).collect();
        list.join(",")
    }

    /// `upkeep=`: `off`, or `on,paid=CP` (what the party paid for its vehicles' upkeep so far).
    pub(super) fn upkeep_status(&self) -> String {
        if self.project.config.rules.upkeep {
            format!("on,paid={}", self.world.travel.upkeep_paid)
        } else {
            "off".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_begun_day_of_upkeep_counts() {
        assert_eq!((days_of(0.0), days_of(3.0), days_of(24.0), days_of(25.0)), (1, 1, 1, 2));
        assert_eq!(Way::Passage("ship".into()).id(), "passage:ship");
        assert_eq!(Way::Owned("boat".into()).vehicle(), Some("boat"));
        assert_eq!(Way::Foot.vehicle(), None);
    }
}
