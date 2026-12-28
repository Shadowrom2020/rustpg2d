//! Fields nobody reads: a mistyped name (`heal_dice`) in a file or in what an agent sends, or a newer version's. The game
//! ignores them when it reads a file and a save leaves them out, so the editor says them: the *Problems* list for the project's
//! files ([`Workspace::unknown_field_problems`]), the agent server's tools for what they are given ([`warnings`]).
//!
//! The names are the field schema's (`schema.rs`): a value is walked beside its schema, and a field of a struct the schema doesn't
//! have is unknown; so is a condition that is none of the SRD's, which the game reads as `Any`. Where the schema says nothing (a value of any shape), nothing is said. RON is read into plain data first
//! ([`ron_value`]): RON's own reader into plain data drops the names of enum variants.

use std::collections::HashMap;

use rustpg_engine::refactor::RefKind;
use serde_json::{Map, Value};

use crate::filestamp::FileStamp;
use crate::problems::{Area, Problem, Severity};
use crate::schema::{self, Node, Shape};
use crate::search::Target;
use crate::workspace::Workspace;

/// A field that isn't known, or a condition's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    /// Where it is, from the value looked at: `heal_dice`, `weapon.damge`, `on_use[0].actions[1].GiveItem.itme`.
    pub path: String,
    /// The field (the condition) that may be meant.
    pub near: Option<String>,
    /// The field is known, its value is not: a name that is none of the SRD's conditions.
    pub condition: Option<String>,
}

impl Unknown {
    /// "unknown field `heal_dice` (did you mean `heal`?)".
    pub fn said(&self) -> String {
        let near = self.near.as_ref().map(|n| format!(" (did you mean `{n}`?)")).unwrap_or_default();
        match &self.condition {
            Some(name) => format!("unknown condition `{name}` in `{}`{near}", self.path),
            None => format!("unknown field `{}`{near}", self.path),
        }
    }

    /// What becomes of it: in a file (`given` false), in what a tool was given.
    fn outcome(&self, given: bool) -> &'static str {
        match (self.condition.is_some(), given) {
            (true, _) => "the game reads it as Any",
            (false, true) => "nothing reads it, so it was left out",
            (false, false) => "the game ignores it, and saving leaves it out",
        }
    }
}

/// The unknown fields of `value`, which looks like `node` (data as serde writes it to JSON: a whole value, or a patch of one).
pub fn unknown_fields(node: Node, value: &Value) -> Vec<Unknown> {
    let mut out = Vec::new();
    walk(node, value, "", &mut out);
    out
}

/// What an agent's tool says of the unknown fields in what it was given: a line each, starting with a new line ("" = none).
pub fn warnings(node: Node, value: &Value) -> String {
    unknown_fields(node, value).iter().map(|u| format!("\nWarning: {}: {}", u.said(), u.outcome(true))).collect()
}

/// `value` at `pointer` as a patch of the whole: `/passage/0/fare` with 5 is `{"passage": [{"fare": 5}]}`.
pub fn at_pointer(pointer: &str, value: Value) -> Value {
    pointer.split('/').skip(1).collect::<Vec<_>>().into_iter().rev().fold(value, |v, part| match part.parse::<usize>() {
        Ok(_) => Value::Array(vec![v]),
        Err(_) => Value::Object(Map::from_iter([(part.to_string(), v)])),
    })
}

/// The SRD's conditions (by their names: the schema has another type called `Condition` beside them).
fn of_conditions(variants: &[schema::Variant]) -> bool {
    ["Poisoned", "Unconscious", "Any"].iter().all(|name| variants.iter().any(|v| v.name == *name))
}

