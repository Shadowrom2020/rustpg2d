// The example's party (0.44): twelve ready-made characters, one per class (`party_barbarian` ... `party_wizard`),
// each placed once in a tavern: six in the Copper Kettle (Emberbrook), six in the Drowned Anchor (Brindle Cove).
// *Settings > Hero & party > Building the party* offers them on the step *Your party*; one the player doesn't pick
// stands where it is placed and is asked to come along by talking to it.
//
// Every placed one calls the same three functions from its triggers (talk: *Interact*, `party_joined`: *Joined the
// party*, `party_left`: *Left the party*) and finds its own lines by the name it is placed under (`self_name()`).
// To copy for your own party members: put their lines in `party_voice`, their spells in `party_spells`, and give the
// placed character the same three triggers.
//
// Leaving is the part to change if you like: `party_left` lets the member pick one of the game's two taverns at
// random, say which and `wait_at` a free spawn point there (`wait_1` ... `wait_8` of that tavern's map; free = no
// entry of `waiting_members()` has that map and spawn). A party member the player made on the step *Your party*
// has no events of its own: the hooks `party_leave` and `waiting_talk` (*Scripts & plugins*) do the same for it.

// "urzha" -> "Urzha" (the placed name is written in lower case, the dialog shows it with a capital).
fn party_cap(s) {
    s.sub_string(0, 1).to_upper() + s.sub_string(1)
}

// What each of them says, by the name they are placed under. `hello`: asked to come along; `full`: the party has
// no room; `joined`: just joined; `chat`: talked to in the party; `bye`: sent away.
fn party_voice(who) {
    switch who {
        "urzha" => #{
            hello: text("Sitting still makes my axe itch. If you are heading for trouble, I am coming."),
            full: text("I would come, but your company is full. Send someone home and ask me again."),
            joined: text("Good. Point me at the first thing that needs hitting."),
            chat: text("Say where we are going, and I will stand in front of it."),
            bye: text("Fine. Send for me when you need something broken."),
        },
        "corwin" => #{
            hello: text("A song for the road, {player}? I do better with an audience, and better still with friends."),
            full: text("Tempting, but your company is full already. I will keep the tavern warm until there is room."),
            joined: text("Wonderful! Mind the verses, and the dagger will mind itself."),
            chat: text("Keep walking, I am composing. The goblin ballad needs a better last line."),
            bye: text("A pity, but every tale needs a pause. Come and find me when you want the next verse."),
        },
        "edda" => #{
            hello: text("Brookwen watches over travellers. If you want her blessing and my mace on the road, say so."),
            full: text("Your company is full, child. Make room for me and I will walk beside you."),
            joined: text("Brookwen guide us. I will see to the hurt, and you see to the road."),
            chat: text("Mind your footing and drink clean water. The River Daughter likes a careful traveller."),
            bye: text("As you wish. The river runs on, and so do I."),
        },
        "linden" => #{
            hello: text("The woods are restless these days. I would sooner see it myself than hear about it, if you will have me."),
            full: text("I see you have all the company you can carry. Ask me again when the road has thinned."),
            joined: text("Then let us walk softly, and let the forest say what it knows."),
            chat: text("Listen. The birds went quiet a while ago. That is worth remembering."),
            bye: text("The woods will keep, and so will I. Find me when you need a quieter pair of eyes."),
        },
        "gunnar" => #{
            hello: text("Twenty years of marching, and an empty tavern still feels wrong. Where are we going?"),
            full: text("Your ranks are full, so I hold here. Make a gap and I will fill it."),
            joined: text("Shields up and eyes open. I will take the front."),
            chat: text("Keep the line tight and the packs light. That is all the advice I have."),
            bye: text("Understood. I will keep my sword oiled until you send for me."),
        },
        "suri" => #{
            hello: text("I walk because the road teaches more than the cloister. You may walk beside me."),
            full: text("Your party is full. Walk on, and the road will bring us round again."),
            joined: text("Thank you. I will be quiet when you need quiet, and quick when you need quick."),
            chat: text("Breathe. Whatever is ahead, it comes one step at a time."),
            bye: text("Be well. I will sit with my tea until we meet again."),
        },
        "aldric" => #{
            hello: text("I swore an oath to stand between the weak and the dark. If your road leads there, I walk it with you."),
            full: text("My oath would have me come, but your company is full. Make room, and I am yours."),
            joined: text("My sword and my word are yours. Let us be worthy of the road."),
            chat: text("A steady heart, a clear conscience and a sharp blade. We need nothing more."),
            bye: text("Then I wait. My oath does not end with a parting."),
        },
        "tess" => #{
            hello: text("There are tracks on the north road I do not like. If you go that way, you will want a bow beside you."),
            full: text("You have a full company. Let me know when there is room."),
            joined: text("Good. Stay behind me when I raise a hand."),
            chat: text("Fresh prints, an hour old. Whatever made them is not in a hurry."),
            bye: text("All right. I will be keeping an eye on a door somewhere."),
        },
        "milo" => #{
            hello: text("Locks, pockets, rooftops, whatever you need. I am cheap, and I only take from people who deserve it."),
            full: text("Ha, you have more friends than I have lock picks. Ask me when somebody leaves."),
            joined: text("Smart choice. Keep your purse close, though. Force of habit."),
            chat: text("Shh, I am looking at that lock. It is looking back at me."),
            bye: text("Right. I will be in a corner of some tavern, minding my own business and nobody else's."),
        },
        "zara" => #{
            hello: text("Something in my blood is itching for a fight. Take me along and I will light the way."),
            full: text("I would burn for a place in your company, but it is full. Another time."),
            joined: text("Stand back a little. Anything that comes near us will learn why people fear me."),
            chat: text("Do not worry about the sparks. Mostly I mean them."),
            bye: text("Fine, fine. Do not get yourselves killed without me."),
        },
        "morrow" => #{
            hello: text("I am not good company. But I am useful, and what I serve is patient. Take me with you, if you dare."),
            full: text("Your company is full. Someone will have to leave, and my patron is patient."),
            joined: text("Then the bargain holds. Do not ask what I whisper at night."),
            chat: text("Something is listening. Do not look. It prefers it when you do not look."),
            bye: text("I understand. I will wait where it is quiet, and so will it."),
        },
        "fenwick" => #{
            hello: text("I have read of seven kinds of danger on this road, and met two. Would you fancy making it three together?"),
            full: text("Your company is full, and I will not squeeze in. Come back when there is a gap, and a chair."),
            joined: text("Splendid! I will take notes. Mostly on what to avoid."),
            chat: text("Interesting. I believe I have forgotten something, but it will keep. Onward!"),
            bye: text("Quite understood. I will be re-reading my notes, preferably near a fire."),
        },
        _ => #{
            hello: text("Shall I come along?"),
            full: text("Your company is full."),
            joined: text("Lead on."),
            chat: text("Ready when you are."),
            bye: text("Very well."),
        },
    }
}

