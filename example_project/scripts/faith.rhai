// The chapel's faith (since 0.42): Brother Halden, a priest of Solenna the Hearthkeeper, and
// Solenna's shrine beside the altar. The gods are the project's own (defs/gods.ron, the Ember
// Court); the hero's alignment and god come from the character creator.

// Brother Halden: a greeting and a word on how the hero's alignment sits with Solenna's. His
// question comes after it in his trigger: one Choice whose second and third answers have
// conditions (Alignment is good, Alignment is evil), so a good hero and an evil one get different
// answers and a hero of no alignment neither; halden_answer reads the answer's own number.
fn halden_talk() {
    say("Brother Halden", "Welcome to Solenna's chapel, {player}. Her hearth is warm for every traveller.");
    let hers = god_alignment("solenna");
    let theirs = god();
    if theirs != "" && theirs != "solenna" && god_alignment(theirs) != hers {
        say("Brother Halden", "You pray at another hearth than mine, and your god walks another road than Solenna's. Still, sit and be warm.");
    } else if alignment_is("evil") {
        say("Brother Halden", "There is a cold in you, {player}. Solenna's fire burns for all, but it does not love what you carry.");
    } else if alignment_is("chaotic") {
        say("Brother Halden", "You are a loose spark, I think. Solenna keeps her fire in the hearth, not in the thatch.");
    } else if alignment_is(hers) {
        say("Brother Halden", "Solenna's own light is in you. I saw it as you came in.");
    }
}

// The answer to "What brings you to the chapel?": 0 Solenna, 1 helping Emberbrook (a good hero's),
// 2 the offering box (an evil hero's), 3 farewell.
fn halden_answer() {
    let ask = get_var("halden_ask");
    if ask == 0 {
        say("Brother Halden", "Solenna is the Hearthkeeper of the Ember Court: she keeps the fire that cooks the bread and the light that guards the door. Her followers find her shrine kind to them.");
        if god() == "" {
            choice("Take Solenna as your god?", ["I will keep her hearth.", "Not today."], "halden_vow");
            then_call("halden_vow_answer");
        }
    } else if ask == 1 {
        say("Brother Halden", "Then help the people of Emberbrook where you find them in need. Solenna sees a kindness done in her light.");
    } else if ask == 2 {
        say("Brother Halden", "Bread for the poor, and nothing for you. Solenna counts what is taken from her hearth.");
    }
}

fn halden_vow_answer() {
    if get_var("halden_vow") != 0 {
        return;
    }
    set_god("solenna");
    say("Brother Halden", "Then her hearth is yours. Lay your hand on her shrine when you are weary.");
}

// Solenna's shrine: once a day it blesses her followers (hit points and Heroic Inspiration).
// Its triggers test *Worships Solenna*: the others get solenna_shrine_cold.
fn solenna_shrine() {
    if get_var("solenna_blessed") == day() + 1 {
        say("The shrine's fire is low. Solenna has blessed you today already.");
        return;
    }
    set_var("solenna_blessed", day() + 1);
    set_state("self", "glowing");
    play_sound("chime");
    heal(20);
    give_heroic_inspiration();
    say("Warmth rolls out of the shrine and through you. Solenna blesses her own: you feel inspired.");
}

fn solenna_shrine_cold() {
    say("The shrine stays cold under your hand. Its fire answers Solenna's followers.");
}
