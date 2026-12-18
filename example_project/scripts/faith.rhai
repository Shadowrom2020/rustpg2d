// The village's faith (since 0.42): Brother Ansel, the chapel's priest, serves Brookwen the River
// Daughter, and her shrine stands beside the altar. The gods are the project's own (defs/gods.ron,
// the Ember Court); the hero's alignment and god come from the character creator.

// Brother Ansel's talk of faith: a word on how the hero's alignment sits with Brookwen's. His
// question comes after it in his trigger: one Choice whose second and third answers have
// conditions (Alignment is good, Alignment is evil), so a good hero and an evil one get different
// answers and a hero of no alignment neither; ansel_answer reads the answer's own number.
fn ansel_talk() {
    say("Brother Ansel", "Brookwen's water runs past every door in Emberbrook, {player}, and past this chapel's too.");
    let hers = god_alignment("brookwen");
    let theirs = god();
    if theirs != "" && theirs != "brookwen" && god_alignment(theirs) != hers {
        say("Brother Ansel", "You pray to another god, and yours walks another road than Brookwen's. Still, the river carries everyone who comes to it.");
    } else if alignment_is("evil") {
        say("Brother Ansel", "There is a cold in you, {player}. Brookwen's water runs for all, but it does not wash away what you carry.");
    } else if alignment_is("chaotic") {
        say("Brother Ansel", "You are a spring flood, I think. Brookwen likes a river that keeps to its banks.");
    } else if alignment_is(hers) {
        say("Brother Ansel", "Brookwen's own mercy is in you. I saw it as you came in.");
    }
}

// The answer to "What brings you to the chapel?": 0 Brookwen, 1 helping Emberbrook (a good hero's),
// 2 the offering box (an evil hero's), 3 farewell.
fn ansel_answer() {
    let ask = get_var("ansel_ask");
    if ask == 0 {
        say("Brother Ansel", "Brookwen is the River Daughter of the Ember Court: she runs with our brook down to the sea and carries the weary home. We leave her a pebble at every crossing, and the ones we bury we leave to her. Her followers find her shrine kind to them.");
        if god() == "" {
            choice("Take Brookwen as your god?", ["I will follow the river.", "Not today."], "ansel_vow");
            then_call("ansel_vow_answer");
        }
    } else if ask == 1 {
        say("Brother Ansel", "Then help the people of Emberbrook where you find them in need, and do not ask who they are. Brookwen sees a kindness done on the road.");
    } else if ask == 2 {
        say("Brother Ansel", "Coins for the poor, and nothing for you. Brookwen carries the weary home, not what was taken from them.");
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