fn walk(node: Node, value: &Value, path: &str, out: &mut Vec<Unknown>) {
    // (Only what holds fields somewhere inside is looked at, and names: most of a file is numbers.)
    if !matches!(value, Value::Object(_) | Value::Array(_) | Value::String(_)) {
        return;
    }
    let under = |key: &str| if path.is_empty() { key.to_string() } else { format!("{path}.{key}") };
    match (node.shape(), value) {
        (Shape::Optional(inner), v) => walk(inner, v, path, out),
        (Shape::Choice(variants), Value::String(name)) if of_conditions(&variants) && variants.iter().all(|v| v.name != name) => {
            let small: Vec<String> = variants.iter().map(|v| v.name.to_lowercase()).collect();
            let near = nearest(name, small.iter().map(String::as_str)).and_then(|n| variants.iter().find(|v| v.name.to_lowercase() == n));
            out.push(Unknown { path: path.to_string(), near: near.map(|v| v.name.to_string()), condition: Some(name.clone()) });
        }
        // (A patch may take one variant away and set another: every key that is a variant.)
        (Shape::Choice(variants), Value::Object(m)) => {
            for (name, data) in m {
                if let Some(n) = variants.iter().find(|v| v.name == name).and_then(|v| v.data) {
                    walk(n, data, &under(name), out);
                }
            }
        }
        (Shape::Struct(fields), Value::Object(m)) => {
            // (RON may name the type before its fields: `ItemDef(id: …)`.)
            if let Some((_, data)) = m.iter().next().filter(|(name, data)| m.len() == 1 && data.is_object() && fields.iter().any(|f| f.node.ty == *name) && fields.iter().all(|f| f.key != *name)) {
                return walk(node, data, path, out);
            }
            for (key, v) in m {
                match fields.iter().find(|f| f.key == key) {
                    Some(f) => walk(f.node, v, &under(key), out),
                    None => out.push(Unknown { path: under(key), near: nearest(key, fields.iter().map(|f| f.key)), condition: None }),
                }
            }
        }
        // (A struct in brackets of its own: a type of one unnamed part around it.)
        (Shape::Struct(_), Value::Array(a)) if a.len() == 1 => walk(node, &a[0], path, out),
        (Shape::Map(inner), Value::Object(m)) => m.iter().for_each(|(k, v)| walk(inner, v, &under(k), out)),
        (Shape::List(inner), Value::Array(a)) => a.iter().enumerate().for_each(|(k, v)| walk(inner, v, &format!("{path}[{k}]"), out)),
        (Shape::Fixed(nodes), Value::Array(a)) => nodes.iter().zip(a).enumerate().for_each(|(k, (n, v))| walk(*n, v, &format!("{path}[{k}]"), out)),
        _ => {}
    }
}

/// The known name closest to a mistyped one: a few letters off (`damge`: `damage`), else one whose words the other has
/// (`heal_dice`: `heal`). None: nothing is close.
fn nearest<'a>(wrong: &str, known: impl Iterator<Item = &'a str>) -> Option<String> {
    // (`maxStack`, `max-stack`: as the files write it.)
    let mut plain = String::new();
    for c in wrong.chars() {
        if c.is_uppercase() && !plain.is_empty() && !plain.ends_with('_') {
            plain.push('_');
        }
        plain.extend(if matches!(c, '-' | ' ') { '_' } else { c }.to_lowercase());
    }
    let known: Vec<&str> = known.collect();
    let close = known.iter().map(|k| (letters_off(&plain, k), *k)).min().filter(|(off, k)| *off <= (plain.chars().count().min(k.len()) / 3).max(1) && *off < k.len());
    let words = || {
        let has = |a: &str, b: &str| format!("_{a}_").contains(&format!("_{b}_"));
        known.iter().filter(|k| has(&plain, k) || has(k, &plain)).max_by_key(|k| k.len().min(plain.len())).copied()
    };
    close.map(|(_, k)| k).or_else(words).map(str::to_string)
}

/// How many letters to change, add, take away or swap with the next to make `b` of `a`.
fn letters_off(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut n = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                n = n.min(rows[i - 2][j - 2] + 1);
            }
            row.push(n);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// RON text as plain data, as serde writes the same value to JSON: a struct an object, a variant with data an object of one key,
/// `Some(x)` x, `None` null. None: not RON (loading the file says what is wrong with it).
pub fn ron_value(text: &str) -> Option<Value> {
    let mut r = Ron { s: text, at: 0, depth: 0 };
    r.space();
    while r.eat("#!") {
        r.at += r.rest().find(']')? + 1;
        r.space();
    }
    let v = r.value()?;
    r.space();
    r.rest().is_empty().then_some(v)
}

/// A reader of RON text ([`ron_value`]).
struct Ron<'a> {
    s: &'a str,
    at: usize,
    depth: usize,
}

