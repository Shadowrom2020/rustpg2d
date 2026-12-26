//! Script functions: world maps, journeys and vehicles (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // World maps (`worldmaps.rs`, the travel screen of `runtime/travel.rs`).
    engine.register_fn("open_world_map", with!(ctx, |c, w: &str| c.actions.push(Action::OpenWorldMap { world: w.into(), place: String::new(), travel_to: String::new(), by: String::new() })));
    engine.register_fn("open_world_map", with!(ctx, |c, w: &str, p: &str| c.actions.push(Action::OpenWorldMap { world: w.into(), place: p.into(), travel_to: String::new(), by: String::new() })));
    engine.register_fn("travel_to", with!(ctx, |c, w: &str, p: &str| c.actions.push(Action::OpenWorldMap { world: w.into(), place: String::new(), travel_to: p.into(), by: String::new() })));
    engine.register_fn("travel_by", with!(ctx, |c, w: &str, p: &str, v: &str| c.actions.push(Action::OpenWorldMap { world: w.into(), place: String::new(), travel_to: p.into(), by: v.into() })));
    // (The passage sold where the party is: what it costs and takes, from the world map's own numbers.)
    engine.register_fn("passage_fare", with!(ctx, |c, w: &str, p: &str| passage_here(&c, w, p).map_or(-1, |(fare, _)| fare as i64)));
    engine.register_fn("passage_hours", with!(ctx, |c, w: &str, p: &str| passage_here(&c, w, p).map_or(-1.0, |(_, hours)| hours as f64)));
    engine.register_fn("know_place", with!(ctx, |c, w: &str, p: &str| {
        if c.world_maps.iter().any(|m| m.id == w && m.place(p).is_some()) {
            c.world.know_place(w, p);
        }
    }));
    engine.register_fn("knows_place", with!(ctx, |c, w: &str, p: &str| c.world_maps.iter().find(|m| m.id == w).is_some_and(|m| c.world.knows_place(m, p))));
    engine.register_fn("world_place", with!(ctx, |c| c.world.travel.place.as_ref().map_or(String::new(), |p| p.place.clone())));
    // The journey under way (an event on the way changes it: `runtime/roadside.rs`).
    engine.register_fn("journey_to", with!(ctx, |c| c.world.travel.journey.as_ref().map_or(String::new(), |j| j.to.clone())));
    engine.register_fn("journey_delay", with!(ctx, |c, hours: Dynamic| {
        if let Some(j) = &mut c.world.travel.journey {
            j.delay_by(num(&hours));
        }
    }));
    engine.register_fn("journey_turn_back", with!(ctx, |c| {
        let c = &mut *c;
        if let Some(j) = &mut c.world.travel.journey {
            if let Some(w) = c.world_maps.iter().find(|w| w.id == j.world) {
                j.turn_back(w);
            }
        }
    }));
    // Vehicles (`vehicles.rs`): what the party owns and where each lies.
    engine.register_fn("give_vehicle", with!(ctx, |c, v: &str| c.actions.push(Action::GiveVehicle { vehicle: v.into(), world: String::new(), place: String::new() })));
    engine.register_fn("give_vehicle", with!(ctx, |c, v: &str, w: &str, p: &str| c.actions.push(Action::GiveVehicle { vehicle: v.into(), world: w.into(), place: p.into() })));
    engine.register_fn("take_vehicle", with!(ctx, |c, v: &str| c.actions.push(Action::TakeVehicle { vehicle: v.into() })));
    engine.register_fn("has_vehicle", with!(ctx, |c, v: &str| c.world.travel.vehicles.iter().any(|o| o.vehicle == v)));
    engine.register_fn("vehicles", with!(ctx, |c| c.world.travel.vehicles.iter().map(|o| Dynamic::from(o.vehicle.clone())).collect::<Array>()));
    engine.register_fn("vehicle_place", with!(ctx, |c, v: &str| c.world.travel.vehicles.iter().find(|o| o.vehicle == v).map_or(String::new(), |o| o.place.clone())));
    engine.register_fn("journey_vehicle", with!(ctx, |c| c.world.travel.journey.as_ref().and_then(|j| j.vehicle.as_ref()).map_or(String::new(), |v| v.vehicle.clone())));
    engine.register_fn("journey_detour", with!(ctx, |c, place: &str| journey_detour(&mut c, place, None)));
    engine.register_fn("journey_detour", with!(ctx, |c, place: &str, hours: Dynamic| journey_detour(&mut c, place, Some(num(&hours)))));
}
