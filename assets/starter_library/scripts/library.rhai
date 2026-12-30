// Script functions that came with assets from the asset library or asset packages
// (spells, triggers). Edit them like any other script.

// The baker's apple pies, baked at dawn.
fn restock_baking() {
    restock_from_activity(SELF, "apple_pie", 4, 10);
}

// The fisher's catch of the day before (he fishes at dawn and in the afternoon).
fn restock_catch() {
    restock_from_activity(SELF, "trout", 5, 12);
}

fn restock_from_activity(owner, item, per_day, max) {
    let key = "stocked_day_" + owner + "_" + item;
    let days = day() - get_var(key);
    if days > 0 {
        let add = days * per_day;
        let room = max - stock_of("self", item);
        if add > room {
            add = room;
        }
        if add > 0 {
            add_stock("self", item, add);
        }
        set_var(key, day());
    }
}

// The signpost being used (its index in signposts()), -1 if none.
fn signpost_here() {
    signpost_index(self_name())
}

fn signpost_hours(a, b) {
    let h = a.hours - b.hours;
    if h < 0 { h = -h; }
    if h < 1 { h = 1; }
    h
}

fn signpost_menu() {
    let list = signposts();
    let here = signpost_here();
    if here < 0 {
        say(text("Signpost"), "The arrows point down the roads.");
        return;
    }
    let me = list[here];
    set_flag("signpost_found_" + me.id, true);
    let h = hour();
    if h >= 21.0 || h < 5.0 {
        say(me.name, "It is too dark to travel the roads. Wait for the morning.");
        return;
    }
    let options = [];
    let n = 0;
    for i in 0..list.len() {
        if i != here && flag("signpost_found_" + list[i].id) {
            let there = list[i];
            let hours = signpost_hours(me, there);
            let label = there.name;
            label += " (";
            label += hours;
            label += " h)";
            options.push(label);
            set_var("signpost_option_" + n, i);
            n += 1;
        }
    }
    if n == 0 {
        say(me.name, "Other signposts you find on your way will show up here.");
        return;
    }
    options.push(text("Stay here"));
    set_var("signpost_from", here);
    set_var("signpost_options", n);
    choice("Where to?", options, "signpost_pick");
    then_call("signpost_travel");
}

fn signpost_travel() {
    let k = get_var("signpost_pick");
    if k >= get_var("signpost_options") {
        return;
    }
    let list = signposts();
    let from = list[get_var("signpost_from")];
    let to = list[get_var("signpost_option_" + k)];
    let hours = signpost_hours(from, to);
    if hour() + hours >= 24.0 {
        say(from.name, "You wouldn't get there before midnight. Better rest first.");
        return;
    }
    pass_time(hours);
    teleport(to.map, to.arrive_at);
}

// ---- Fast travel by signposts ------------------------------------------------------------
// The Signpost prop's Interact trigger runs signpost_menu(). Coming near a signpost (a Trigger
// zone around it: its Enter event sets the flag signpost_found_<id> and the player says so) or touching it
// marks it found; it offers the other signposts found so far, and travelling takes hours on the clock (the
// difference of their `hours` along the roads, at least one). No travel at night (21:00-5:00).
// Every signpost of the game, one entry each: its id, its name, its map, the spawn point travellers
// arrive at (`arrive_at`) and the clock hours along the roads.
// Nothing here knows a tile: using a sign needs none (the prop tells its own name, `self_name()`: the name
// placed on the map, "signpost_" + the id) and neither does finding one (its zone's event names the flag).
// A new signpost: place the prop named "signpost_<id>", a spawn "signpost_<id>" and a Trigger zone round
// it (Enter, once: if not the flag signpost_found_<id>, set it and bark "A signpost! I can travel from here
// now."), and add its line here.
fn signposts() {
    [
        #{ id: "square", name: text("Village square"), map: "village", arrive_at: "signpost_square", hours: 0 },
        #{ id: "whisperwood", name: text("Whisperwood clearing"), map: "forest", arrive_at: "signpost_whisperwood", hours: 2 },
        #{ id: "mine", name: text("The old mine"), map: "forest", arrive_at: "signpost_mine", hours: 3 },
        #{ id: "wilds", name: text("The Wilds"), map: "wilds", arrive_at: "signpost_wilds", hours: 5 },
        #{ id: "wilds_camp", name: text("The Wilds, the old camp"), map: "wilds", arrive_at: "signpost_wilds_camp", hours: 6 },
    ]
}

// Adds friendship points (0 to 100); true when the character now counts the player a friend for
// the first time (five hearts).
fn friend_add(name, points) {
    let key = "friend_" + name;
    let v = get_var(key) + points;
    if v < 0 { v = 0; }
    if v > 100 { v = 100; }
    set_var(key, v);
    // (Only a gain reaches five hearts: a friendship that falls, from a gift disliked, earns no reward.)
    if points > 0 && v >= 50 && !flag("friend_reward_" + name) {
        set_flag("friend_reward_" + name, true);
        return true;
    }
    false
}

// A character definition's 'Interact' trigger: the first chat of the day counts a little.
fn friend_chat() {
    let name = self_name();
    if !(name in friend_tastes()) { return; }
    let key = "chat_day_" + name;
    if get_var(key) == day() + 1 { return; }
    set_var(key, day() + 1);
    if friend_add(name, 2) {
        say(friend_speaker(), "You're a true friend, {speaker}. Here, I want you to have this.");
        friend_reward(name);
    }
}

// The reward at five hearts (the line is said by the caller: helpers don't see SELF).
fn friend_reward(name) {
    give_item(friend_tastes()[name].reward, 1);
}

// The character's name as a speaker: "tomas" -> "Tomas" (a definition's name would be "Villager").
fn friend_speaker() {
    let n = self_name();
    if n.len() == 0 { return ""; }
    n.sub_string(0, 1).to_upper() + n.sub_string(1)
}

// Condition of the gift trigger: does this character take gifts?
fn friend_takes_gifts() {
    self_name() in friend_tastes()
}