impl<'a> Ron<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.at..]
    }

    fn eat(&mut self, what: &str) -> bool {
        let there = self.rest().starts_with(what);
        if there {
            self.at += what.len();
        }
        there
    }

    /// Past white space and comments.
    fn space(&mut self) {
        loop {
            self.at += self.rest().len() - self.rest().trim_start().len();
            if self.rest().starts_with("//") {
                self.at += self.rest().find('\n').unwrap_or(self.rest().len());
            } else if self.eat("/*") {
                let mut open = 1;
                while open > 0 && !self.rest().is_empty() {
                    if self.eat("/*") {
                        open += 1;
                    } else if self.eat("*/") {
                        open -= 1;
                    } else {
                        self.at += self.rest().chars().next().map_or(0, char::len_utf8);
                    }
                }
            } else {
                return;
            }
        }
    }

    /// The letters, digits and signs that follow: a name or a number.
    fn token(&mut self, signs: &str) -> &'a str {
        let rest = self.rest();
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || signs.contains(c))).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    /// A name, when one follows.
    fn name(&mut self) -> Option<&'a str> {
        self.eat("r#");
        self.rest().starts_with(|c: char| c.is_alphabetic() || c == '_').then(|| self.token(""))
    }

    /// What stands between brackets, each read by `one`, with commas between.
    fn entries(&mut self, close: &str, one: &mut dyn FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.depth += 1;
        if self.depth > 200 {
            return None;
        }
        loop {
            self.space();
            if self.eat(close) {
                self.depth -= 1;
                return Some(());
            }
            one(self)?;
            self.space();
            if !self.eat(",") && !self.rest().starts_with(close) {
                return None;
            }
        }
    }

    /// What is in round brackets (the opening one read): fields as an object, values as a list.
    fn round(&mut self) -> Option<Value> {
        self.space();
        let start = self.at;
        let fields = self.name().is_some() && {
            self.space();
            self.rest().starts_with(':')
        };
        self.at = start;
        if fields {
            let mut m = Map::new();
            self.entries(")", &mut |r| {
                let key = r.name()?;
                r.space();
                r.eat(":").then_some(())?;
                m.insert(key.to_string(), r.value()?);
                Some(())
            })?;
            return Some(Value::Object(m));
        }
        let mut a = Vec::new();
        self.entries(")", &mut |r| r.value().map(|v| a.push(v)))?;
        Some(Value::Array(a))
    }

    fn value(&mut self) -> Option<Value> {
        self.space();
        if self.eat("(") {
            return self.round();
        }
        if self.eat("[") {
            let mut a = Vec::new();
            self.entries("]", &mut |r| r.value().map(|v| a.push(v)))?;
            return Some(Value::Array(a));
        }
        if self.eat("{") {
            let mut m = Map::new();
            self.entries("}", &mut |r| {
                let key = match r.value()? {
                    Value::String(s) => s,
                    other => other.to_string(),
                };
                r.space();
                r.eat(":").then_some(())?;
                m.insert(key, r.value()?);
                Some(())
            })?;
            return Some(Value::Object(m));
        }
        if let Some(text) = self.text() {
            return text.map(Value::String);
        }
        if self.rest().starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) {
            let n = self.token("+-.");
            return Some(n.parse::<i64>().map(Value::from).or_else(|_| n.parse::<f64>().map(Value::from)).unwrap_or(Value::Null));
        }
        let name = self.name()?;
        let after = self.at;
        self.space();
        if self.eat("(") {
            // (One unnamed value: the value itself; several: a list.)
            let data = match self.round()? {
                Value::Array(mut a) if a.len() == 1 => a.remove(0),
                v => v,
            };
            return Some(if name == "Some" { data } else { Value::Object(Map::from_iter([(name.to_string(), data)])) });
        }
        self.at = after;
        Some(match name {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "None" => Value::Null,
            _ => Value::String(name.to_string()),
        })
    }

    /// A text or a character in quotes, plain or raw, when one follows (Some(None): it doesn't end).
    fn text(&mut self) -> Option<Option<String>> {
        let rest = self.rest();
        let plain = rest.strip_prefix('b').unwrap_or(rest);
        if let Some(raw) = plain.strip_prefix('r') {
            let marks = raw.len() - raw.trim_start_matches('#').len();
            if let Some(inner) = raw[marks..].strip_prefix('"') {
                let close = format!("\"{}", "#".repeat(marks));
                let Some(end) = inner.find(&close) else { return Some(None) };
                self.at = self.s.len() - inner.len() + end + close.len();
                return Some(Some(inner[..end].to_string()));
            }
        }
        let quote = plain.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let inner = &plain[1..];
        let mut out = String::new();
        let mut chars = inner.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                // (An escape's letter as it is: only names are read from texts, and those have none.)
                '\\' => out.extend(chars.next().map(|(_, c)| c)),
                c if c == quote => {
                    self.at = self.s.len() - inner.len() + i + 1;
                    return Some(Some(out));
                }
                c => out.push(c),
            }
        }
        Some(None)
    }
}