// The spells a member of a casting class knows when it joins (the definition's picks keep the level-1 choices; known
// spells are taught here, `teach_spell` learns only what the class's list has): [cantrips, spells].
fn party_spells(who) {
    switch who {
        "corwin" => [["vicious-mockery", "dancing-lights"], ["healing-word", "cure-wounds", "thunderwave", "faerie-fire"]],
        "edda" => [["sacred-flame", "guidance", "spare-the-dying"], []],
        "linden" => [["guidance", "produce-flame"], []],
        "zara" => [["fire-bolt", "ray-of-frost", "shocking-grasp", "light"], ["magic-missile", "shield"]],
        "morrow" => [["eldritch-blast", "chill-touch"], ["hex", "hellish-rebuke"]],
        "fenwick" => [["fire-bolt", "light", "ray-of-frost"], ["magic-missile", "shield", "mage-armor", "sleep", "detect-magic", "burning-hands"]],
        _ => [[], []],
    }
}

// Talked to (*Interact*): in the party, one may be sent to wait at a tavern; not in it, one may be asked along (the
// party's size sets how many fit).
fn party_talk() {
    let who = self_name();
    let v = party_voice(who);
    let name = party_cap(who);
    set_text("party_with", who);
    set_text("party_who", name);
    if is_companion(who) {
        say(name, v.chat);
        choice("Send {party_who} to wait at a tavern?", ["Yes, wait for us", "No, stay with us"], "party_ans");
        then_call("party_send_away");
    } else if party_full() {
        say(name, v.full);
    } else {
        say(name, v.hello);
        choice("Ask {party_who} to come along?", ["Come with us", "Not now"], "party_ans");
        then_call("party_take_along");
    }
}

// The answer of the choices above (also for a member the player made, from the hook `waiting_talk`).
fn party_take_along() {
    if get_var("party_ans") == 0 {
        join_party(get_text("party_with"));
    }
}

fn party_send_away() {
    if get_var("party_ans") == 0 {
        leave_party(get_text("party_with"));
    }
}

// *Joined the party*: a short line, and the spells of a caster.
fn party_joined() {
    let who = self_name();
    let v = party_voice(who);
    let spells = party_spells(who);
    for s in spells[0] {
        teach_spell(who, s);
    }
    for s in spells[1] {
        teach_spell(who, s);
    }
    say(party_cap(who), v.joined);
}

// The first of a tavern's spawn points `wait_1` ... `wait_8` that nobody waits at.
fn party_free_spawn(map) {
    let taken = [];
    for w in waiting_members() {
        if w.map == map {
            taken.push(w.at);
        }
    }
    for n in 1..=8 {
        let slot = "wait_" + n;
        if !taken.contains(slot) {
            return slot;
        }
    }
    "wait_1"
}

// *Left the party*: one of the two taverns, picked at random, said aloud, and a free place there to wait at.
fn party_left() {
    let who = self_name();
    let name = party_cap(who);
    say(name, party_voice(who).bye);
    if random(2) == 0 {
        say(name, "You will find me at the Copper Kettle in Emberbrook.");
        wait_at("self", "tavern", party_free_spawn("tavern"));
    } else {
        say(name, "You will find me at the Drowned Anchor in Brindle Cove.");
        wait_at("self", "dock_tavern", party_free_spawn("dock_tavern"));
    }
}

// The hook `party_leave`: the same for a member the player made (it has no events of its own).
fn party_leave_own(m) {
    if !m.own {
        return;
    }
    if random(2) == 0 {
        say(m.name, "I will wait for you at the Copper Kettle in Emberbrook, {player}.");
        wait_at(m.name, "tavern", party_free_spawn("tavern"));
    } else {
        say(m.name, "I will wait for you at the Drowned Anchor in Brindle Cove, {player}.");
        wait_at(m.name, "dock_tavern", party_free_spawn("dock_tavern"));
    }
}

// The hook `waiting_talk`: a member the player made, talked to where it waits, asks for a word of its own before
// it comes along again (`cancel` keeps the engine's own question away).
fn party_waiting_own(m) {
    if m.own {
        m.cancel = true;
        set_text("party_with", m.name);
        set_text("party_who", m.name);
        if party_full() {
            say(m.name, "Your company is full, {player}. Send someone away, and I will come.");
        } else {
            say(m.name, "There you are, {player}. I was starting to wonder.");
            choice("Ask {party_who} to come along?", ["Come with us", "Not now"], "party_ans");
            then_call("party_take_along");
        }
    }
    m
}