// ---- Friendship and gifts ----------------------------------------------------------------
// Villagers like the player more for a chat a day and for gifts (an item used on them). Their
// friendship is the variable friend_<name> (0 to 100 points; the journal's People page shows ten
// hearts). Everyone who takes gifts has an entry here, by their name on the map: the gifts they
// love, like and dislike (anything else is still a kind thought) and what they give back once
// they count the player a friend (five hearts).
fn friend_tastes() {
    #{
        tomas: #{ loved: ["pumpkin"], liked: ["apple", "carrot", "cheese"], disliked: ["old_boot", "goblin_rags"], reward: "apple_pie" },
        ida: #{ loved: ["honey"], liked: ["bread", "milk", "moonpetal"], disliked: ["old_boot", "wolf_pelt"], reward: "tunic_green" },
        bram: #{ loved: ["honey"], liked: ["flour", "egg", "milk", "wheat"], disliked: ["mushroom", "old_boot"], reward: "festival_bread" },
        brom: #{ loved: ["ruby"], liked: ["iron_ore", "coal", "silver_ore", "ale"], disliked: ["herb", "moonpetal"], reward: "iron_ingot" },
        wren: #{ loved: ["moonpetal"], liked: ["herb", "feverleaf", "bitterroot", "mushroom"], disliked: ["ale", "wolf_pelt"], reward: "potion" },
        finn: #{ loved: ["ale"], liked: ["bread", "carrot_soup", "cheese"], disliked: ["trout", "old_boot"], reward: "grilled_trout" },
        greta: #{ loved: ["cheese"], liked: ["egg", "honey", "pumpkin"], disliked: ["old_boot", "goblin_rags"], reward: "pumpkin_stew" },
        elder: #{ loved: ["apple_pie"], liked: ["honey", "milk", "scroll_light"], disliked: ["ale"], reward: "scroll_light" },
        oswin: #{ loved: ["ale"], liked: ["bread", "apple", "cheese"], disliked: ["old_boot"], reward: "bread" },
        dagny: #{ loved: ["grilled_trout"], liked: ["bread", "ale", "cheese"], disliked: ["moonpetal"], reward: "bandage" },
        jorun: #{ loved: ["wheat"], liked: ["bread", "ale", "apple"], disliked: ["mushroom"], reward: "flour" },
        beth: #{ loved: ["carrot_seeds"], liked: ["egg", "milk", "pumpkin_seeds"], disliked: ["wolf_pelt"], reward: "pumpkin_seeds" },
        hal: #{ loved: ["pumpkin_stew"], liked: ["carrot", "apple", "ale"], disliked: ["old_boot"], reward: "wheat_seeds" },
        ansel: #{ loved: ["festival_bread"], liked: ["honey", "bread", "herb"], disliked: ["ale"], reward: "scroll_heal" },
    }
}

// A quest's reward (Database > Quests > Rewards > Also: Run script quest_thanks): the giver,
// who hands out the reward, likes the player more (friendship, friend_add).
fn quest_thanks() {
    let name = self_name();
    if name.len() == 0 { return; }
    if friend_add(name, 10) && name in friend_tastes() {
        say(friend_speaker(), "You're a true friend, {speaker}. Here, I want you to have this.");
        friend_reward(name);
    }
}

// A character definition's 'Use item' trigger (any item, if friend_takes_gifts()): one gift a day.
fn give_gift() {
    let name = self_name();
    let item = used_item();
    let t = friend_tastes()[name];
    let key = "gift_day_" + name;
    if get_var(key) == day() + 1 {
        // The game took a consumable already: give it back.
        if is_consumable(item) { give_item(item, 1); }
        say(friend_speaker(), "That's kind, but one gift a day is plenty!");
        return;
    }
    set_var(key, day() + 1);
    if !is_consumable(item) { take_item(item, 1); }
    let points = 3;
    if item in t.loved {
        points = 15;
        say(friend_speaker(), "Oh! I love this! Thank you so much, {speaker}!");
        emote("self", "love");
    } else if item in t.liked {
        points = 8;
        say(friend_speaker(), "How kind of you. Thank you!");
        emote("self", "joy");
    } else if item in t.disliked {
        points = -8;
        say(friend_speaker(), "Er... thanks, I suppose.");
        emote("self", "annoyed");
    } else {
        say(friend_speaker(), "For me? Thank you.");
    }
    if friend_add(name, points) {
        say(friend_speaker(), "You're a true friend, {speaker}. Here, I want you to have this.");
        friend_reward(name);
    }
}

// Swiftness Potion: one level of exhaustion less, and nothing holds the hero any more.
fn swiftness_drink() {
    if exhaustion() > 0 {
        set_exhaustion(exhaustion() - 1);
    }
    remove_condition("player", "grappled");
    remove_condition("player", "restrained");
}

// A well or fountain: a day's water (Food and water), and empty waterskins filled again.
fn drink_from_well() {
    drink(1);
    let empty = item_count("waterskin_empty");
    if empty > 0 {
        take_item("waterskin_empty", empty);
        give_item("waterskin", empty);
        say("You drink your fill and fill your waterskins.");
    } else {
        say("You drink your fill of cool water.");
    }
}

// ---- Night music ---------------------------------------------------------------------------
// The common event "Night music" runs this every few seconds: the village plays Lanterns at Night
// from nine in the evening to half past five, Elden Meadow by day (play_music crossfades; asking for
// the track already playing changes nothing).
fn town_music() {
    if current_map() != "village" {
        return;
    }
    let h = hour();
    let night = h >= 21.0 || h < 5.5;
    play_music(if night { "music_night" } else { "music_elden_meadow" }, 4.0);
}

// What a sign or a notice board says where it stands: its Text in the map's Inspector
// (self_text()). A placed one with an event of its own leaves its text empty.
fn read_placed_text() {
    let t = self_text();
    if t != "" {
        say(t);
    }
}

// The index in signposts() of the signpost whose prop is called `name` on this map ("signpost_" + its
// id), -1 if none.
fn signpost_index(name) {
    if name.starts_with("signpost_") {
        name = name.sub_string(9);
    }
    let list = signposts();
    for i in 0..list.len() {
        if list[i].id == name && list[i].map == current_map() {
            return i;
        }
    }
    -1
}

// Goodberry: ten magic berries in the caster's bag (each one heals 1 hit point and feeds for a day).
fn cast_goodberry(caster, x, y, slot) {
    give_item("goodberry", 10);
}

// Create Food and Water: what a bag holds of the 45 pounds of food and 30 gallons of water.
fn cast_food_and_water(caster, x, y, slot) {
    give_item("rations-1-day", 10);
    give_item("waterskin", 10);
}

// A character definition's 'Pocket: caught' trigger: who feels a hand in their pocket likes the player less, as much as a
// gift they love is worth, not under 0. Who looks on doesn't count; somebody outside friend_tastes() only says the
// game's own line.
fn pocket_caught() {
    let name = self_name();
    if !(name in friend_tastes()) { return; }
    // (Not by friend_add(): that would count a first friendship at five hearts, without its reward.)
    let left = get_var("friend_" + name) - 15;
    set_var("friend_" + name, if left < 0 { 0 } else { left });
    // (The third time is once too often: hostile for a day, they run or fight as their definition says.)
    let times = get_var("caught_" + name) + 1;
    set_var("caught_" + name, if times < 3 { times } else { 0 });
    if times >= 3 {
        say(friend_speaker(), "Again! That is enough. Thief! Help, a thief!");
        turn_hostile("self");
        // (Their people hear of it: as much standing lost as for a killing that is seen.)
        let people = faction_of("self");
        if people != "" {
            change_standing(people, -5);
            say("", "Word of it goes round: your standing with their people falls.");
        }
        return;
    }
    say(friend_speaker(), "Your hand in my pocket, {speaker}? And I thought better of you!");
}