/// An unknown field of a file: whose it is, where that leads, and the field.
#[derive(Clone, Debug)]
pub struct InFile {
    pub place: String,
    pub target: Target,
    pub unknown: Unknown,
}

/// The unknown fields of the files as they were read, by file: its time and length, and what it has.
pub type FilesRead = HashMap<String, (FileStamp, Vec<InFile>)>;

/// The unknown fields in a definitions file's text (`defs/items.ron`: a list of `kind`).
pub fn in_definitions(kind: RefKind, text: &str) -> Vec<InFile> {
    let (Some(node), Some(Value::Array(list))) = (schema::of_kind(kind), ron_value(text)) else { return Vec::new() };
    let file = kind.file().unwrap_or_default();
    let mut out = Vec::new();
    for v in &list {
        let v = v.get(node.ty).filter(|inner| inner.is_object()).unwrap_or(v);
        let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
        out.extend(unknown_fields(node, v).into_iter().map(|unknown| InFile { place: format!("{file}.ron, {id}"), target: Target::Def(kind, id.to_string()), unknown }));
    }
    out
}

/// The unknown fields in the text of `project.ron`.
pub fn in_settings(text: &str) -> Vec<InFile> {
    let Some(v) = ron_value(text) else { return Vec::new() };
    unknown_fields(schema::project(), &v).into_iter().map(|unknown| InFile { place: "project.ron".into(), target: Target::Project, unknown }).collect()
}

/// The unknown fields in the objects and settings of map `name` (the RON part of its file, `map::io::load_with_meta`).
pub fn in_map(name: &str, meta: &str) -> Vec<InFile> {
    let Some(mut v) = ron_value(meta) else { return Vec::new() };
    let mut out = Vec::new();
    let mut objects = |key: &str, node: Node, who: &dyn Fn(u32, &Value) -> (String, Target)| {
        let Some(Value::Array(list)) = v.as_object_mut().and_then(|m| m.remove(key)) else { return };
        for o in &list {
            let (place, target) = who(o.get("uid").and_then(Value::as_u64).unwrap_or(0) as u32, o);
            out.extend(unknown_fields(node, o).into_iter().map(|unknown| InFile { place: place.clone(), target: target.clone(), unknown }));
        }
    };
    let text = |o: &Value, key: &str| o.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    objects("entities", schema::entity(), &|uid, o| (format!("map {name}: entity {uid} ({})", text(o, "def")), Target::Entity(name.into(), uid)));
    objects("zones", schema::zone(), &|uid, o| (format!("map {name}: zone {}", text(o, "name")), Target::Zone(name.into(), uid)));
    out.extend(unknown_fields(schema::map_file(), &v).into_iter().map(|unknown| InFile { place: format!("map {name}"), target: Target::Map(name.into()), unknown }));
    out
}

impl Workspace {
    /// The unknown fields of `project.ron`, the definitions and the maps, as warnings. A file is read again only when it changed.
    pub(crate) fn unknown_field_problems(&mut self, out: &mut Vec<Problem>) {
        let files = std::iter::once(("project.ron".to_string(), None)).chain(RefKind::DEFS.into_iter().filter_map(|k| Some((format!("defs/{}.ron", k.file()?), Some(k)))));
        for (file, kind) in files {
            let path = self.project.root.join(&file);
            if self.problems.unknown_fields.get_mut(&file).is_none_or(|(s, _)| !s.still_kept(&path)) {
                let stamp = FileStamp::of(&path);
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let found = match kind {
                    Some(k) => in_definitions(k, &text),
                    None => in_settings(&text),
                };
                self.problems.unknown_fields.insert(file.clone(), (stamp, found));
            }
            let area = if kind.is_some() { Area::Definitions } else { Area::Project };
            // (An entry that couldn't be read is said as such, with its file.)
            let read = |f: &&InFile| !matches!(&f.target, Target::Def(k, id) if !self.project.db.has(*k, id));
            out.extend(self.problems.unknown_fields[&file].1.iter().filter(read).map(|f| problem(area, f)));
        }
        out.extend(self.problems.unknown_map_fields().map(|f| problem(Area::Maps, f)));
    }
}

