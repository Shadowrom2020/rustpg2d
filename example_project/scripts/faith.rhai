// The village's faith (since 0.42): Brother Ansel, the chapel's priest, serves Brookwen the River
// Daughter, and her shrine stands beside the altar. The gods are the project's own (defs/gods.ron,
// the Ember Court); the hero's alignment and god come from the character creator.

// Brother Ansel's talk of faith: a word on how the hero's alignment sits with Brookwen's. His
// question comes after it in his trigger: one Choice whose second and third answers have
// conditions (Alignment is good, Alignment is evil), so a good hero and an evil one get different
// answers and a hero of no alignment neither; ansel_answer reads the answer's own number.
fn ansel_talk() {
    say("Brother Ansel", "Brookwen's water runs past every door in Emberbrook, {speaker}, and past this chapel's too.");
    let hers = god_alignment("brookwen");
    let theirs = god();
    if theirs != "" && theirs != "brookwen" && god_alignment(theirs) != hers {
        say("Brother Ansel", "You pray to another god, and yours walks another road than Brookwen's. Still, the river carries everyone who comes to it.");
    } else if alignment_is("evil") {
        say("Brother Ansel", "There is a cold in you, {speaker}. Brookwen's water runs for all, but it does not wash away what you carry.");
    } else if alignment_is("chaotic") {
        say("Brother Ansel", "You are a spring flood, I think. Brookwen likes a river that keeps to its banks.");
    } else if alignment_is(hers) {
        say("Brother Ansel", "Brookwen's own mercy is in you. I saw it as you came in.");
    }
}

// The answer to "What brings you to the chapel?": 0 Brookwen, 1 helping Emberbrook (a good hero's),
// 2 the offering box (an evil hero's), 3 a fallen companion (shown only when one has fallen), 4 farewell.
fn ansel_answer() {
    let ask = get_var("ansel_ask");
    if ask == 0 {
        say("Brother Ansel", "Brookwen is the River Daughter of the Ember Court: she runs with our brook down to the sea and carries the weary home. We leave her a pebble at every crossing, and the ones we bury we leave to her. Her followers find her shrine kind to them.");
        // (Only the hero takes a god: a party member who talks has none and is not asked.)
        if god() == "" && speaker() == "player" {
            choice("Take Brookwen as your god?", ["I will follow the river.", "Not today."], "ansel_vow");
            then_call("ansel_vow_answer");
        }
    } else if ask == 1 {
        say("Brother Ansel", "Then help the people of Emberbrook where you find them in need, and do not ask who they are. Brookwen sees a kindness done on the road.");
    } else if ask == 2 {
        say("Brother Ansel", "Coins for the poor, and nothing for you. Brookwen carries the weary home, not what was taken from them.");
    } else if ask == 3 {
        raise_fallen("Brother Ansel");
    }
}

fn ansel_vow_answer() {
    if get_var("ansel_vow") != 0 {
        return;
    }
    set_god("brookwen");
    say("Brother Ansel", "Then the river is with you. Lay your hand on her shrine when you are weary.");
}

// Brookwen's shrine: once a day it blesses her followers (hit points and Heroic Inspiration).
// Its triggers test *Worships Brookwen*: the others get brookwen_shrine_cold.
fn brookwen_shrine() {
    if get_var("brookwen_blessed") == day() + 1 {
        say("The water in the shrine is still. Brookwen has blessed you today already.");
        return;
    }
    set_var("brookwen_blessed", day() + 1);
    set_state("self", "glowing");
    play_sound("chime");
    // (Only what is missing is healed, so a hero at full health sees no "+20 HP".)
    let missing = player_max_hp() - player_hp();
    give_heroic_inspiration();
    if missing > 0 {
        heal(if missing < 20 { missing } else { 20 });
        say("Cool water wells up at the shrine's foot and runs through you. Brookwen blesses her own: you feel inspired.");
    } else {
        say("Cool water wells up at the shrine's foot and runs over your hands. Brookwen blesses her own: you feel inspired.");
    }
}

fn brookwen_shrine_cold() {
    say("The shrine stays dry under your hand. Its water answers Brookwen's followers.");
}

