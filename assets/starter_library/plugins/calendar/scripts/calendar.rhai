// Calendar plugin: the date as the text variable calendar_text (its HUD line shows it).
// The map_enter hook starts it; its common event "calendar_tick" refreshes it every two seconds
// while the flag calendar_on is set (midnight passes, sleeping skips days).

fn calendar_enter(m) {
    set_flag("calendar_on", true);
    calendar_update();
}

// Another language chosen in the options: the names in it at once (not only at the next tick).
fn calendar_language(m) {
    if flag("calendar_on") {
        calendar_update();
    }
}

// The names of a comma-separated parameter (empty parts left out), in the player's language
// (text() looks each one up in the game's translation); without any, the fallback's.
fn calendar_names(param, fallback) {
    let names = [];
    let list = plugin_param("calendar", param);
    if type_of(list) != "string" || list == "" {
        return fallback;
    }
    for part in list.split(",") {
        let n = part;
        n.trim();
        if n != "" {
            names.push(text(n));
        }
    }
    if names.is_empty() {
        return fallback;
    }
    names
}

fn calendar_update() {
    let per = plugin_param("calendar", "days_per_season");
    if type_of(per) == "f64" {
        per = per.to_int();
    }
    if type_of(per) != "i64" || per < 1 {
        per = 28;
    }
    // (The names it comes with, written out: translation templates take them from here.)
    let seasons = calendar_names("seasons", [text("Spring"), text("Summer"), text("Autumn"), text("Winter")]);
    let weekdays = calendar_names("weekdays", [text("Moonday"), text("Tideday"), text("Windday"), text("Thunderday"), text("Fireday"), text("Starday"), text("Sunday")]);
    let d = day();
    let season = seasons[(d / per) % seasons.len()];
    let weekday = weekdays[d % weekdays.len()];
    let line = weekday + ", " + season + " " + (d % per + 1);
    if plugin_param("calendar", "show_year") == true {
        line += ", " + text("year") + " " + (d / (per * seasons.len()) + 1);
    }
    set_text("calendar_text", line);
}