fn cast_arcane_eye(caster, x, y, slot) {
    set_var("magic_eye_x", player_x().floor().to_int());
    set_var("magic_eye_y", player_y().floor().to_int());
    aim("magic_eye_to");
}

// Arcane Lock: a door or a chest with a lock is locked again, by magic.
fn cast_arcane_lock(caster, x, y, slot) {
    if in_combat() { magic_lock_at(x, y); } else { aim("magic_lock_at"); }
}

// Augury: what the next half hour here holds.
fn cast_augury(caster, x, y, slot) {
    if magic_no_answer("magic_augury") { return; }
    let foes = magic_foes(30);
    let hurt = player_hp() * 2 < player_max_hp();
    let woe = foes.len() > 0 && (hurt || foes.len() > party_size());
    let weal = magic_treasure(30).len() > 0 || (foes.len() > 0 && !woe);
    if weal && woe {
        say("", "The omen: weal and woe. There is something to gain here, and more than enough to lose.");
    } else if woe {
        say("", "The omen: woe. What waits near here is too much for you as you are.");
    } else if weal {
        say("", "The omen: weal. Go on, it will be worth it.");
    } else {
        say("", "The omen: indifference. Nothing good, nothing bad.");
    }
}

// Elementalism: Beckon Air, Beckon Fire.
fn cast_beckon_air(caster, x, y, slot) {
    if in_combat() { magic_beckon_air(x, y); } else { aim("magic_beckon_air"); }
}

fn cast_beckon_fire(caster, x, y, slot) {
    if in_combat() { magic_beckon_fire(x, y); } else { aim("magic_beckon_fire"); }
}

// Clairvoyance and Arcane Eye: the eye sees a place far off.
fn cast_clairvoyance(caster, x, y, slot) { aim("magic_clairvoyance"); }

fn cast_commune(caster, x, y, slot) {
    if magic_no_answer("magic_commune") { return; }
    set_var("magic_left", 3);
    magic_asks();
}

// Commune with Nature: the land all around, and what lives in it.
fn cast_commune_with_nature(caster, x, y, slot) {
    reveal_map(player_x(), player_y(), 60);
    let beasts = magic_picked(near(player_x(), player_y(), 60), "beast");
    let mighty = magic_picked(near(player_x(), player_y(), 0), "otherworldly");
    say("", "The land speaks: you know its paths, its waters and its walls as if you had walked them.");
    if beasts.len() > 0 {
        magic_names(beasts[0]);
        say("", text("The beasts that live here: {magic_name}, {magic_place}."));
    }
    if mighty.len() > 0 {
        magic_names(mighty[0]);
        say("", text("Something is here that isn't of this world: {magic_name}, {magic_place}."));
    }
}

fn cast_contact_other_plane(caster, x, y, slot) {
    if !save("int", 15) {
        say("", "Something vast looks back at you, and your mind gives way.");
        apply_condition(caster, "incapacitated", 0);
        if caster == "player" { heal(0 - roll("6d6")); } else { heal_character(caster, 0 - roll("6d6")); }
        return;
    }
    set_var("magic_left", 5);
    magic_asks();
}

// Control Weather.
fn cast_control_weather(caster, x, y, slot) {
    choice("What shall the sky do?", ["Clear up", "Rain", "Rain in torrents", "Snow", "Bring fog", "Stay as it is"], "magic_pick");
    then_call("magic_weather");
}

// Create or Destroy Water: the water, the rain.
fn cast_create_water(caster, x, y, slot) {
    let room = 20 * slot;
    let empty = item_count("waterskin_empty");
    let n = if empty < room { empty } else { room };
    if n > 0 {
        take_item("waterskin_empty", n);
        give_item("waterskin", n);
    }
    drink(1);
    say("", "Clean water springs from nowhere: everyone drinks, and every empty waterskin is full again.");
}

// Divination, Commune, Contact Other Plane: one, three or five questions.
fn cast_divination(caster, x, y, slot) {
    if magic_no_answer("magic_divination") { return; }
    set_var("magic_left", 1);
    magic_asks();
}

// Fabricate: the work of a workshop without the workshop.
fn cast_fabricate(caster, x, y, slot) {
    choice("What do you make of your raw materials?", ["Things of metal", "Ingots from ore", "Things of wood", "Flour from grain", "Nothing"], "magic_pick");
    then_call("magic_fabricate");
}

// Druidcraft, Prestidigitation: Fire Play.
fn cast_fire_play(caster, x, y, slot) {
    if in_combat() { magic_fire_play(x, y); } else { aim("magic_fire_play"); }
}

// Thaumaturgy: Invisible Hand.
fn cast_invisible_hand(caster, x, y, slot) {
    if in_combat() { magic_invisible_hand(x, y); } else { aim("magic_invisible_hand"); }
}

fn cast_locate_creature(caster, x, y, slot) { magic_locate("creature"); }

// Locate Animals or Plants, Locate Object, Locate Creature: a kind is chosen, the nearest of it is pointed at.
fn cast_locate_nature(caster, x, y, slot) { magic_locate("nature"); }

fn cast_locate_object(caster, x, y, slot) { magic_locate("object"); }

// Mage Hand and Unseen Servant: a thing used or fetched from afar.
fn cast_mage_hand(caster, x, y, slot) {
    if in_combat() { magic_hand_at(x, y); } else { aim("magic_hand_at"); }
}

fn cast_mansion(caster, x, y, slot) {
    say("", "A shimmering door stands in the air. Behind it lie warm halls, a table for nine courses, and servants nobody can quite see.");
    eat(1);
    drink(1);
    long_rest(8);
}

fn cast_rain(caster, x, y, slot) {
    set_var("magic_rain", 25 + 5 * slot);
    if in_combat() { magic_rain(x, y); } else { aim("magic_rain"); }
}

// Detect Thoughts: what is uppermost in one creature's mind.
fn cast_read_thoughts(caster, x, y, slot) {
    if !in_combat() {
        aim("magic_thoughts_at");
        return;
    }
    // (In a fight the spell is on the caster: the nearest foe's.)
    let foes = magic_foes(6);
    if foes.len() == 0 { say("", "There is no mind there to read."); } else { magic_thoughts_at(foes[0].x, foes[0].y); }
}

// Rope Trick: an hour out of everyone's reach.
fn cast_rope_trick(caster, x, y, slot) {
    if in_combat() {
        say("", "There is no time to climb a rope.");
        return;
    }
    say("", "The rope rises and hangs from nothing. You climb it, pull it up after you, and nobody below knows where you are.");
    short_rest();
}

// Scrying: a creature of this map is watched, unless its Wisdom keeps the eye out.
fn cast_scrying(caster, x, y, slot) {
    let found = magic_sought("creature");
    if found.len() == 0 {
        say("", "The mirror stays dark: there is nobody to see.");
        return;
    }
    let names = found.map(|t| t.title);
    names.push("Nobody");
    choice("Whom do you want to see?", names, "magic_pick");
    then_call("magic_scry");
}

