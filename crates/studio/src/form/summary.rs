//! What a folded row says of its value.

use editor_core::schema;
use serde_json::Value;

/// A few words on what a list entry or group is: its variant, its id, name or first text.
pub(super) fn summary(v: &Value) -> String {
    let short = |s: &str| -> String {
        let line = s.lines().next().unwrap_or("");
        if line.chars().count() > 48 {
            format!("{}…", line.chars().take(48).collect::<String>())
        } else {
            line.to_string()
        }
    };
    match v {
        // A trigger: when it runs and how much it does.
        Value::Object(m) if m.contains_key("on") && m.contains_key("actions") => {
            let n = m["actions"].as_array().map_or(0, Vec::len);
            format!("When: {} · {n} action{}", summary(&m["on"]), if n == 1 { "" } else { "s" })
        }
        // A stop of a daily schedule: when and where ("07:00 at 34, 22", "13:00 in tavern").
        Value::Object(m) if m.get("hour").is_some_and(Value::is_number) && m.get("x").is_some_and(Value::is_number) && m.get("y").is_some_and(Value::is_number) => {
            let minutes = (m["hour"].as_f64().unwrap_or(0.0) * 60.0).round().max(0.0) as u32;
            let text = |k: &str| m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
            let mut s = format!("{:02}:{:02}", minutes / 60, minutes % 60);
            match (text("prop"), text("map")) {
                (Some(prop), map) => s += &format!(" at {prop}{}", map.map(|m| format!(" in {m}")).unwrap_or_default()),
                (None, Some(map)) => s += &format!(" in {map}"),
                (None, None) => s += &format!(" at {}, {}", m["x"], m["y"]),
            }
            if m.get("inside").and_then(Value::as_bool) == Some(true) {
                s += ", inside";
            }
            s
        }
        // A part of a Multiattack, as the SRD would say it: "2 x Grave Strike", "1 x Rend or Sleep Breath", "or: 2 x Longbow".
        Value::Object(m) if m.get("times").is_some_and(Value::is_number) && m.keys().all(|k| ["times", "attacks", "actions", "spells", "way"].contains(&k.as_str())) => {
            let names: Vec<&str> = ["attacks", "actions", "spells"].iter().filter_map(|k| m.get(*k)?.as_array()).flatten().filter_map(Value::as_str).collect();
            let what = if names.is_empty() { "nothing yet".to_string() } else { names.join(" or ") };
            let way = if m.get("way").and_then(Value::as_u64).unwrap_or(0) > 0 { "or: " } else { "" };
            short(&format!("{way}{} x {what}", m["times"]))
        }
        // A patrol: its waypoints and how it goes round them.
        Value::Object(m) if m.get("points").is_some_and(Value::is_array) && m.get("mode").is_some_and(Value::is_string) => {
            let n = m["points"].as_array().map_or(0, Vec::len);
            format!("{n} waypoint{} · {}", if n == 1 { "" } else { "s" }, schema::variant_label(m["mode"].as_str().unwrap_or("")))
        }
        Value::Object(m) => {
            let named = ["name", "id", "title", "label", "item", "def", "text", "spell", "sound", "function"].iter().find_map(|k| m.get(*k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()));
            match named {
                Some(s) => short(s),
                // An enum with data: its variant, and what that says of itself.
                None if m.len() == 1 && m.keys().next().is_some_and(|k| k.starts_with(char::is_uppercase)) => {
                    let (name, data) = m.iter().next().map(|(k, v)| (schema::variant_label(k), summary(v))).unwrap_or_default();
                    if data.is_empty() || data == "none" {
                        name
                    } else {
                        format!("{name}: {data}")
                    }
                }
                // Else its first text that says something ("None" is a choice of nothing, not a
                // name: a feat's prerequisite with a level and a score said "None"), or what of it
                // is set, its numbers and lists: "level 4 · abilities 2 · score 13".
                None => match m.values().filter_map(Value::as_str).find(|s| !s.is_empty() && *s != "None") {
                    Some(s) => short(s),
                    None => m
                        .iter()
                        .filter_map(|(k, x)| {
                            let k = k.replace('_', " ");
                            match x {
                                Value::Number(n) if n.as_f64().is_some_and(|f| f != 0.0) => Some(format!("{k} {n}")),
                                Value::Array(a) if !a.is_empty() => Some(format!("{k} {}", a.len())),
                                _ => None,
                            }
                        })
                        .take(3)
                        .collect::<Vec<_>>()
                        .join(" · "),
                },
            }
        }
        Value::String(s) => short(s),
        Value::Null => "none".into(),
        Value::Array(a) => editor_core::words::count_of(a.len(), "entry"),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(&serde_json::json!({"item": "potion", "count": 2})), "potion");
        assert_eq!(summary(&serde_json::json!({"Dialog": {"speaker": "", "text": "Hello"}})), "Dialog: Hello");
        assert_eq!(summary(&serde_json::json!({"SetUiVisible": {"visible": true}})), "Set ui visible");
        assert_eq!(summary(&Value::Null), "none");
        // A struct with no name: what of it is set, never its "None" (a feat's prerequisite).
        assert_eq!(summary(&serde_json::json!({"level": 4, "abilities": ["Str", "Dex"], "score": 13, "feature": "None"})), "level 4 · abilities 2 · score 13");
        assert_eq!(summary(&serde_json::json!({"level": 0, "feature": "FightingStyle"})), "FightingStyle");
        assert_eq!(summary(&serde_json::json!({"level": 0, "feature": "None"})), "");
        // A schedule's stop: its hour and place, not its facing.
        assert_eq!(summary(&serde_json::json!({"hour": 7.0, "x": 34, "y": 22, "facing": "Up", "inside": false})), "07:00 at 34, 22");
        assert_eq!(summary(&serde_json::json!({"hour": 13.5, "x": 4, "y": 5, "facing": null, "inside": false, "map": "tavern"})), "13:30 in tavern");
        assert_eq!(summary(&serde_json::json!({"hour": 22.0, "x": 4, "y": 5, "inside": true, "prop": "bed"})), "22:00 at bed, inside");
        assert_eq!(summary(&serde_json::json!({"points": [[1, 2], [3, 4]], "mode": "PingPong", "pause": 1.5, "speed": 0.0})), "2 waypoints · Ping pong");
        assert_eq!(summary(&serde_json::json!({"on": {"UseItem": {"item": "potion"}}, "conditions": [], "actions": [1, 2], "once": false})), "When: Use item: potion · 2 actions");
        assert_eq!(summary(&serde_json::json!({"times": 2, "attacks": ["Grave Strike"]})), "2 x Grave Strike");
        assert_eq!(summary(&serde_json::json!({"times": 1, "attacks": [], "actions": ["Bite"], "spells": [], "way": 0})), "1 x Bite");
        assert_eq!(summary(&serde_json::json!({"times": 1, "attacks": ["Rend"], "actions": ["Sleep Breath"]})), "1 x Rend or Sleep Breath");
        assert_eq!(summary(&serde_json::json!({"times": 2, "attacks": ["Longbow"], "way": 1})), "or: 2 x Longbow");
        assert_eq!(summary(&serde_json::json!({"times": 1})), "1 x nothing yet");
        assert_eq!(summary(&serde_json::json!({"on": "Interact", "conditions": [], "actions": [1], "once": false})), "When: Interact · 1 action");
    }
}

