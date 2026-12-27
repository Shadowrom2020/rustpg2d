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
    let name = friend_name();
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
    let n = friend_name();
    if n.len() == 0 { return ""; }
    n.sub_string(0, 1).to_upper() + n.sub_string(1)
}

// Condition of the gift trigger: does this character take gifts?
fn friend_takes_gifts() {
    friend_name() in friend_tastes()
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
    let name = friend_name();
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
    let name = friend_name();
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

// Whose friendship it is: somebody placed a second time for when they are elsewhere (NAME_abed) is the same person.
fn friend_name() {
    let n = self_name();
    if n.ends_with("_abed") { n.sub_string(0, n.len() - 5) } else { n }
}