// Sending: somebody of yours who waits elsewhere hears you, and comes.
fn cast_sending(caster, x, y, slot) {
    let away = waiting_members();
    if away.len() == 0 {
        say("", "You send your words out. Nobody who waits for you is there to hear them.");
        return;
    }
    let names = away.map(|m| m.name.to_upper().sub_string(0, 1) + m.name.sub_string(1));
    names.push("Nobody");
    choice("Who shall hear you?", names, "magic_pick");
    then_call("magic_sent");
}

// Sleet Storm: exposed flames in its 20 feet go out.
fn cast_sleet_douses(caster, x, y, slot) {
    douse(x, y, 4);
}

fn cast_small_fire_play(caster, x, y, slot) {
    if in_combat() { magic_small_fire_play(x, y); } else { aim("magic_small_fire_play"); }
}

// Speak with Animals: the beasts near say what they have seen, a hostile one can be talked round.
fn cast_speak_with_animals(caster, x, y, slot) {
    let beasts = magic_picked(near(player_x(), player_y(), 12), "beast");
    if beasts.len() == 0 {
        say("", "No beast is near enough to talk to.");
        return;
    }
    let n = if beasts.len() < 4 { beasts.len() } else { 4 };
    for k in 0..n {
        let b = beasts[k];
        if b.hostile { magic_talk_down(b); } else { bark(b.target, magic_beast_says(b, k + 1)); }
    }
}

// Speak with Dead: a corpse answers up to five questions.
fn cast_speak_with_dead(caster, x, y, slot) {
    let bodies = magic_picked(near(player_x(), player_y(), 2.8), "corpse");
    if bodies.len() == 0 {
        say("", "No corpse lies within reach.");
        return;
    }
    let t = bodies[0];
    if magic_speechless(t.type) {
        say("", "This one has no life to speak of. The spell fails.");
        return;
    }
    // (Ten days until it can be asked again.)
    if get_var("magic_dead_" + t.uid) > day() {
        say("", "It has said what it had to say.");
        return;
    }
    set_var("magic_dead_" + t.uid, day() + 10);
    set_var("magic_corpse", t.uid);
    set_var("magic_left", 5);
    magic_dead_asks();
}

// Speak with Plants: what passed by them.
fn cast_speak_with_plants(caster, x, y, slot) {
    let plants = magic_picked(near(player_x(), player_y(), 6), "plant");
    if plants.len() == 0 {
        say("", "No plant grows near enough to answer.");
        return;
    }
    let who = plants[0].title;
    let foes = magic_foes(60);
    if foes.len() == 0 {
        say(who, "Only light steps, and yours. Nothing heavy, nothing that means harm.");
    } else {
        magic_names(foes[0]);
        set_text("magic_count", "" + foes.len());
        say(who, "The roots feel their steps, {magic_count} of them that mean harm. The nearest is what you call {magic_name}: {magic_place}.");
    }
    if weather() == "rain" { say(who, "And it rains. It is a good day."); }
}

// Tiny Hut, Magnificent Mansion: a night in safety.
fn cast_tiny_hut(caster, x, y, slot) {
    say("", "A dome of force closes over you. Rain, wind and teeth stay outside.");
    long_rest(8);
}

fn cast_unseen_servant(caster, x, y, slot) {
    if in_combat() { magic_servant_at(x, y); } else { aim("magic_servant_at"); }
}

// Druidcraft: Weather Sensor.
fn cast_weather_sensor(caster, x, y, slot) {
    let w = weather();
    if w == "rain" {
        say("", "A tiny cloud gathers over your palm and rains on it: rain.");
    } else if w == "snow" {
        say("", "Snowflakes turn slowly over your palm: snow.");
    } else if w == "fog" {
        say("", "A wisp of grey winds around your fingers: fog.");
    } else {
        say("", "A golden orb glows over your palm: clear skies.");
    }
}

fn cast_wish_object(caster, x, y, slot) {
    choice("What do you wish for?", ["A suit of plate armor", "Diamonds", "A purse of gold", "Nothing"], "magic_pick");
    then_call("magic_wish_object");
}

// Wish: another spell, or a thing.
fn cast_wish_spell(caster, x, y, slot) {
    choice("Which spell do you wish for?", ["Heroes' Feast", "Greater Restoration", "Mass Heal", "Etherealness", "Control Weather", "Magnificent Mansion", "Contact Other Plane", "Fabricate", "None"], "magic_pick");
    then_call("magic_wish_spell");
}

fn magic_answers() {
    let pick = get_var("magic_pick");
    if pick < 0 || pick > 3 { return; }
    switch pick {
        0 => magic_says_where(magic_foes(0)),
        1 => magic_says_where(magic_treasure(0)),
        2 => magic_says_task(),
        _ => magic_says_odds(magic_foes(0).len()),
    }
    add_var("magic_left", -1);
    then_call("magic_asks");
}

fn magic_asks() {
    if get_var("magic_left") <= 0 { return; }
    choice("What do you ask?", ["Does danger wait near here?", "Is there something here worth finding?", "What does my task ask of me now?", "Are we stronger than what waits here?", "Nothing more."], "magic_pick");
    then_call("magic_answers");
}

fn magic_beast_says(b, n) {
    let foes = magic_picked(near(b.x, b.y, 40), "foe");
    if foes.len() >= n {
        set_text("magic_name", foes[n - 1].title);
        set_text("magic_place", magic_where(foes[n - 1]));
        return text("I smelled it, the one you call {magic_name}: {magic_place}.");
    }
    let things = magic_picked(near(b.x, b.y, 40), "lying");
    if things.len() >= n {
        set_text("magic_name", things[n - 1].title);
        set_text("magic_place", magic_where(things[n - 1]));
        return text("Something lies there: {magic_name}, {magic_place}.");
    }
    if n % 2 == 1 { text("Good grass here. Nothing bites.") } else { text("Quiet day. Have you any food?") }
}

fn magic_beckon_air(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    for t in near(x, y, 1.6) {
        if magic_door(t) && t.state == "open" {
            use_thing(t.target);
            return;
        }
    }
    say("", "The breeze stirs the dust; there is no open door for it to close.");
}

fn magic_beckon_fire(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    if !magic_fire_at(x, y, true) { say("", "The embers drift away: there is nothing there to light."); }
}

fn magic_clairvoyance(x, y) {
    reveal_map(x, y, 8);
    camera_to(x, y);
    wait(4);
    camera_reset();
}