fn problem(area: Area, f: &InFile) -> Problem {
    // (The same words at the end of each: the list folds many of a kind, `Problem::kind`.)
    Problem { severity: Severity::Warning, area, place: f.place.clone(), text: format!("{}: {}", f.unknown.said(), f.unknown.outcome(false)), target: f.target.clone() }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use serde_json::json;

    fn said(list: &[InFile]) -> Vec<String> {
        list.iter().map(|f| format!("{}: {}", f.place, f.unknown.said())).collect()
    }

    /// RON read as plain data is what serde writes of the same value to JSON, whatever way the file is written in.
    #[test]
    fn ron_reads_as_plain_data() {
        let text = r##"#![enable(implicit_some)]
            [ // a comment, with "quotes" and (brackets
              ItemDef(id: "a \"b\"", n: -1.5, /* /* nested */ */ list: [1, 0x10,], some: Some((x: true)), none: None, unit: Interact,),
              (tuple: (1, 2), one: Talk("mira"), named: GiveItem(item: "x"), two: Move(1, 'c'), map: {"k": [], 3: "v"}, raw: r#"a "quoted" \ one"#, r#type: 1),
            ]"##;
        let v = ron_value(text).unwrap();
        assert_eq!(v[0], json!({"ItemDef": {"id": "a \"b\"", "n": -1.5, "list": [1, null], "some": {"x": true}, "none": null, "unit": "Interact"}}));
        assert_eq!(v[1], json!({"tuple": [1, 2], "one": {"Talk": "mira"}, "named": {"GiveItem": {"item": "x"}}, "two": {"Move": [1, "c"]}, "map": {"k": [], "3": "v"}, "raw": "a \"quoted\" \\ one", "type": 1}));
        for broken in ["(a: 1", "[1 2]", "(a: \"x)", "", "(a: 1) b"] {
            assert_eq!(ron_value(broken), None, "{broken}");
        }
    }

    /// A mistyped name is found where it stands, with the name that is meant; variants written either way and what
    /// holds anything are no mistakes.
    #[test]
    fn mistyped_fields_are_found_where_they_stand() {
        let items = r#"[
            (id: "potion", name: "Potion", heal_dice: "2d4", max_stak: 5, on_use: [(on: Interact, actions: [GiveItem(itme: "x", count: 1), Dialog((speaker: "", text: ""))])]),
            (id: "sword", name: "Sword", weapon: Some((propertys: [], long: true, dice: "1d8"))),
        ]"#;
        assert_eq!(
            said(&in_definitions(RefKind::Item, items)),
            [
                "items.ron, potion: unknown field `heal_dice`",
                "items.ron, potion: unknown field `max_stak` (did you mean `max_stack`?)",
                "items.ron, potion: unknown field `on_use[0].actions[0].GiveItem.itme` (did you mean `item`?)",
                "items.ron, sword: unknown field `weapon.propertys` (did you mean `properties`?)"
            ]
        );
        assert_eq!(said(&in_definitions(RefKind::Character, r#"[(id: "elm", name: "Elm", combatant: true, stats: Some((template: "guard", hitpoints: 3)))]"#)).len(), 1);
        assert_eq!(said(&in_settings("(name: \"x\", start_mpa: \"village\")")), ["project.ron: unknown field `start_mpa` (did you mean `start_map`?)"]);
        assert!(in_settings("(name: ").is_empty(), "what isn't RON is said by loading it");
    }

    #[test]
    fn the_name_that_is_meant_is_found() {
        let near = |wrong: &str| nearest(wrong, ["heal", "max_stack", "damage", "on_use", "id"].into_iter());
        assert_eq!(near("heal_dice").as_deref(), Some("heal"));
        assert_eq!(near("maxStack").as_deref(), Some("max_stack"));
        assert_eq!(near("stack").as_deref(), Some("max_stack"));
        assert_eq!(near("dmaage").as_deref(), Some("damage"));
        assert_eq!(near("weather"), None);
        assert_eq!(near("xy"), None);
    }

    #[test]
    fn a_pointer_is_a_patch_of_the_whole() {
        assert_eq!(at_pointer("/passage/0/fare", json!(5)), json!({"passage": [{"fare": 5}]}));
        assert_eq!(at_pointer("/name", json!("x")), json!({"name": "x"}));
    }

    /// A project of its own under the temp folder, with one item (`potion`).
    fn project(name: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-unknown-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.new_def(RefKind::Item, "potion").unwrap();
        ws.save_all().unwrap();
        (dir, ws)
    }

    fn unknown_problems(ws: &mut Workspace) -> Vec<String> {
        ws.refresh_problems();
        ws.problems.list.iter().filter(|p| p.text.contains("unknown field")).map(|p| p.line()).collect()
    }

    /// *Check the project*: a new project has none; a definition with a mistyped field gives one, which leads to it, and is gone
    /// once the file has it no more.
    #[test]
    fn a_mistyped_field_is_one_problem() {
        let (dir, mut ws) = project("problem");
        assert_eq!(unknown_problems(&mut ws), Vec::<String>::new());
        let path = dir.join("defs/items.ron");
        let good = std::fs::read_to_string(&path).unwrap();
        assert!(good.contains("id: \"potion\""), "{good}");
        std::fs::write(&path, good.replacen("id: \"potion\"", "heal_dice: \"2d4\", id: \"potion\"", 1)).unwrap();
        let said = unknown_problems(&mut ws);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("items.ron, potion: unknown field `heal_dice`"), "{said:?}");
        let p = ws.problems.list.iter().find(|p| p.text.contains("heal_dice")).unwrap();
        assert_eq!((p.severity, p.area, &p.target), (Severity::Warning, Area::Definitions, &Target::Def(RefKind::Item, "potion".into())));
        std::fs::write(&path, good).unwrap();
        assert_eq!(unknown_problems(&mut ws), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The objects of a map: whose field it is.
    #[test]
    fn a_maps_objects_are_looked_at() {
        let meta = r#"(entities: [(uid: 4, kind: Prop, def: "chest", x: 1.0, y: 2.0, statee: "open")], zones: [(uid: 5, name: "gate", x: 0, y: 0, w: 1, h: 1, kind: Portal(target_map: "a", target_spwan: "b"))], musik: "x", triggers: [])"#;
        assert_eq!(
            said(&in_map("glen", meta)),
            [
                "map glen: entity 4 (chest): unknown field `statee` (did you mean `state`?)",
                "map glen: zone gate: unknown field `kind.Portal.target_spwan` (did you mean `target_spawn`?)",
                "map glen: unknown field `musik` (did you mean `music`?)"
            ]
        );
    }

    /// The agent server's tools name the unknown fields of what they are given, and still do the rest.
    #[test]
    fn the_agents_tools_name_unknown_fields() {
        use crate::mcp::{exec::Reply, tools::*};
        let (dir, mut ws) = project("tools");
        let said = |r: Result<Reply, String>| match r {
            Ok(Reply::Text(s)) => s,
            Ok(_) => panic!("no text"),
            Err(e) => panic!("{e}"),
        };
        let upsert = |ws: &mut Workspace, def: Value| said(ws.mcp_upsert_def(UpsertDefParams { kind: "items".into(), def, merge: Some(true) }));
        let r = upsert(&mut ws, json!({"id": "potion", "name": "Potion", "max_stak": 5}));
        assert!(r.contains("unknown field `max_stak` (did you mean `max_stack`?)"), "{r}");
        assert_eq!(ws.project.db.item("potion").unwrap().name, "Potion");
        let r = upsert(&mut ws, json!({"id": "potion", "max_stack": 5}));
        assert!(!r.contains("unknown"), "{r}");
        let r = said(ws.mcp_set_project_config(PatchParams { patch: json!({"nmae": "Glen"}) }));
        assert!(r.contains("unknown field `nmae` (did you mean `name`?)"), "{r}");
        let map = ws.project.config.start_map.clone();
        let r = said(ws.mcp_set_map_settings(MapSettingsParams { map: Some(map.clone()), patch: json!({"fogg": true}) }));
        assert!(r.contains("unknown field `fogg` (did you mean `fog`?)"), "{r}");
        let r = said(ws.mcp_add_trigger(AddTriggerParams { map: Some(map.clone()), owner: json!({"map": true}), trigger: json!({"on": "MapEnter", "actions": [{"SetFlag": {"name": "a", "value": true, "vlaue": 1}}]}) }));
        assert!(r.contains("unknown field `actions[0].SetFlag.vlaue` (did you mean `value`?)"), "{r}");
        let uid = ws.doc.as_ref().unwrap().map.zones[0].uid;
        let r = said(ws.mcp_update_zone(UpdateParams { map: Some(map), uid, patch: json!({"w": 1, "with": 2}) }));
        assert!(r.contains("unknown field `with`"), "{r}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No field of the engine's types is read under a second name or flattened: the schema wouldn't hold it, and it would be said
    /// to be unknown.
    #[test]
    fn a_field_has_one_name() {
        fn sources(dir: &Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() {
                    sources(&f, out);
                } else if f.extension().is_some_and(|e| e == "rs") {
                    out.push(std::fs::read_to_string(f).unwrap());
                }
            }
        }
        let mut files = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/src"), &mut files);
        for src in &files {
            assert!(!src.contains(concat!("serde(", "flatten")), "a flattened field: its fields belong to the struct around it, which the schema must show");
            assert!(!src.contains(concat!("alias", " = \"")), "a field with a second name");
        }
    }

    /// A condition that is none of the SRD's: said with the one that is meant, wherever a condition is named.
    #[test]
    fn a_mistyped_condition_is_said() {
        let items = r#"[
            (id: "dagger", name: "Dagger", weapon: Some((dice: "1d4", effect: Some((condition: Some(Posioned), seconds: 6.0))))),
            (id: "good", name: "Good", weapon: Some((dice: "1d4", effect: Some((condition: Some(Poisoned)))))),
        ]"#;
        let found = in_definitions(RefKind::Item, items);
        assert_eq!(said(&found), ["items.ron, dagger: unknown condition `Posioned` in `weapon.effect.condition` (did you mean `Poisoned`?)"]);
        assert!(problem(Area::Definitions, &found[0]).text.ends_with(": the game reads it as Any"));
        assert_eq!(serde_json::from_value::<rustpg_engine::srd::Condition>(json!("Prone")).unwrap(), rustpg_engine::srd::Condition::Prone, "an agent's JSON");
        let given = json!({"weapon": {"effect": {"condition": "Prne"}}});
        assert!(warnings(schema::of_kind(RefKind::Item).unwrap(), &given).ends_with("unknown condition `Prne` in `weapon.effect.condition` (did you mean `Prone`?): the game reads it as Any"));
    }

    /// A definitions' file written twice within a step of the clock, as long the second time: the list has what it holds now.
    #[test]
    fn a_file_written_again_at_once_is_read_again() {
        crate::filestamp::tests::coarse_clock();
        let dir = std::env::temp_dir().join(format!("rustpg_unknown_again_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let file = dir.join("defs/items.ron");
        std::fs::write(&file, "[(id: \"pebble\", name: \"P\", wieght: 1.0)]").unwrap();
        ws.project.reload().unwrap();
        let list = |ws: &mut Workspace| {
            let mut out = Vec::new();
            ws.unknown_field_problems(&mut out);
            out.into_iter().map(|p| p.text).collect::<Vec<_>>().join("\n")
        };
        let before = list(&mut ws);
        assert!(before.contains("wieght"), "{before}");
        crate::filestamp::tests::rewrite_at_once(&file, b"[(id: \"pebble\", name: \"P\", weihgt: 1.0)]");
        let after = list(&mut ws);
        assert!(after.contains("weihgt") && !after.contains("wieght"), "{after}");
        crate::filestamp::tests::rewrite_at_once(&file, b"[(id: \"pebble\", name: \"P\", weight: 1.0)]");
        assert_eq!(list(&mut ws), "", "mended: gone from the list");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
