// Rhai scripts for the example project.
// Functions here can be called from triggers with the "Run script" action
// or used as conditions ("Script" condition, must return a bool).
//
// World state:  flag(n) set_flag(n, b) get_var(n) set_var(n, v) add_var(n, v)
//               item_count(id) has_item(id) give_item(id, n) take_item(id, n)
// Queued:       say(text) say(speaker, text) choice(text, [options], var)
//               teleport(map, spawn) set_active(target, b)
//               move_by(target, dx, dy) face(target, "up"|"down"|"left"|"right")
//               wait(seconds) emit(event) then_call(fn)
//               heal(n) play_sound(id) play_music(id) set_locked(target, b)
//               open_shop(target) set_state(target, state)
//               patrol(target) patrol(target, [[x, y], ...]) stop_patrol(target)
//               follow(target) stop_following(target) is_companion(name) companion_count()
//               unlock_achievement(id) achievement_unlocked(id) open_crafting(station[, title]) can_craft(recipe)
//               stop_schedule(target) follow_schedule(target)
// Cut-scenes:   cutscene(fn) walk_to(target, x, y) approach(target, other) place(target, x, y)
//               hide_ui() show_ui() dim(amount, seconds) disable_spawners(map) enable_spawners(map)
// Quests:       start_quest(id) advance_quest(id) set_quest_stage(id, n) complete_quest(id)
//               fail_quest(id) (queued); quest_stage(id) (-1 = not started) quest_active(id)
//               quest_done(id)
// Player:       player_name() player_sex() ("male"/"female") is_female() is_male()
//               text("...") fills in placeholders: {player} {sir|madam} {variable}; {speaker} and
//               {speaker:sir|madam} for whoever talks (a party member who talks, else the hero)
// Rules (SRD 5.2.1): check("persuasion", 12) save("dex", 14) roll("2d6") modifier("str") is_proficient(id); spells: knows_spell(id)
//               slots_left(level) cast_spell(id, target, free) learn_spell(id) damage_around(dmg, radius)
//               player_light(radius, seconds, #{ color: [r, g, b], flicker })
//               heal_area(x, y, radius, n) light_at(x, y, radius, seconds, #{ ... })
// Spell effects (queued; x, y in tiles): aim(fn) calls fn(x, y) with the player's target;
//               fly(texture, x, y, fn, #{ speed, frames: [a, b], fps, scale, light }) calls
//               fn(x, y) on arrival; effect(texture, x, y, #{ ... }); damage_area(x, y, r, dmg)
// Other:        player_hp() player_max_hp() player_x() player_y() player_facing()
//               random(n) current_map()
// Weather:      set_weather(kind, [intensity]) set_map_weather(map, kind, intensity) (queued;
//               "rain", "snow", "fog", "none", "default"); weather() weather_intensity()
// Targets: "self" (trigger owner), "player", or an entity name.

// The village's arrival (its intro and the welcome) belongs to a new game's first hour: a hero who comes
// later, by a Teleport or a Word of Recall into the village, is not walked in from the road again.
fn intro_due() {
    day() == 0 && hour() < 9.0
}

fn mira_talk() {
    add_var("mira_talks", 1);
    let n = get_var("mira_talks");
    if n == 1 {
        // Placeholders instead of "..." + player_name() + "...": the whole text can be translated.
        say("Mira", "Hi! I'm Mira. {speaker}, right? Have you met Elder Rowan by the well?");
    } else if n == 2 {
        // A Dexterity (Sleight of Hand) check (the SRD rules; Gloves of Thievery add 5): her pebble trick.
        say("Mira", "Can you make my pebble vanish? Grown-ups never can!");
        if check("sleight-of-hand", 13) {
            say("The pebble slips up your sleeve. Mira stares at your empty hands and squeals with delight.");
            give_xp(25);
        } else {
            say("The pebble drops from your fingers and bounces at Mira's feet. She giggles.");
        }
    } else if flag("shrine_lit") {
        // Scripts can check the sex of whoever talks too (or use "{speaker:hero|heroine}" in the text).
        if is_female() {
            say("Mira", "You lit the shrine? When I grow up I want to be a heroine like you!");
        } else {
            say("Mira", "You lit the shrine? When I grow up I want to be a hero like you!");
        }
    } else if n < 4 {
        say("Mira", "Talked to me {mira_talks} times now. You must be bored!");
    } else {
        say("Mira", "Want to see me walk?");
        choice("Watch Mira walk?", ["Sure", "No thanks"], "mira_walk");
        then_call("mira_walk");
    }
}