// The temples' service (since 0.44): the priests raise a fallen companion for a fee, if the party
// brings the body. Both of the example's priests (Brother Ansel in the village chapel, Sister
// Nerys in Brindle Cove's Temple of the Tide Mother) call raise_fallen with their own name; the
// answer to its question is read in raise_fallen_answer, which the choice calls once it is given.
// The body must be carried by someone of the party or lie on the priest's map (has_body); without
// one only the mightiest magic could help. The fee is in copper pieces (money() counts so).
fn raise_fee() {
    60000 // 600 gp
}

// A member's name as it is said: the names scripts use are as the character is placed (often in lower case).
fn said_name(name) {
    if name.len() == 0 { return name; }
    name.sub_string(0, 1).to_upper() + name.sub_string(1)
}

// Whether a companion of the player's has fallen: the condition of the offer in the priests' talk.
fn has_fallen() {
    dead_members().len() > 0
}

// The priest offers the service: names the fee and asks whom (a choice over the fallen, and "Not now").
fn raise_fallen(priest) {
    let fallen = dead_members();
    if fallen.len() == 0 {
        say(priest, "No one of your company lies in the dark, {speaker}. May it stay so.");
        return;
    }
    set_text("raise_priest", priest);
    set_text("raise_fee", format_money(raise_fee()));
    let options = [];
    for name in fallen {
        options.push(said_name(name));
    }
    options.push("Not now.");
    if fallen.len() == 1 {
        set_text("raise_name", said_name(fallen[0]));
        choice("I can call {raise_name} back from the dark, if you bring me the body. The offering is {raise_fee}. Shall I?", ["Yes, please.", "Not now."], "raise_pick");
    } else {
        choice("I can call one of your fallen back from the dark, if you bring me the body. The offering is {raise_fee}. Whom shall I raise?", options, "raise_pick");
    }
    then_call("raise_fallen_answer");
}

fn raise_fallen_answer() {
    let fallen = dead_members();
    let pick = get_var("raise_pick");
    // With one fallen the question was yes or no, so the answer 0 is that one; "Not now" is the number after the names.
    if pick < 0 || pick >= fallen.len() {
        return;
    }
    let name = fallen[pick];
    let priest = get_text("raise_priest");
    set_text("raise_name", said_name(name));
    if !has_body(name) {
        say(priest, "Without {raise_name}'s body I can do nothing. Bring it to me, carried or laid here, and the prayer will hold. Only the mightiest magic could reach one whose body is lost.");
        return;
    }
    if money() < raise_fee() {
        say(priest, "The offering is {raise_fee}, and you do not have it with you. Come back when you do: {raise_name} will wait, and the body with you.");
        return;
    }
    take_money(raise_fee());
    set_text("raise_who", name);
    fade_out(1.0);
    play_sound("bell");
    play_sound("magic_heal");
    say(priest, "I call you back from the dark, {raise_name}. Come home along the water.");
    // (revive acts when the script has run: the rite is spoken first, and the member is back after it.)
    then_call("raise_fallen_done");
}

fn raise_fallen_done() {
    revive(get_text("raise_who"), 0);
    fade_in(1.0);
    say(get_text("raise_priest"), "It is done. {raise_name} breathes again. Go gently with {raise_name}, {speaker}: death was close.");
}

// Sister Nerys, priestess of the Tide Mother in Brindle Cove's temple: her talk of the goddess, and
// the same raising service as Brother Ansel's (raise_fallen), offered only when a companion has fallen.
// The answers: 0 the Tide Mother, 1 the temple, 2 a fallen companion, 3 farewell.
fn nerys_talk() {
    say("Sister Nerys", "The tide brings and the tide takes, traveller. Welcome to the Tide Mother's house.");
    choice_shown("What do you wish of the temple?", ["Tell me of the Tide Mother.", "Tell me of this temple.", "A companion of mine has fallen.", "Farewell."], [true, true, has_fallen(), true], "nerys_ask");
    then_call("nerys_answer");
}

fn nerys_answer() {
    let ask = get_var("nerys_ask");
    if ask == 0 {
        say("Sister Nerys", "She is the sea and the tide, the mother of every sailor and of every sailor's widow. We give her a coin at the water's edge before a voyage, and a prayer when the ship comes home. Those the sea takes, she keeps; those she gives back, we thank her for.");
    } else if ask == 1 {
        say("Sister Nerys", "The temple is older than the wall around the harbour. The sailors' offerings keep its lamps lit, and the sea sings in the basins when the tide is high. You are welcome to sit in a pew; no one is turned away.");
    } else if ask == 2 {
        raise_fallen("Sister Nerys");
    }
}