#[cfg(test)]
mod ui_tests {
    use egui_kittest::kittest::Queryable;
    use crate::form::tests::form;
    use rustpg_engine::refactor::RefKind;

    /// A struct's row says what of it is set, not its first text: Grappler's prerequisite has a
    /// level and a score (its feature "None" is no name).
    #[test]
    fn a_struct_row_says_what_is_set() {
        let mut h = form(RefKind::Feat, "grappler");
        h.run();
        assert!(h.query_all_by_label("level 4 · abilities 2 · score 13").next().is_some(), "the prerequisite's row says what it needs");
    }

    /// The rows of *Multiattack's parts* say the parts, not how much of them is filled in.
    #[test]
    fn a_multiattacks_rows_say_its_parts() {
        let mut h = form(RefKind::Character, "draconic-spirit");
        h.state_mut().value["stats"]["multiattack_of"].as_array_mut().unwrap().push(serde_json::json!({"times": 2, "attacks": ["Longbow"], "way": 1}));
        h.run();
        for open in ["More of the stat block", "Open Multiattack's parts"] {
            h.get_by_label(open).click_accesskit();
            h.run();
        }
        for row in ["2 x Rend", "1 x Breath Weapon", "or: 2 x Longbow"] {
            assert!(h.query_all_by_label(row).next().is_some(), "no row {row}");
        }
    }
}
