// The example's events on the way (world map Emberbrook region): the coast road's event runs
// coast_storm halfway to Brindle Cove; the journey waits for it on the travel screen.

fn coast_storm() {
    say("Halfway down the coast road a storm comes in from the sea. Rain hammers the road, and the waves reach for it.");
    // (On the horse hired in the village: it won't face the storm.)
    if journey_vehicle() == "horse" {
        say("Your horse shies at the first thunder and won't go a step further into the wind.");
    }
    choice("What do you do?", ["Wait it out under the cliffs", "Take the trail inland"], "coast_storm");
    then_call("coast_storm_answer");
}

fn coast_storm_answer() {
    if get_var("coast_storm") == 0 {
        // Three hours under the cliffs, then on to the harbour.
        journey_delay(3);
    } else {
        // The trail inland leads into the Wilds, which the party knows from now on.
        journey_detour("wilds");
    }
}
