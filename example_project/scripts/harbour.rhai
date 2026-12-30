// Brindle Cove, the example's port town (the harbour map): its captain sells the passage to Gull Isle on
// her ship's deck, the keeper of the Drowned Anchor pours at the docks.

// Captain Isolde Varr on the Grey Heron's deck: the fare from the world map (the passage sold at the
// harbour), paid or refused, then the sail set and the ship casting off for Gull Isle.
fn captain_talk() {
    let fare = passage_fare("emberbrook_region", "isle");
    if fare < 0 {
        say("Isolde", "No sailing from here today. Ask me again tomorrow.");
        return;
    }
    set_text("fare", format_money(fare));
    choice("The Grey Heron sails for Gull Isle: six hours if the wind holds, {fare} a head. Coming aboard?", ["Sail to Gull Isle", "Not today"], "captain_ask");
    then_call("captain_answer");
}

fn captain_answer() {
    if get_var("captain_ask") != 0 {
        say("Isolde", "Suit yourself. The tide won't wait, but I will.");
        return;
    }
    let fare = passage_fare("emberbrook_region", "isle");
    if money() < fare {
        say("Isolde", "{fare}, {speaker:sir|madam}, and your purse says otherwise. Come back when it's heavier.");
        return;
    }
    emit("sail_set");
    say("Isolde", "Aboard, then. Jory, let go forward! Set the sail!");
    travel_by("emberbrook_region", "isle", "ship");
}

// Back in port the sail is furled on its yard again, and a hero who worked the passage steps ashore exhausted.
// (Where the party arrives is the world map's: the place's spawn point inside the West Gate for the coast road,
// the sea lane's own arrival point at the Long Quay, the brook's at the fishers' jetty.)
fn harbour_enter() {
    emit("sail_furled");
    if flag("worked_passage") {
        set_flag("worked_passage", false);
        apply_condition("player", "exhaustion", 0);
        bark("player", "Six hours at the pump. Every bone aches.");
    }
}

// Gull Isle: the Grey Heron rides at anchor off the south beach, and her boat is the way between them. The boat
// lies where the hero is (two placed boats, one shown): on the sand, or alongside the ship.
fn row_to_ship() {
    fade_out(0.6);
    set_active("rowboat_shore", false);
    set_active("rowboat_ship", true);
    teleport("gull_isle", "on_deck");
    fade_in(0.6);
}

fn row_ashore() {
    fade_out(0.6);
    set_active("rowboat_ship", false);
    set_active("rowboat_shore", true);
    teleport("gull_isle", "arrive");
    fade_in(0.6);
}

// The captain on her deck off Gull Isle: the passage home (the world map's fare, as in port), the boat back to
// the beach, or nothing yet.
fn captain_isle_talk() {
    let fare = passage_fare("emberbrook_region", "harbour");
    if fare < 0 {
        say("Isolde", "No wind to speak of. Ask me again tomorrow.");
        return;
    }
    set_text("fare", format_money(fare));
    choice("Seen enough of the gulls? The Heron sails home to Brindle Cove on your word: six hours, {fare} a head.", ["Sail to Brindle Cove", "Row me ashore", "Not yet"], "captain_ask");
    then_call("captain_isle_answer");
}

fn captain_isle_answer() {
    let ask = get_var("captain_ask");
    if ask == 1 {
        say("Isolde", "Jory will pull you in. Mind the surf.");
        row_ashore();
        return;
    }
    if ask != 0 {
        say("Isolde", "She rides easy here. Take your time.");
        return;
    }
    let fare = passage_fare("emberbrook_region", "harbour");
    if money() < fare {
        // no fare: the passage can be worked off instead
        choice("{fare}, {speaker:sir|madam}, and your purse says otherwise. I'll not leave you to the gulls: work your passage. Six hours at the pump and the ropes, and you'll feel every one of them.", ["Work the passage", "Not yet"], "captain_work");
        then_call("captain_work_answer");
        return;
    }
    // the next landing on the isle starts on the beach again, the boat drawn up there
    set_active("rowboat_ship", false);
    set_active("rowboat_shore", true);
    say("Isolde", "Hands to the windlass! Weigh anchor, we're for home.");
    travel_by("emberbrook_region", "harbour", "ship");
}

// The passage home worked off: the captain writes the fare into her book (given, and paid at once by the
// journey, so the voyage is the same one with its hours and its encounters), and the hero steps onto the quay
// with one level of exhaustion (a long rest takes it off).
fn captain_work_answer() {
    if get_var("captain_work") != 0 {
        say("Isolde", "She rides easy here. Take your time.");
        return;
    }
    set_active("rowboat_ship", false);
    set_active("rowboat_shore", true);
    say("Isolde", "Jory, find our new hand a bucket. Weigh anchor!");
    let fare = passage_fare("emberbrook_region", "harbour");
    give_money(fare - money());
    set_flag("worked_passage", true);
    travel_by("emberbrook_region", "harbour", "ship");
}

// Hask behind the Drowned Anchor's bar: an ale, a rumour, or nothing; and a word in Thieves' Cant for whoever knows it (a
// rogue's class feature: the hero's, or that of the party member who talks to him).
fn hask_talk() {
    // (A voice from afar, the Message spell's: he pours nothing through the air.)
    if near(player_x(), player_y(), 3.5).filter(|c| c.id == "tavern_keeper").len() == 0 {
        say("Hask", "I hear you. Can't pour a mug through the air, though. Come to the bar.");
        return;
    }
    set_text("ale_price", format_money(3));
    if has_feature("thieves-cant") {
        choice("What'll it be?", ["A mug of ale ({ale_price})", "Heard anything?", "Nothing", "Tap the bar twice, then once (Thieves' Cant)"], "hask_ask");
    } else {
        choice("What'll it be?", ["A mug of ale ({ale_price})", "Heard anything?", "Nothing"], "hask_ask");
    }
    then_call("hask_answer");
}

fn hask_answer() {
    let ask = get_var("hask_ask");
    if ask == 0 {
        if take_money(3) {
            give_item("ale", 1);
            say("Hask", "Drink it before the fog does.");
        } else {
            say("Hask", "No coin, no ale. That's the only law down here.");
        }
    } else if ask == 1 {
        let n = (day() % 3);
        if n == 0 {
            say("Hask", "The Heron's captain lost a man overboard off Gull Isle last spring. Says it was the drink. Says.");
        } else if n == 1 {
            say("Hask", "Council barred the Hill Gate a month back. Nobody says why, which means everybody knows.");
        } else {
            say("Hask", "Old woman on Gull Isle reads the gulls. Half the quay won't sail without asking her.");
        }
    } else if ask == 3 {
        say("Hask", "Didn't know you were kin. Then hear it in our tongue: the Council bars the Hill Gate so nobody asks what comes in over the sea wall on moonless nights.");
    }
}

// The cog's hatch down to the hold (its trigger on `ship_deck`): shut while a fight is on (leaving the battle map
// with foes still standing would end the journey there), the hero's bark saying so. Once the deck is clear the hold
// is open: the journey waits.
fn cog_hatch_shut() {
    in_combat()
}