fn magic_dead_answers() {
    let pick = get_var("magic_pick");
    let bodies = magic_picked(near(player_x(), player_y(), 6), "corpse").filter(|t| t.uid == get_var("magic_corpse"));
    if pick < 0 || pick > 3 || bodies.len() == 0 { return; }
    let t = bodies[0];
    switch pick {
        0 => magic_dead_carried(t),
        1 => magic_dead_knows(t, magic_foes(0), text("Nobody… all quiet…")),
        2 => magic_dead_knows(t, magic_treasure(0), text("Only my life… and that badly…")),
        _ => say(t.title, "Steel… and cold… and then your face…"),
    }
    add_var("magic_left", -1);
    then_call("magic_dead_asks");
}

fn magic_dead_asks() {
    if get_var("magic_left") <= 0 {
        say("", "The jaw falls shut. The dead has answered enough.");
        return;
    }
    choice("The dead eyes turn to you.", ["What did you carry?", "Who else is near here?", "What did you guard?", "How did you die?", "Rest now."], "magic_pick");
    then_call("magic_dead_answers");
}

fn magic_door(t) {
    if t.kind != "prop" || !("open" in t.states) { return false; }
    t.id.contains("door") || t.id.contains("gate") || t.id.contains("curtain")
}

// (The eye goes on from where it is, six tiles at a time, as long as the caster concentrates on it.)
fn magic_eye_to(x, y) {
    if concentrating() != "arcane-eye" { camera_reset(); return; }
    let ex = get_var("magic_eye_x");
    let ey = get_var("magic_eye_y");
    let dx = x - ex;
    let dy = y - ey;
    let far = (dx * dx + dy * dy).sqrt();
    if far > 6.0 {
        dx = dx * 6.0 / far;
        dy = dy * 6.0 / far;
    }
    // (A number is kept whole: the eye hangs over the middle of a tile.)
    set_var("magic_eye_x", (0.5 + ex + dx).floor().to_int());
    set_var("magic_eye_y", (0.5 + ey + dy).floor().to_int());
    reveal_map(ex + dx, ey + dy, 7);
    camera_to(ex + dx, ey + dy, #{ seconds: 0.6 });
    wait(1.5);
    camera_reset(0.6);
    aim("magic_eye_to");
}

fn magic_fabricate() {
    let pick = get_var("magic_pick");
    if pick == 0 { open_crafting("anvil", "Fabricate"); }
    if pick == 1 { open_crafting("smelter", "Fabricate"); }
    if pick == 2 { open_crafting("sawhorse", "Fabricate"); }
    if pick == 3 { open_crafting("mill", "Fabricate"); }
}

// Tiles between the caster (or the one walked) and a place.
fn magic_far(x, y) {
    let dx = x - player_x();
    let dy = y - player_y();
    (dx * dx + dy * dy).sqrt()
}

// The flame nearest to a place is lit or put out ("lit": only lit).
fn magic_fire_at(x, y, only_light) {
    for t in near(x, y, 1.6) {
        let f = magic_flame(t);
        if f == () { continue; }
        if t.state == f.dark {
            set_state(t.target, f.lit);
        } else if !only_light {
            set_state(t.target, f.dark);
        }
        return true;
    }
    false
}

fn magic_fire_play(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    if !magic_fire_at(x, y, false) { say("", "There is no candle, torch or fire there."); }
}

// A flame, a lamp or a hearth: its state when it burns and when it is out; () for anything else.
fn magic_flame(t) {
    if t.kind != "prop" { return (); }
    let dark = magic_dark(t.states);
    if dark == "" { return (); }
    for s in t.states {
        if s != dark { return #{ lit: s, dark: dark }; }
    }
    ()
}

// The hostile creatures alive on this map, the nearest first.
fn magic_foes(tiles) {
    magic_picked(near(player_x(), player_y(), tiles), "foe")
}

fn magic_hand_at(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    if !magic_handles(x, y) { say("", "The hand finds nothing there that it could use."); }
}

fn magic_handles(x, y) {
    for t in near(x, y, 1.6) {
        if magic_is(t, "object") {
            if t.locked { say("", "It is locked, and stays shut."); } else { use_thing(t.target); }
            return true;
        }
    }
    false
}

fn magic_invisible_hand(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    for t in near(x, y, 1.6) {
        if !magic_door(t) { continue; }
        if t.locked { say("", "It is locked, and stays shut."); } else { use_thing(t.target); }
        return;
    }
    say("", "There is no door there.");
}

fn magic_locate(what) {
    set_text("magic_sought", what);
    let found = magic_sought(what);
    if found.len() == 0 {
        say("", "The spell reaches out and finds nothing of the kind.");
        return;
    }
    let names = found.map(|t| t.title);
    names.push("Never mind");
    choice("What do you look for?", names, "magic_pick");
    then_call("magic_located");
}

fn magic_located() {
    let found = magic_sought(get_text("magic_sought"));
    let pick = get_var("magic_pick");
    if pick < 0 || pick >= found.len() { return; }
    magic_names(found[pick]);
    say("", "{magic_name}: {magic_place}.");
    reveal_map(found[pick].x, found[pick].y, 2);
}

fn magic_lock_at(x, y) {
    let why = magic_lock_tried(x, y);
    if why == "" { return; }
    // (The spell did nothing: the dust is still in the hand.)
    give_item("diamond-dust", 1);
    say("", why);
}

// Asking the gods again on the same day: each time after the first a quarter more likely that nobody answers.
fn magic_no_answer(what) {
    if get_var(what + "_day") != day() {
        set_var(what + "_day", day());
        set_var(what + "_times", 0);
    }
    let times = get_var(what + "_times");
    set_var(what + "_times", times + 1);
    if random(4) < times {
        say("", "You ask, and nobody answers.");
        return true;
    }
    false
}

fn magic_plant(t) {
    if t.kind != "prop" { return false; }
    if "picked" in t.states || "stump" in t.states { return true; }
    for w in ["tree", "oak", "pine", "bush", "hedge", "reeds", "mushroom", "flower", "willow", "birch", "spruce", "cactus", "lily"] {
        if t.id.contains(w) { return true; }
    }
    false
}

fn magic_rain(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    let quenched = 0;
    douse(x, y, get_var("magic_rain") / 10.0);
    for t in near(x, y, get_var("magic_rain") / 10.0) {
        let f = magic_flame(t);
        if f != () && t.state != f.dark {
            set_state(t.target, f.dark);
            quenched += 1;
        }
    }
    if quenched == 0 && !in_combat() { say("", "The rain falls on the ground."); }
}

// Whether a place is within so many tiles; says so when it isn't.
fn magic_reaches(x, y, tiles) {
    if magic_far(x, y) <= tiles + 0.75 { return true; }
    say("", "That is too far away for the spell.");
    false
}

fn magic_scry() {
    let found = magic_sought("creature");
    let pick = get_var("magic_pick");
    if pick < 0 || pick >= found.len() { return; }
    let t = found[pick];
    let now = day() * 24 + hour().floor().to_int();
    if get_var("magic_scried_" + t.uid) > now {
        say("", "It keeps you out, today at least.");
        return;
    }
    let wis = npc_stat(t.target, "wis");
    let bonus = if wis > 0 { ((wis - 10.0) / 2.0).floor().to_int() } else { 0 };
    if roll("1d20") + bonus >= spell_dc() {
        set_var("magic_scried_" + t.uid, now + 24);
        say("", "The picture trembles and goes out: it felt you, and kept you out.");
        return;
    }
    reveal_map(t.x, t.y, 5);
    camera_follow(t.target);
    wait(5);
    camera_reset();
}

fn magic_sent() {
    let away = waiting_members();
    let pick = get_var("magic_pick");
    if pick < 0 || pick >= away.len() { return; }
    if party_full() {
        say("", "\"I hear you. But you have company enough: call me when there is room.\"");
        return;
    }
    say("", "\"I hear you. Stay where you are, I am coming.\"");
    join_party(away[pick].name);
}

fn magic_servant_at(x, y) {
    if !magic_reaches(x, y, 12) { return; }
    if magic_handles(x, y) || magic_fire_at(x, y, false) { return; }
    say("", "The servant waits: there is nothing for it to do there.");
}

fn magic_small_fire_play(x, y) {
    if !magic_reaches(x, y, 2) { return; }
    if !magic_fire_at(x, y, false) { say("", "There is no candle, torch or fire there."); }
}

fn magic_sought(what) {
    let kinds = [];
    let found = [];
    for t in near(player_x(), player_y(), if what == "nature" { 0 } else { 200 }) {
        if magic_is(t, what) && !(t.title in kinds) {
            kinds.push(t.title);
            found.push(t);
            if found.len() >= 8 { break; }
        }
    }
    found
}

fn magic_thoughts_at(x, y) {
    if !magic_reaches(x, y, 6) { return; }
    let minds = magic_picked(near(x, y, 1.6), "creature");
    if minds.len() == 0 {
        say("", "There is no mind there to read.");
        return;
    }
    let t = minds[0];
    if t.mind < 4 {
        say(t.title, "(There is no thought in words here: warmth, hunger, sleep.)");
        return;
    }
    let max = npc_stat(t.target, "hp");
    if max > 0 && hp_of(t.target) * 2 < max {
        say(t.title, "(It hurts. It hurts, and nobody comes to help.)");
    } else if t.hostile {
        say(t.title, "(They are close. One moment more, and they are mine.)");
    } else if faction_of(t.target) != "" && standing(faction_of(t.target)) < 0 {
        say(t.title, "(That one. I have heard what they did, and I am not forgetting it.)");
    } else if is_night() {
        say(t.title, "(So late, and still people about. What do they want at this hour?)");
    } else {
        say(t.title, "(A stranger with a weapon, and friendly enough. I'll keep an eye on my purse all the same.)");
    }
}

// What is worth finding: closed chests and what lies about.
fn magic_treasure(tiles) {
    magic_picked(near(player_x(), player_y(), tiles), "treasure")
}

// The way something lies, for a sentence.
fn magic_way(toward) {
    switch toward {
        "north" => text("to the north"),
        "north-east" => text("to the north-east"),
        "east" => text("to the east"),
        "south-east" => text("to the south-east"),
        "south" => text("to the south"),
        "south-west" => text("to the south-west"),
        "west" => text("to the west"),
        "north-west" => text("to the north-west"),
        _ => text("right here"),
    }
}

fn magic_weather() {
    let pick = get_var("magic_pick");
    if pick == 0 { set_weather("none"); }
    if pick == 1 { set_weather("rain", 0.4); }
    if pick == 2 { set_weather("rain", 1.0); }
    if pick == 3 { set_weather("snow", 0.6); }
    if pick == 4 { set_weather("fog", 0.6); }
}

// "to the north, some 40 steps away" for a thing of near().
fn magic_where(t) {
    set_text("magic_way", magic_way(t.toward));
    if t.distance < 1.0 { return text("right here"); }
    set_text("magic_steps", "" + (t.distance * 2.0).round().to_int());
    text("{magic_way}, some {magic_steps} steps away")
}

fn magic_wish_object() {
    let pick = get_var("magic_pick");
    if pick == 0 { give_item("plate-armor", 1); }
    if pick == 1 { give_item("diamond", 10); }
    if pick == 2 { give_money(500000); }
}

fn magic_wish_spell() {
    let pick = get_var("magic_pick");
    if pick == 0 { cast_spell("heroes-feast", "", true); }
    if pick == 1 { cast_spell("greater-restoration", "", true); }
    if pick == 2 { cast_spell("mass-heal", "", true); }
    if pick == 3 { cast_spell("etherealness", "", true); }
    if pick == 4 { cast_spell("control-weather", "", true); }
    if pick == 5 { cast_spell("magnificent-mansion", "", true); }
    if pick == 6 { cast_spell("contact-other-plane", "", true); }
    if pick == 7 { cast_spell("fabricate", "", true); }
}

// (A street lamp is "off"; so is a lever, which has an "on".)
fn magic_dark(states) {
    if "out" in states { return "out"; }
    if "on" in states { return ""; }
    if "off" in states { "off" } else { "" }
}

fn magic_dead_carried(t) {
    if loot_left(t.uid) > 0 {
        say(t.title, "It is still on me… take it… I need it no more.");
    } else {
        say(t.title, "Nothing… nothing any more…");
    }
}

fn magic_dead_knows(t, things, nothing) {
    if things.len() == 0 {
        say(t.title, nothing);
        return;
    }
    magic_names(things[0]);
    say(t.title, "{magic_name}… {magic_place}…");
}

fn magic_is(t, sort) {
    if t.kind == "corpse" { return sort == "corpse" || sort == "lying"; }
    if t.kind == "item" { return sort == "treasure" || sort == "object" || sort == "lying"; }
    if t.kind == "prop" { return magic_is_prop(t, sort); }
    if !t.alive || t.party { return false; }
    if sort == "foe" { return t.hostile; }
    if sort == "creature" { return true; }
    if sort == "beast" { return t.type.contains("beast"); }
    if sort == "nature" { return t.type.contains("beast") || t.type.contains("plant"); }
    sort == "otherworldly" && magic_otherworldly(t.type)
}

fn magic_is_prop(t, sort) {
    if sort == "treasure" { return t.id.contains("chest") && t.state == "closed"; }
    if sort == "object" { return "open" in t.states || "on" in t.states; }
    if sort == "nature" || sort == "plant" { return magic_plant(t); }
    false
}

// Locks what is there; "" when it did, else why not.
fn magic_lock_tried(x, y) {
    if magic_far(x, y) > 2.5 { return text("You have to touch it."); }
    let there = magic_picked(near(x, y, 1.6), "object").filter(|t| t.kind == "prop");
    if there.len() == 0 { return text("There is no door or chest there."); }
    let t = there[0];
    if !t.lockable { return text("It has no lock for the spell to hold."); }
    if t.locked { return text("It is locked already."); }
    if t.state == "open" { use_thing(t.target); }
    set_locked(t.target, true);
    ""
}

// {magic_name} and {magic_place} for a line about a thing of near().
fn magic_names(t) {
    set_text("magic_name", t.title);
    set_text("magic_place", magic_where(t));
}

fn magic_otherworldly(type) {
    for w in ["celestial", "elemental", "fey", "fiend", "undead"] {
        if type.contains(w) { return true; }
    }
    false
}

// Those of near()'s things that are of a sort.
fn magic_picked(things, sort) {
    let picked = [];
    for t in things {
        if magic_is(t, sort) { picked.push(t); }
    }
    picked
}

fn magic_says_odds(foes) {
    if foes == 0 {
        say("", "\"Nothing waits.\"");
        return;
    }
    let able = foes <= party_size() && player_hp() * 2 >= player_max_hp();
    if able { say("", "\"Yes, if you are careful.\""); } else { say("", "\"No. Not today.\""); }
}

fn magic_says_task() {
    let tasks = quest_log();
    if tasks.len() == 0 {
        say("", "\"You have none. Go where people need you.\"");
        return;
    }
    set_text("magic_name", text(tasks[0].goal));
    say("", "\"{magic_name}\"");
}

fn magic_says_where(things) {
    if things.len() == 0 {
        say("", "\"No.\"");
        return;
    }
    magic_names(things[0]);
    say("", "\"Yes. {magic_name}, {magic_place}.\"");
}

// (No life it could speak of, or no mouth.)
fn magic_speechless(type) {
    for w in ["undead", "ooze", "plant", "construct"] {
        if type.contains(w) { return true; }
    }
    false
}

// A hostile beast spoken to: an Animal Handling check calms it.
fn magic_talk_down(b) {
    if check("animal-handling", 10 + b.mind) {
        calm_down(b.target);
        bark(b.target, text("You speak like one of us. Go your way, then."));
    } else {
        bark(b.target, text("Hungry. Go away, or be eaten!"));
    }
}

// Contact Patron (warlock 9): the spell without its danger, once a long rest.
fn contact_patron(caster, x, y) {
    set_var("magic_left", 5);
    magic_asks();
}

// Animal Messenger: a beast near by takes the words to a companion who waits elsewhere.
fn cast_animal_messenger(caster, x, y, slot) {
    let beasts = magic_picked(near(player_x(), player_y(), 6.75), "beast").filter(|t| !t.hostile);
    if beasts.len() == 0 {
        say("", "No beast is near enough to carry your words.");
        return;
    }
    set_text("magic_name", beasts[0].title);
    say("", "{magic_name} listens, takes your words and is off.");
    cast_sending(caster, x, y, slot);
}

// Dream, a message: whoever waits for you hears it in a dream, and comes.
fn cast_dream_message(caster, x, y, slot) {
    cast_sending(caster, x, y, slot);
}

// Dream, a nightmare: a foe of this map sleeps badly unless its Wisdom holds.
fn cast_dream_nightmare(caster, x, y, slot) {
    let foes = magic_sought("foe");
    if foes.len() == 0 {
        say("", "There is nobody here whose sleep you would trouble.");
        return;
    }
    let names = foes.map(|t| t.title);
    names.push("Nobody");
    choice("Whose dream do you enter?", names, "magic_pick");
    then_call("magic_nightmare");
}

// Legend Lore: what the old tales say of a task or of something near.
fn cast_legend_lore(caster, x, y, slot) {
    let names = magic_lore_names();
    if names.len() == 0 {
        say("", "No tale worth telling has reached you about anything here.");
        return;
    }
    names.push("Nothing");
    choice("Of what do you want to hear the lore?", names, "magic_pick");
    then_call("magic_lore_told");
}

// Message: a whisper to somebody within 120 feet.
fn cast_message(caster, x, y, slot) {
    if in_combat() { magic_message(x, y); } else { aim("magic_message"); }
}

// Project Image: a double of yourself goes where you point, sees and talks.
fn cast_project_image(caster, x, y, slot) {
    if in_combat() { magic_image_to(x, y); } else { aim("magic_image_to"); }
}

// (The double stays as long as its caster concentrates on it: each click sends it on, until it meets somebody to talk to.)
fn magic_image_to(x, y) {
    if concentrating() != "project-image" { return; }
    reveal_map(x, y, 7);
    camera_to(x, y, #{ seconds: 0.6 });
    wait(1.5);
    camera_reset(0.6);
    let there = magic_picked(near(x, y, 1.2), "creature");
    if there.len() > 0 {
        magic_speak_to(there[0]);
    } else if !in_combat() {
        aim("magic_image_to");
    }
}

fn magic_lore_names() {
    let names = [];
    for q in quest_log() {
        if names.len() < 4 { names.push(text(q.title)); }
    }
    for t in magic_lore_things() {
        names.push(t.title);
    }
    names
}

fn magic_lore_things() {
    let things = [];
    for t in magic_sought("treasure") {
        if things.len() < 2 { things.push(t); }
    }
    for t in magic_sought("creature") {
        if things.len() < 6 { things.push(t); }
    }
    things
}

fn magic_lore_told() {
    let tasks = quest_log();
    let count = if tasks.len() < 4 { tasks.len() } else { 4 };
    let pick = get_var("magic_pick");
    if pick < 0 { return; }
    if pick < count {
        set_text("magic_name", text(tasks[pick].title));
        set_text("magic_goal", text(tasks[pick].goal));
        say("", "The old tales speak of \"{magic_name}\". What it asks of you now: {magic_goal}");
        return;
    }
    let things = magic_lore_things();
    let k = pick - count;
    if k >= things.len() { return; }
    let t = things[k];
    magic_names(t);
    if t.kind != "character" {
        say("", "The old tales speak of {magic_name}: {magic_place}. Something waits inside it.");
    } else if t.hostile {
        say("", "The old tales speak of {magic_name}: {magic_place}. It means you harm.");
    } else {
        say("", "The old tales speak of {magic_name}: {magic_place}. It means you no harm.");
    }
    reveal_map(t.x, t.y, 2);
}

// (The library's merchants: their shop opens to who talks to them, or through a choice of the talk as an innkeeper's does,
// so a voice from afar only gets an answer.)
fn magic_merchant(id) {
    id in ["merchant_f", "baker", "herbalist", "miller", "fisher", "blacksmith", "farmer_f", "merchant", "dwarf", "elf_herbalist", "outfitter", "innkeeper"]
}

fn magic_message(x, y) {
    if !magic_reaches(x, y, 24) { return; }
    let there = magic_picked(near(x, y, 1.2), "creature");
    if there.len() == 0 {
        say("", "There is nobody there to hear you.");
        return;
    }
    magic_speak_to(there[0]);
}

fn magic_nightmare() {
    let foes = magic_sought("foe");
    let pick = get_var("magic_pick");
    if pick < 0 || pick >= foes.len() { return; }
    let t = foes[pick];
    let wis = npc_stat(t.target, "wis");
    let bonus = if wis > 0 { ((wis - 10.0) / 2.0).floor().to_int() } else { 0 };
    set_text("magic_name", t.title);
    if roll("1d20") + bonus >= spell_dc() {
        say("", "{magic_name} shakes off the dream.");
        return;
    }
    say("", "{magic_name} is caught in a nightmare.");
    damage_area(t.x, t.y, 0.5, roll("3d6"), "psychic");
}

// (What Message and Project Image do with somebody: talked to as if you stood there.)
fn magic_speak_to(t) {
    if t.hostile {
        say(t.title, "(No answer comes. It will not listen to you.)");
        return;
    }
    if magic_merchant(t.id) {
        say(t.title, "I hear you. Come to my counter, and we will talk.");
        return;
    }
    use_thing(t.target);
}

// Gentle Repose: the body of a dead companion keeps for ten days.
fn cast_gentle_repose(caster, x, y, slot) {
    let bodies = magic_bodies();
    if bodies.len() == 0 {
        say("", "No body of a companion of yours is at hand.");
        return;
    }
    if bodies.len() == 1 {
        magic_keeps(bodies[0]);
        return;
    }
    let names = bodies.map(|n| magic_said_name(n));
    names.push("Nobody");
    choice("Whose body shall keep?", names, "magic_pick");
    then_call("magic_repose");
}

// (The dead companions whose body is carried or lies on this map, by the names scripts use.)
fn magic_bodies() {
    dead_members().filter(|n| has_body(n))
}

fn magic_keeps(name) {
    keep_body(name, 10);
    set_text("magic_name", magic_said_name(name));
    say("", "{magic_name} lies there as if asleep. The body will keep for ten days.");
}

fn magic_repose() {
    let bodies = magic_bodies();
    let pick = get_var("magic_pick");
    if pick < 0 || pick >= bodies.len() { return; }
    magic_keeps(bodies[pick]);
}

fn magic_said_name(name) {
    if name.len() == 0 { return name; }
    name.sub_string(0, 1).to_upper() + name.sub_string(1)
}

// Demiplane: the door to a room of the party's own.
fn cast_demiplane(caster, x, y, slot) {
    open_store("demiplane", "Demiplane", 64);
}

// Instant Summons: an object of the caster's is marked, seven to a page.
fn cast_instant_summons(caster, x, y, slot) {
    set_var("magic_page", 0);
    magic_mark_asks();
}

// Secret Chest: a chest of the party's that lies on no map, and the replica that calls it.
fn cast_secret_chest(caster, x, y, slot) {
    if magic_carrier("chest-replica") == "" && give_item("chest-replica", 1) > 0 {
        say("", "There is no room in the bag for the chest's replica.");
    }
    open_store("secret-chest", "Secret Chest", 12);
}

// (Who of the party carries an item, by the name players read; "" = nobody.)
fn magic_carrier(id) {
    if item_count(id, "player") > 0 { return player_name(); }
    for t in near(player_x(), player_y(), 0) {
        if t.party && item_count(id, t.title) > 0 { return t.title; }
    }
    ""
}

fn magic_mark_asks() {
    let things = magic_markable();
    if things.len() == 0 {
        give_item("diamond", 10);
        say("", "You carry nothing the spell could mark.");
        return;
    }
    let names = things.extract(get_var("magic_page") * 7, 7).map(|id| item_title(id));
    if things.len() > 7 { names.push(text("Something else")); }
    names.push(text("Nothing"));
    choice("Which object do you mark?", names, "magic_pick");
    then_call("magic_mark_picked");
}

fn magic_mark_picked() {
    let things = magic_markable();
    let page = get_var("magic_page");
    let shown = things.extract(page * 7, 7);
    let pick = get_var("magic_pick");
    if things.len() > 7 && pick == shown.len() {
        set_var("magic_page", if (page + 1) * 7 < things.len() { page + 1 } else { 0 });
        magic_mark_asks();
        return;
    }
    if pick < 0 || pick >= shown.len() {
        // (Nothing is marked: the diamonds are still there.)
        give_item("diamond", 10);
        return;
    }
    set_text("magic_marks", get_text("magic_marks") + shown[pick] + "|");
    set_text("magic_thing", item_title(shown[pick]));
    give_item("summoning-sapphire", 1);
    say("", "{magic_thing}: the mark sinks in and can't be seen any more. Crush the sapphire, and it is in your hand.");
}

// (What the caster carries that weighs 10 pounds or less and bears no mark yet.)
fn magic_markable() {
    let marks = magic_marks();
    carried_items().filter(|id| item_weight(id) <= 10 && !(id in marks) && id != "summoning-sapphire")
}

// (The marked objects' ids.)
fn magic_marks() {
    get_text("magic_marks").split("|").filter(|id| id != "")
}

fn magic_summon(id) {
    set_text("magic_thing", item_title(id));
    if has_item(id) {
        say("", "{magic_thing}: you have it with you. The sapphire stays whole.");
        return;
    }
    let place = fetch_item(id);
    if place == "full" {
        say("", "Your hands and your bag are full. The sapphire stays whole.");
        return;
    }
    if place == "" {
        set_text("magic_name", magic_carrier(id));
        if get_text("magic_name") == "" {
            say("", "{magic_thing}: somebody else has it, or it is nowhere any more. The sapphire stays whole.");
        } else {
            say("", "{magic_thing}: {magic_name} carries it. The sapphire stays whole.");
        }
        return;
    }
    take_item("summoning-sapphire", 1);
    let left = magic_marks();
    left.remove(left.index_of(id));
    let text = "";
    for m in left { text += m + "|"; }
    set_text("magic_marks", text);
    play_sound("magic_summon");
    say("", "The sapphire turns to dust. {magic_thing} is in your hand.");
}

fn magic_summon_picked() {
    let marks = magic_marks();
    let pick = get_var("magic_pick");
    if pick >= 0 && pick < marks.len() { magic_summon(marks[pick]); }
}

// (The replica is used: the chest comes, and goes again when its window is closed.)
fn use_chest_replica() {
    if has_store("secret-chest") {
        open_store("secret-chest", "Secret Chest", 12);
    } else {
        say("", "Nothing answers. The spell that calls the chest was never cast.");
    }
}

// The sapphire is crushed: the marked object comes from wherever it lies.
fn use_summoning_sapphire() {
    let marks = magic_marks();
    if marks.len() == 0 {
        say("", "The sapphire is dark: no name is written in it.");
        return;
    }
    if marks.len() == 1 {
        magic_summon(marks[0]);
        return;
    }
    let names = marks.map(|id| item_title(id));
    names.push(text("Nothing"));
    choice("What do you call to your hand?", names, "magic_pick");
    then_call("magic_summon_picked");
}