fn mira_walk() {
    if get_var("mira_walk") == 0 {
        move_by("mira", 2, 0);
        move_by("mira", 0, 1);
        move_by("mira", -2, 0);
        move_by("mira", 0, -1);
        face("mira", "down");
        say("Mira", "Ta-da!");
    }
}

fn shrine_touch() {
    if flag("shrine_lit") {
        say("The shrine glows softly. The forest is calm.");
        return;
    }
    // The first look: an Intelligence (Religion) check reads its carvings (the SRD rules).
    if !flag("shrine_studied") {
        set_flag("shrine_studied", true);
        if check("religion", 12) {
            set_flag("shrine_lore", true);
            say("The carvings tell of Emberbrook's old harvest rite: the shrine wakes for those who come to it in need.");
            give_xp(50);
        } else {
            say("Weathered carvings cover the stone. Their meaning escapes you.");
        }
    }
    if !flag("quest_accepted") {
        say("An old stone shrine. It seems dormant.");
        return;
    }
    cutscene("shrine_awakening");
}

// The shrine awakens (a cut-scene, the first time it is touched on the elder's quest): the
// clearing darkens, the statues' eyes and the shrine light up, a burst of magic rolls out -
// every monster left in the forest is destroyed and its spawners go quiet. Tilda's rat
// hunt can't go on then: accepted, it is done (she rewards it); not accepted, she won't offer it.
fn shrine_awakening() {
    face("player", "up");
    say("You lay your hand on the cold stone. It begins to hum under your fingers...");
    dim(0.8, 1.5);
    play_sound("chime");
    wait(1.6);
    let blue = #{ color: [120, 200, 255], flicker: true };
    light_at(47.5, 20.5, 1.5, 8, blue);         // a glow in the crystal
    wait(0.8);
    light_at(44.5, 20.2, 2.5, 7, blue);         // the statues' eyes
    wait(0.4);
    light_at(50.5, 20.2, 2.5, 6.6, blue);
    wait(0.6);
    set_state("shrine", "glowing");
    play_sound("chime");
    effect("magic_burst", 47.5, 20.5, #{ scale: 1.5, fps: 14, light: 5, color: [140, 210, 255] });
    wait(0.5);
    effect("magic_burst", 47.5, 20.5, #{ scale: 3.5, fps: 9, light: 9, color: [170, 230, 255] });
    light_at(47.5, 21, 9, 3.5, #{ color: [180, 230, 255] });
    wait(1.0);
    say("Ancient runes flare up! A wave of light rolls out from the shrine, deep into Whisperwood.");
    defeat_enemies();                           // every monster left in the forest
    disable_spawners("forest");                 // and no new ones
    if quest_active("pest_control") && quest_stage("pest_control") == 0 {
        set_quest_stage("pest_control", 1);     // the rats are gone: back to Tilda
    }
    set_flag("shrine_lit", true);               // (the elder's quest goes on by itself)
    dim(0, 2);
    set_weather("none");                        // the eerie fog lifts (kept in the save game)
    wait(1.5);
    emit("shrine_lit");
}

// The title screen's Credits entry (Project > Title screen > Entries: a custom entry): the
// credits roll up the screen (scroll_text; "# " starts a heading).
fn roll_credits() {
    // The SRD 5.2.1 material in the game: its attribution (CC BY 4.0) ends the credits.
    let srd = srd_attribution();
    if srd != "" {
        srd = "# SRD 5.2.1\n" + srd;
    }
    set_text("credits_srd", srd);
    scroll_text("# Emberbrook\nAn example game for R(ust)PG\n\n\n# Made with\nR(ust)PG, a free engine and editor for role-playing games\n\n\n# Art, characters, sounds and music\nMade for R(ust)PG: its example game and starter asset library\n\n\n# Music\nElden Meadow Theme, Elden Meadow, Verdant Realm, Clash of Silk\nAI generated, CC0 1.0\n\n\n# Font\nmonogram by Vinícius Menézio (datagoblin), CC0\n\n\n\n# Thank you for playing!\n\n\n{credits_srd}", #{ speed: 45 });
}

// Oswin the town crier calls out the news: a different piece every time he is asked.
fn crier_talk() {
    add_var("crier_news", 1);
    let n = get_var("crier_news") % 3;
    if n == 1 {
        say("Oswin", "Hear ye, hear ye! The harvest festival draws near - Bram the baker promises a loaf the size of a cartwheel!");
    } else if n == 2 {
        say("Oswin", "Hear ye! Strange lights in Whisperwood! The elder asks all good folk to keep the east gate locked after dark!");
    } else {
        say("Oswin", "Hear ye! Old Halvar the miner was last seen at the old mine, long ago. Brom the smith remembers him well, they say.");
    }
}

// The gate guard: ordinary talk before, during and after the elder's quest. Off duty he stands
// by the barracks door, beside it so the door stays free.
fn guard_talk() {
    if flag("shrine_lit") {
        emote("guard", "joy");
        say("Guard", "The lights are gone - I can finally take a rest. Thank you, {speaker}!");
        guard_rest();
    } else if flag("quest_accepted") {
        say("Guard", "Whisperwood, is it? You shouldn't go alone - the giant rats grow bolder every day.");
    } else {
        say("Guard", "Halt! Oh, it's you, {speaker}. Careful in Whisperwood, {speaker:sir|ma'am} - strange lights out there.");
    }
}

fn guard_rest() {
    patrol("guard", [[72, 27]]);
}

// (The purse goes into a text variable for the {purse} placeholder: a text glued together here
// couldn't be translated. money() counts every coin in copper pieces; format_money reads it as
// "12 gp 4 sp".)
fn count_coins() {
    set_text("purse", format_money(money()));
    say("Your purse holds {purse}.");
}

// The Lost Cat (Mira's quest): Bram, Old Finn and Jorun each saw something; two clues lead to
// the mill. Their "clue" triggers call this.
// A clue about Mira's cat (Bram's, Jorun's and Finn's triggers): the quest's first step is done at two.
fn cat_clue() {
    add_var("cat_clues", 1);
}

// ------------------------------------------------------------------ Stalls
// What villagers make reaches their stall: a merchant's Interact trigger (the fisher's and the
// baker's definitions) restocks before the shop opens. Every day since the last restock adds
// per_day, up to max in stock; days are counted with day(), so the stall fills up even when the
// player wasn't there in the morning. (Helpers don't see SELF: the trigger's function passes it.)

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

// The fisher's catch of the day before (he fishes at dawn and in the afternoon).
fn restock_catch() {
    restock_from_activity(SELF, "trout", 5, 12);
}

// The baker's apple pies, baked at dawn.
fn restock_baking() {
    restock_from_activity(SELF, "apple_pie", 4, 10);
}

// The elven herbalist in the Wilds (her Interact trigger) greets the player; her quest (Elven
// Trust: two wolf pelts, Database > Quests) raises the player's standing with the elves
// (change_standing): standing(faction) runs from -100 to 100, and at -20 or below a faction's
// characters attack the player. Her shop opens after the talk.
fn herbalist_talk() {
    if quest_done("elven_trust") {
        say("Elven Herbalist", "Welcome back, friend of the elves. Have a look at my herbs.");
    } else if !quest_active("elven_trust") && standing("elves") <= -20 {
        say("Elven Herbalist", "You are no friend of my people, {speaker}. Still, a healer turns nobody away.");
    }
}

// The elder's follow-up quest (An Offering for the Shrine): leaving the honey at the shrine
// (the step's "when it is done" actions run this).
fn shrine_offering() {
    say("You set the jar of honey on the old stone.");
    play_sound("chime");
    effect("magic_burst", 47.5, 20.5, #{ scale: 1.2, fps: 10, light: 4, color: [255, 220, 140] });
    light_at(47.5, 21, 4, 3, #{ color: [255, 220, 150] });
    bark("player", "The shrine feels... grateful.");
}

// Barks: Tomas grumbles about the weather (a Script condition of the village's 10 o'clock trigger).
fn is_raining() {
    weather() == "rain"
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

// The reward at five hearts (the line is said by the caller: helpers don't see SELF).
fn friend_reward(name) {
    give_item(friend_tastes()[name].reward, 1);
}

// Script hooks "buy" and "sell" (Database › Project › Script hooks): merchants who count the
// player a friend (five hearts) sell 10 % cheaper and pay 10 % more. `m.merchant` is the
// merchant's name on the map, as in friend_tastes().
fn friend_buy_price(m) {
    if m.price > 1 && get_var("friend_" + m.merchant) >= 50 {
        m.price = (m.price * 9 + 5) / 10;
        return m;
    }
}

fn friend_sell_price(m) {
    if m.price > 0 && get_var("friend_" + m.merchant) >= 50 {
        m.price = (m.price * 11 + 5) / 10;
        return m;
    }
}

// Whose friendship it is: somebody placed a second time for when they are elsewhere (NAME_abed) is the same person.
fn friend_name() {
    let n = self_name();
    if n.ends_with("_abed") { n.sub_string(0, n.len() - 5) } else { n }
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

// A quest's reward (Database > Quests > Rewards > Also: Run script quest_thanks): the giver,
// who hands out the reward, likes the player more (friendship, friend_add).
fn quest_thanks() {
    let name = friend_name();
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

// "A Home in Emberbrook": Halvar's old stone house becomes the player's home (furniture can be
// placed there from now on).
fn own_stone_house() {
    set_home("stone_house", true);
    // The player names it (a text variable, shown by {house_name}); the window starts with a
    // name to keep.
    if get_text("house_name") == "" {
        set_text("house_name", text("Halvar's House"));
    }
    input_text("The old stone house is yours now. What will you call it?", "house_name", 24);
    say("Welcome home to {house_name}!");
}

// ---- Grumbold, the cave troll of the old mine --------------------------------------------
// His health bar shows at the top while the player is in his corner of the mine (the zone
// grumbold_lair) and goes when he is defeated.
fn grumbold_bar() {
    if hp_of("grumbold") > 0 {
        hud_bar("boss", 0, 48, 320, "hp:grumbold", "max_hp:grumbold", "red", #{ anchor: "top", label: "Grumbold, the cave troll" });
    }
}

fn grumbold_bar_off() {
    hud_remove("boss");
}

// ---- Village life (a page of the pause menu) ----------------------------------------------
// Database › Project › Pause menu has an entry that runs village_life(): a window with the
// villagers who know the player, their home and the achievements so far.
fn village_life() {
    let known = 0;
    let close = 0;
    for name in friend_tastes().keys() {
        let v = get_var("friend_" + name);
        if v > 0 { known += 1; }
        if v >= 50 { close += 1; }
    }
    set_var("vl_known", known);
    set_var("vl_close", close);
    let got = 0;
    for a in ["first_blood", "pest_control", "lights_in_the_dark", "seasoned", "naturalist", "hidden_hoard", "cat_person", "festival_baker", "village_healer", "old_debts"] {
        if achievement_unlocked(a) { got += 1; }
    }
    set_var("vl_achievements", got);
    let home = if is_home("stone_house") { text("Your home: Halvar's old stone house") } else { text("You have no home in Emberbrook yet.") };
    window_open("village_life", "Village life", [
        "Villagers who know you: {vl_known}",
        "Close friends (five hearts): {vl_close}",
        home,
        "Achievements: {vl_achievements} of 10",
        #{ button: "Close", run: "village_life_close" },
    ]);
}

fn village_life_close() {
    window_close();
}

// ---- Hot soup (Greta's errand) -----------------------------------------------------------
// The quest's first step starts the timer "soup" (shown at the top of the screen); when it runs
// out before the player reaches Elder Rowan, the stew has gone cold.
fn soup_gone_cold() {
    if quest_active("hot_soup") {
        take_item("pumpkin_stew", 1);
        fail_quest("hot_soup");
        say("The stew has gone cold. Greta will be disappointed.");
    }
}

// The Elixir of Strength of 0.30 and older ran a ten-minute timer: a game saved while it worked
// gets the hero's own Strength back when it runs out (the potion is the SRD's magic item now).
fn giant_strength_end() {
    let was = get_var("giant_strength_was");
    if was > 0 {
        set_ability("str", was);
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

// Dagny's day (her schedule in the village): asleep in her room at the Copper Kettle from sunset
// (19:30) for eight hours, at the well at 03:30, drilling with her greatsword behind the houses
// from 04:15, breakfast in the tavern at 06:30, Brom's grindstone at 09:00, a look at the east gate
// she used to guard at 10:30, the bench in the market square at 12:30, an ale in the tavern from 17:00.
// What she says follows the place and the hour.
fn dagny_talk() {
    let h = hour();
    if current_map() == "tavern" {
        if h < 12.0 {
            say("Dagny", "Sit, if you like. Greta's porridge is better than it looks.");
        } else {
            say("Dagny", "One ale. Two, if the company's good.");
        }
    } else if h >= 3.5 && h < 4.25 {
        say("Dagny", "Coldest water in the valley. Wakes you better than any sergeant.");
    } else if h >= 4.25 && h < 6.5 {
        say("Dagny", "Not now. Two hundred more.");
    } else if h >= 9.0 && h < 10.5 {
        say("Dagny", "Brom says the edge will hold another winter. He says that every winter.");
    } else if h >= 10.5 && h < 12.5 {
        say("Dagny", "Six years I stood at that gate. It never once went anywhere.");
    } else if h >= 12.5 && h < 17.0 {
        say("Dagny", "Strap's gone again. Everything wears through if you wait long enough.");
    } else {
        say("Dagny", "Walk with me or out of my way, {speaker}.");
    }
}

// Woken in her bed (her *Interact* while she lies): nothing before morning.
fn dagny_woken() {
    say("Dagny", "Mmh... sun's down. Whatever it is, it keeps till morning.");
}

fn finn_talk() {
    if hour() >= 10.0 && hour() < 14.0 {
        say("Finn", "Sixty years I've fished this pond. The big trout still laughs at me.");
    } else {
        say("Finn", "Shh, they're biting. Come by my stall tomorrow morning - fresh trout, caught today.");
    }
    choice("What brings you here, {speaker}?", ["Let me see your fish", "Nothing"], "finn_ask");
    then_call("finn_answer");
}

// (His stall opens from here: the fisher's shop doesn't open on every talk.)
fn finn_answer() {
    if get_var("finn_ask") == 0 {
        open_shop("finn");
    }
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

// The elder can't die (the maintainer's rule; the "damage" hook): a hit that would take his last hit point leaves him on
// it, and he is carried home, healed and calm. In the village he is switched off until 7:00 of the next day; the house
// holds a second, hidden elder for that time (named elder_abed: talk, gifts and quests are his).
fn elder_cant_die(m) {
    if m.target_def != "elder" || m.amount <= 0 { return m; }
    // (A second hit before he is gone.)
    if flag("elder_falling") { m.amount = 0; return m; }
    let hp = hp_of(m.target);
    if hp < 0 || m.amount < hp { return m; }
    m.amount = hp - 1;
    set_flag("elder_falling", true);
    elder_falls(m.target);
    m
}

fn elder_falls(name) {
    calm_down(name);
    heal_character(name, npc_stat(name, "hp"));
    if current_map() == "house" {
        say("", "Elder Rowan comes round, none the worse for it.");
        then_call("elder_carried");
    } else {
        say("", "Elder Rowan falls! Neighbours carry him home to recover.");
        set_flag("elder_resting", true);
        set_var("elder_rest_day", day());
        // (Outside a fight he is gone at once. In one, the fight would log a fighter who is just gone as dead: he stops
        // fighting, is at his door and leaves the map as the next round begins.)
        if in_combat() {
            if current_map() == "village" { place(name, 49.0, 25.0); }
            timer_start("elder_carried", 0.5, #{ run: "elder_carried" });
        } else {
            then_call("elder_carried");
        }
    }
}

fn elder_carried() {
    set_flag("elder_falling", false);
    if flag("elder_resting") && current_map() != "house" {
        set_active("elder", false);
    }
}

fn elder_up_again() {
    day() > get_var("elder_rest_day") && hour() >= 7.0
}

// The village's Map enter and 7:00: the elder stays away while he recovers, then takes up his day again.
fn elder_village() {
    if !flag("elder_resting") { return; }
    if elder_up_again() {
        set_flag("elder_resting", false);
        set_active("elder", true);
    } else {
        set_active("elder", false);
    }
}

// The house's Map enter: the second elder is there while he recovers.
fn elder_house() {
    if flag("elder_resting") && !elder_up_again() {
        set_flag("elder_abed", true);
        set_active("elder_abed", true);
    } else if flag("elder_abed") {
        set_flag("elder_abed", false);
        set_active("elder_abed", false);
    }
}
