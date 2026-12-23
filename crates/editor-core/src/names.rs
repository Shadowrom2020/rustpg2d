//! The names a game makes up as it goes: flags, variables and text variables. Where each is
//! set and where it is read, in every definition, on every map and in the scripts, and a
//! rename that follows one through all of them.
//!
//! They are found by what the field schema says of a field (`schema::names`: the *Set flag*
//! action's name, a condition's variable, a common event's flag…), so a new field that holds
//! one is found once the schema's table names it; in scripts by the script API's argument
//! kinds.

use std::path::PathBuf;

use rustpg_engine::map::Map;
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

use crate::history::Extra;
use crate::search::Target;
use crate::schema::{self, Node};
use crate::workspace::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameKind {
    Flag,
    /// A number.
    Variable,
    /// A text variable (a name the player typed, shown by `{name}` in texts).
    Text,
    /// A faction's id (the World page's table of factions renames one through here; it isn't
    /// on the Flags and variables page: [`Workspace::survey_names`] leaves factions out).
    Faction,
}

impl NameKind {
    pub const ALL: [NameKind; 3] = [NameKind::Flag, NameKind::Variable, NameKind::Text];

    pub fn label(self) -> &'static str {
        match self {
            NameKind::Flag => "flag",
            NameKind::Variable => "variable",
            NameKind::Text => "text variable",
            NameKind::Faction => "faction",
        }
    }

    /// The word it is noted under in `editor/meta.ron` (`flag:met_elder`).
    pub fn key(self) -> &'static str {
        match self {
            NameKind::Flag => "flag",
            NameKind::Variable => "variable",
            NameKind::Text => "text",
            NameKind::Faction => "faction",
        }
    }

    pub fn parse(s: &str) -> Option<NameKind> {
        NameKind::ALL.into_iter().find(|k| k.key() == s || k.label() == s || (s == "var" && *k == NameKind::Variable))
    }
}

/// What a place does with a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Set,
    Read,
    /// Named without saying which (a field the schema knows as a flag or variable outside
    /// actions and conditions).
    Used,
}

/// One place a name stands.
#[derive(Clone, Debug, PartialEq)]
pub struct NameUse {
    pub how: How,
    /// The place in words: "Character Elder", "village: guard", "main.rhai:12".
    pub place: String,
    /// Where *Go there* leads.
    pub target: Target,
}

/// A flag, a variable or a text variable with every place it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub kind: NameKind,
    pub name: String,
    pub uses: Vec<NameUse>,
}

impl Named {
    pub fn count(&self, how: How) -> usize {
        self.uses.iter().filter(|u| u.how == how).count()
    }

    /// Set somewhere and never read, or read and never set: likely a slip of the pen.
    pub fn warning(&self) -> Option<&'static str> {
        match (self.count(How::Set), self.count(How::Read), self.count(How::Used)) {
            (_, _, used) if used > 0 => None,
            (0, _, _) => Some("read, but nothing sets it"),
            (_, 0, _) => Some("set, but nothing reads it"),
            _ => None,
        }
    }
}

/// What the field at `site` holds, if it is one of these names, and what it does with it.
fn of_site(site: &str) -> Option<(NameKind, How)> {
    let key = site.rsplit('.').next().unwrap_or("");
    let kind = match schema::names(site, key)? {
        schema::Names::Flag => NameKind::Flag,
        schema::Names::Variable if matches!(site, "Action.InputText.var" | "Cond.TextVar.name") => NameKind::Text,
        schema::Names::Variable => NameKind::Variable,
        schema::Names::Faction => NameKind::Faction,
        _ => return None,
    };
    let how = if site.starts_with("Action.") {
        How::Set
    } else if site.starts_with("Cond.") {
        How::Read
    } else {
        // A common event runs while its flag is set.
        How::Read
    };
    Some((kind, how))
}

/// The names in `value` (of the shape `node`): (kind, how, name, JSON pointer).
fn names_in(node: Node, value: &Value) -> Vec<(NameKind, How, String, String)> {
    let mut out = Vec::new();
    schema::texts(node, value, &mut |site, pointer, text| {
        if let (Some((kind, how)), false) = (of_site(site), text.is_empty()) {
            out.push((kind, how, text.to_string(), pointer.to_string()));
        }
    });
    out
}

/// The `{name}` placeholders of a text a player reads (`WorldState::expand_text`): each name
/// with the bytes of `{name}`. Not `{player}` and `{self}` (filled in by the game), nor what
/// isn't a plain name (`{sir|madam}`, `{item:coin}`, `{c:gold}`, `{/c}`).
pub fn placeholders(text: &str) -> Vec<(String, (usize, usize))> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find('{').map(|i| i + from) {
        let Some(j) = text[i + 1..].find('}').map(|j| j + i + 1) else { break };
        let inner = &text[i + 1..j];
        // (A brace inside: the outer one opens no placeholder; look again from the inner one.)
        if let Some(k) = inner.rfind('{') {
            from = i + 1 + k;
            continue;
        }
        if !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || c == '_') && !matches!(inner, "player" | "self") {
            out.push((inner.to_string(), (i, j + 1)));
        }
        from = j + 1;
    }
    out
}

/// The text variables known by name: what a placeholder of that name shows.
pub(crate) type TextNames = std::collections::BTreeSet<String>;

/// What a placeholder shows: a text variable's text when there is one of that name, else a
/// variable's number (as the game fills it in).
fn placeholder_kind(name: &str, texts: &TextNames) -> NameKind {
    if texts.contains(name) {
        NameKind::Text
    } else {
        NameKind::Variable
    }
}

/// Whether a field holds code rather than a text players read (its braces are Rhai's).
fn is_code(site: &str) -> bool {
    matches!(site.rsplit('.').next().unwrap_or(""), "code" | "script" | "source")
}

/// The placeholders in the texts of `value` (of the shape `node`): (name, JSON pointer).
fn placeholders_in(node: Node, value: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    schema::texts(node, value, &mut |site, pointer, text| {
        if text.contains('{') && !is_code(site) {
            out.extend(placeholders(text).into_iter().map(|(name, _)| (name, pointer.to_string())));
        }
    });
    out
}

/// `text` with every `{old}` placeholder written `{new}`, and how many there were.
fn rename_placeholders(text: &str, old: &str, new: &str) -> (String, usize) {
    let hits: Vec<(usize, usize)> = placeholders(text).into_iter().filter(|(n, _)| n == old).map(|(_, span)| span).collect();
    let mut out = text.to_string();
    for (a, b) in hits.iter().rev() {
        out.replace_range(*a..*b, &format!("{{{new}}}"));
    }
    (out, hits.len())
}

/// Renames in a JSON value: the fields that hold the name and, when `texts` makes the name of
/// that kind, the `{old}` placeholders in its texts. Returns how many places changed.
fn rename_in(node: Node, value: &mut Value, kind: NameKind, old: &str, new: &str, texts: &TextNames) -> usize {
    let places: Vec<String> = names_in(node, value).into_iter().filter(|(k, _, name, _)| *k == kind && name == old).map(|(.., p)| p).collect();
    for p in &places {
        if let Some(v) = value.pointer_mut(p) {
            *v = Value::String(new.to_string());
        }
    }
    let mut n = places.len();
    if kind != NameKind::Flag && placeholder_kind(old, texts) == kind {
        let mut held: Vec<String> = placeholders_in(node, value).into_iter().filter(|(name, _)| name == old).map(|(_, p)| p).collect();
        held.dedup();
        for p in held {
            if let Some(Value::String(s)) = value.pointer_mut(&p) {
                let (text, k) = rename_placeholders(s, old, new);
                *s = text;
                n += k;
            }
        }
    }
    n
}

/// What a script function's argument `arg` does with which kind of name.
fn of_call(func: &str, arg: usize) -> Option<(NameKind, How)> {
    use rustpg_engine::script_api::{arg_kinds, Arg};
    match (func, arg) {
        ("get_text", 0) => return Some((NameKind::Text, How::Read)),
        ("set_text", 0) | ("input_text", 1) => return Some((NameKind::Text, How::Set)),
        _ => {}
    }
    let kind = arg_kinds(func, arg).find_map(|a| match a {
        Arg::Flag => Some(NameKind::Flag),
        Arg::Var => Some(NameKind::Variable),
        Arg::Faction => Some(NameKind::Faction),
        _ => None,
    })?;
    let how = if matches!(func, "flag" | "get_var" | "standing" | "faction_of") { How::Read } else { How::Set };
    Some((kind, how))
}

/// A name in a script: (kind, how, name, the literal's bytes with its quotes, line).
type InScript = (NameKind, How, String, (usize, usize), usize);

/// The names in a script.
fn names_in_script(src: &str) -> Vec<InScript> {
    rustpg_engine::script_refs::string_args(src).into_iter().filter(|a| !a.value.is_empty()).filter_map(|a| of_call(&a.func, a.arg).map(|(k, h)| (k, h, a.value, a.span, a.line))).collect()
}

/// The placeholders in a script's string arguments (a line `say` shows): (name, the
/// placeholder's bytes in the script, line).
fn placeholders_in_script(src: &str) -> Vec<(String, (usize, usize), usize)> {
    let mut out = Vec::new();
    for a in rustpg_engine::script_refs::string_args(src).into_iter().filter(|a| a.value.contains('{')) {
        // (The literal's text starts after its quote: its placeholders are where they are in it.)
        let Some(raw) = src.get(a.span.0 + 1..a.span.1.saturating_sub(1)) else { continue };
        out.extend(placeholders(raw).into_iter().map(|(name, (x, y))| (name, (a.span.0 + 1 + x, a.span.0 + 1 + y), a.line)));
    }
    out
}

/// Renames in a script's text (`texts`: the known text variables, for its placeholders).
/// Returns the new text and the lines changed.
fn rename_in_script(src: &str, kind: NameKind, old: &str, new: &str, texts: &TextNames) -> (String, Vec<usize>) {
    let mut hits: Vec<((usize, usize), usize, String)> = names_in_script(src).into_iter().filter(|(k, _, name, ..)| *k == kind && name == old).map(|(.., span, line)| (span, line, format!("\"{new}\""))).collect();
    if kind != NameKind::Flag && placeholder_kind(old, texts) == kind {
        hits.extend(placeholders_in_script(src).into_iter().filter(|(name, ..)| name == old).map(|(_, span, line)| (span, line, format!("{{{new}}}"))));
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.0 .0));
    let mut text = src.to_string();
    for ((a, b), _, with) in &hits {
        text.replace_range(*a..*b, with);
    }
    let mut lines: Vec<usize> = hits.iter().map(|h| h.1).collect();
    lines.sort_unstable();
    lines.dedup();
    (text, lines)
}

/// A name found somewhere: what kind it is and what is done with it (`None`: a `{name}`
/// placeholder, read as a text variable or a variable once every place is known), the name,
/// the place in words, where it is.
type Found = (Option<(NameKind, How)>, String, String, Target);

/// The names in `value` (of the shape `node`) and its placeholders, at one place.
fn found_in(node: Node, value: &Value, place: &str, target: &Target) -> Vec<Found> {
    let named = names_in(node, value).into_iter().map(|(k, h, n, _)| (Some((k, h)), n));
    let held = placeholders_in(node, value).into_iter().map(|(n, _)| (None, n));
    named.chain(held).map(|(kh, n)| (kh, n, place.to_string(), target.clone())).collect()
}

/// The names on a map.
fn names_on_map(map: &Map) -> Vec<Found> {
    let mut out = Vec::new();
    let name = &map.name;
    if let Ok(v) = serde_json::to_value(rustpg_engine::map::MapSettings::of(map)) {
        out.extend(found_in(schema::map_settings(), &v, &format!("{name}: the map's own events"), &Target::MapTriggers(name.clone())));
    }
    for e in &map.entities {
        let Ok(v) = serde_json::to_value(e) else { continue };
        let who = if e.name.is_empty() { e.def.clone() } else { e.name.clone() };
        out.extend(found_in(schema::entity(), &v, &format!("{name}: {who}"), &Target::Entity(name.clone(), e.uid)));
    }
    for z in &map.zones {
        let Ok(v) = serde_json::to_value(z) else { continue };
        out.extend(found_in(schema::zone(), &v, &format!("{name}: zone {}", z.name), &Target::Zone(name.clone(), z.uid)));
    }
    out
}

/// Renames on a map. Returns how many places changed.
fn rename_on_map(map: &mut Map, kind: NameKind, old: &str, new: &str, texts: &TextNames) -> usize {
    let mut n = 0;
    if let Ok(mut v) = serde_json::to_value(rustpg_engine::map::MapSettings::of(map)) {
        let k = rename_in(schema::map_settings(), &mut v, kind, old, new, texts);
        if let (true, Ok(settings)) = (k > 0, serde_json::from_value::<rustpg_engine::map::MapSettings>(v)) {
            settings.apply(map);
            n += k;
        }
    }
    for e in &mut map.entities {
        let Ok(mut v) = serde_json::to_value(&*e) else { continue };
        let k = rename_in(schema::entity(), &mut v, kind, old, new, texts);
        if let (true, Ok(new)) = (k > 0, serde_json::from_value(v)) {
            *e = new;
            n += k;
        }
    }
    for z in &mut map.zones {
        let Ok(mut v) = serde_json::to_value(&*z) else { continue };
        let k = rename_in(schema::zone(), &mut v, kind, old, new, texts);
        if let (true, Ok(new)) = (k > 0, serde_json::from_value(v)) {
            *z = new;
            n += k;
        }
    }
    n
}

/// A name may hold what an id may, and dots (`quest.stage`).
pub fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

impl Workspace {
    /// The definitions that can hold names, as (kind, id, JSON).
    fn defs_with_names(&self) -> Vec<(RefKind, String, Value)> {
        let mut out = Vec::new();
        for kind in RefKind::ALL.iter().copied().filter(|k| schema::of_kind(*k).is_some()) {
            for (id, _) in crate::defs::list(&self.project.db, kind) {
                if let Some(v) = self.def_value(kind, &id) {
                    out.push((kind, id, v));
                }
            }
        }
        out
    }

    /// Every map as it is now: the open ones as they are being worked on, the others from
    /// their files.
    fn maps_now(&self) -> Vec<Map> {
        self.maps
            .iter()
            .filter_map(|name| match self.open_maps().into_iter().find(|d| d.map.name == *name) {
                Some(doc) => Some(doc.map.clone()),
                None => self.project.load_map(name).ok(),
            })
            .collect()
    }

    /// Every flag, variable and text variable of the project with the places it stands:
    /// flags first, each kind by name.
    pub fn survey_names(&self) -> Vec<Named> {
        self.survey_all().into_iter().filter(|n| n.kind != NameKind::Faction).collect()
    }

    /// Every place a faction's id stands (definitions, maps, scripts, plugins; not the
    /// settings' own list of factions).
    pub fn faction_uses(&self, id: &str) -> Vec<NameUse> {
        self.survey_all().into_iter().find(|n| n.kind == NameKind::Faction && n.name == id).map_or(Vec::new(), |n| n.uses)
    }

    /// [`Self::survey_names`] with the factions.
    fn survey_all(&self) -> Vec<Named> {
        let mut all: std::collections::BTreeMap<(NameKind, String), Vec<NameUse>> = std::collections::BTreeMap::new();
        let mut found: Vec<Found> = Vec::new();
        for (kind, id, value) in self.defs_with_names() {
            let Some(node) = schema::of_kind(kind) else { continue };
            let label = value.get("name").or_else(|| value.get("title")).and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(&id).to_string();
            found.extend(found_in(node, &value, &format!("{} {label}", kind.label()), &Target::Def(kind, id.clone())));
        }
        for map in self.maps_now() {
            found.extend(names_on_map(&map));
        }
        for f in self.project.script_files() {
            let Ok(src) = std::fs::read_to_string(&f) else { continue };
            let file = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            let at = |span: (usize, usize)| Target::Script(f.clone(), src[..span.0.min(src.len())].chars().count());
            for (k, how, name, span, line) in names_in_script(&src) {
                found.push((Some((k, how)), name, format!("{file}:{line}"), at(span)));
            }
            for (name, span, line) in placeholders_in_script(&src) {
                found.push((None, name, format!("{file}:{line}"), at(span)));
            }
        }
        found.extend(self.names_in_plugins().into_iter().map(|(k, how, name, place, target)| (Some((k, how)), name, place, target)));
        // A placeholder reads a text variable when one of that name is set or read anywhere,
        // else a variable (as the game fills it in).
        let texts: TextNames = found.iter().filter(|f| matches!(f.0, Some((NameKind::Text, _)))).map(|f| f.1.clone()).collect();
        for (kh, name, place, target) in found {
            let (kind, how) = kh.unwrap_or_else(|| (placeholder_kind(&name, &texts), How::Read));
            all.entry((kind, name)).or_default().push(NameUse { how, place, target });
        }
        all.into_iter().map(|((kind, name), uses)| Named { kind, name, uses }).collect()
    }

    /// The text variables of the project by name (what a `{name}` placeholder of that name shows).
    fn text_names(all: &[Named]) -> TextNames {
        all.iter().filter(|n| n.kind == NameKind::Text).map(|n| n.name.clone()).collect()
    }

    /// The names in the project's enabled plugins, as the game adds them: their scripts, and
    /// their definitions the project doesn't have one of its own of. (Kind, how, name, the place
    /// in words, where it is.)
    fn names_in_plugins(&self) -> Vec<(NameKind, How, String, String, Target)> {
        let mut out = Vec::new();
        let (plugins, _) = rustpg_engine::plugins::enabled(&self.project);
        for (id, _) in plugins {
            let dir = rustpg_engine::plugins::plugin_dir(&self.project.root, &id);
            for f in rustpg_engine::project::script_files_in(&dir.join("scripts")) {
                let Ok(src) = std::fs::read_to_string(&f) else { continue };
                let file = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                for (k, how, name, span, line) in names_in_script(&src) {
                    out.push((k, how, name, format!("plugin {id}: {file}:{line}"), Target::Script(f.clone(), src[..span.0.min(src.len())].chars().count())));
                }
            }
            let Ok(db) = rustpg_engine::plugins::plugin_defs(&dir, &format!("{}/{id}", rustpg_engine::plugins::PLUGINS_DIR)) else { continue };
            for kind in RefKind::ALL.iter().copied() {
                let Some(node) = schema::of_kind(kind) else { continue };
                for (def, _) in crate::defs::list(&db, kind) {
                    // (The project's own of that id is the one the game plays.)
                    if self.project.db.has(kind, &def) {
                        continue;
                    }
                    let Some(value) = crate::defs::value_of(&db, kind, &def) else { continue };
                    for (k, how, name, _) in names_in(node, &value) {
                        out.push((k, how, name, format!("plugin {id}: {} {def}", kind.label()), Target::Setting("/plugins".into())));
                    }
                }
            }
        }
        out
    }

    /// What the creator noted about a name ("" = nothing).
    pub fn name_note(&self, kind: NameKind, name: &str) -> &str {
        self.meta.assets.get(&format!("{}:{name}", kind.key())).map_or("", |m| m.notes.as_str())
    }

    /// Notes something about a name: a step of the history, written at once.
    pub fn set_name_note(&mut self, kind: NameKind, name: &str, note: &str) -> bool {
        let before = self.meta.clone();
        let key = format!("{}:{name}", kind.key());
        if note.trim().is_empty() {
            self.meta.assets.remove(&key);
        } else {
            self.meta.assets.entry(key).or_default().notes = note.to_string();
        }
        if self.meta == before {
            return false;
        }
        self.db_hist.record(Extra::Meta(Box::new(before)));
        self.begin_unnamed(&format!("Note on the {} {name}", kind.label()));
        self.save_meta();
        true
    }

    /// Renames a flag, a variable or a text variable everywhere it stands: in the definitions
    /// (saved at once, as the maps on disk are), on every map, in the scripts (each file's old
    /// text kept as `<file>.rhai.bak`). Says what changed. One step of the history, undone by
    /// renaming back.
    pub fn rename_name(&mut self, kind: NameKind, old: &str, new: &str) -> Result<String, String> {
        let msg = self.rename_name_everywhere(kind, old, new)?;
        self.db_hist.record(Extra::Name { kind, old: old.to_string(), new: new.trim().to_string() });
        self.begin_unnamed(&format!("Rename the {} {old}", kind.label()));
        Ok(msg)
    }

    /// [`Self::rename_name`] without its step (undo and redo call it too).
    pub(crate) fn rename_name_everywhere(&mut self, kind: NameKind, old: &str, new: &str) -> Result<String, String> {
        let new = new.trim();
        if new == old || new.is_empty() {
            return Err("the new name is empty or the same as the old one".into());
        }
        if !valid_name(new) {
            return Err("names may only contain letters, digits, '_', '-' and '.'".into());
        }
        let all = self.survey_all();
        let listed = |id: &str| kind == NameKind::Faction && self.project.config.factions.get(id).is_some();
        if !all.iter().any(|n| n.kind == kind && n.name == old) && !listed(old) {
            return Err(format!("there is no {} \"{old}\"", kind.label()));
        }
        if all.iter().any(|n| n.kind == kind && n.name == new) || listed(new) {
            return Err(format!("there is a {} \"{new}\" already: the two would become one", kind.label()));
        }
        let texts = Self::text_names(&all);
        let (mut places, mut errors) = (0, Vec::new());
        // A faction: the settings' list and table of attitudes.
        if kind == NameKind::Faction && listed(old) {
            self.project.config.factions.rename(old, new);
            self.defs_dirty = true;
        }
        // The definitions.
        for (k, id, mut value) in self.defs_with_names() {
            let Some(node) = schema::of_kind(k) else { continue };
            let n = rename_in(node, &mut value, kind, old, new, &texts);
            if n > 0 {
                match self.set_def_value(k, &id, value) {
                    Ok(()) => places += n,
                    Err(e) => errors.push(format!("{} {id}: {e}", k.name())),
                }
            }
        }
        // Every map on disk, then the open ones (which may have changes that aren't saved).
        let mut maps_changed = 0;
        for name in self.maps.clone() {
            match self.project.load_map(&name) {
                Ok(mut map) => {
                    let n = rename_on_map(&mut map, kind, old, new, &texts);
                    if n > 0 {
                        maps_changed += 1;
                        if let Err(e) = self.project.save_map(&map) {
                            errors.push(format!("{name}: {e:#}"));
                        }
                        if !self.open_maps().iter().any(|d| d.map.name == name) {
                            places += n;
                        }
                    }
                }
                Err(e) => errors.push(format!("{name}: {e:#}")),
            }
        }
        for doc in self.doc.iter_mut().chain(self.parked.values_mut()) {
            let n = rename_on_map(&mut doc.map, kind, old, new, &texts);
            if n > 0 {
                places += n;
                // (Its older steps still hold the old name.)
                doc.mark_changed();
                doc.clear_history();
            }
        }
        errors.extend(self.save_defs().err());
        // The scripts.
        let mut scripts: Vec<String> = Vec::new();
        for f in self.project.script_files() {
            let Ok(disk) = std::fs::read_to_string(&f) else { continue };
            let (text, lines) = rename_in_script(&disk, kind, old, new, &texts);
            if lines.is_empty() {
                continue;
            }
            let mut bak = f.clone().into_os_string();
            bak.push(".bak");
            if let Err(e) = crate::files::write_file(PathBuf::from(&bak), &disk).and_then(|_| crate::files::write_file(&f, &text)) {
                errors.push(format!("{}: {e}", f.display()));
                continue;
            }
            places += lines.len();
            scripts.push(format!("{}:{}", f.file_name().unwrap_or_default().to_string_lossy(), lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(",")));
        }
        if !scripts.is_empty() {
            self.scripts_rev += 1;
        }
        // What was noted about it follows.
        if let Some(m) = self.meta.assets.remove(&format!("{}:{old}", kind.key())) {
            self.meta.assets.insert(format!("{}:{new}", kind.key()), m);
            self.save_meta();
        }
        self.refresh_refs();
        self.stale = true;
        let mut msg = format!("Renamed the {} '{old}' to '{new}' in {places} place{}", kind.label(), if places == 1 { "" } else { "s" });
        if maps_changed > 0 {
            msg.push_str(&format!(", {maps_changed} map file{}", if maps_changed == 1 { "" } else { "s" }));
        }
        if !scripts.is_empty() {
            msg.push_str(&format!(", scripts: {}", scripts.join(", ")));
        }
        // (A plugin is its own: what it names stays as it is.)
        let in_plugins = self.names_in_plugins().into_iter().filter(|(k, _, name, ..)| *k == kind && name == old).count();
        if in_plugins > 0 {
            msg.push_str(&format!("; {} in plugins kept the old name (a plugin is changed in its own files)", crate::words::count_of(in_plugins, "place")));
        }
        if !errors.is_empty() {
            msg = format!("{msg}; errors: {}", errors.join("; "));
        }
        Ok(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_in_scripts_and_renamed_there() {
        let src = "fn talk() {\n    if flag(\"met\") { add_var(\"visits\", 1); }\n    set_flag(\"met\", true);\n    say(\"met\");\n    set_text(\"hero\", \"Ann\");\n    let n = get_var(\"visits\") + get_text(\"hero\").len();\n}\n";
        let found: Vec<(NameKind, How, String, usize)> = names_in_script(src).into_iter().map(|(k, h, n, _, line)| (k, h, n, line)).collect();
        assert_eq!(
            found,
            [
                (NameKind::Flag, How::Read, "met".to_string(), 2),
                (NameKind::Variable, How::Set, "visits".to_string(), 2),
                (NameKind::Flag, How::Set, "met".to_string(), 3),
                (NameKind::Text, How::Set, "hero".to_string(), 5),
                (NameKind::Variable, How::Read, "visits".to_string(), 6),
                (NameKind::Text, How::Read, "hero".to_string(), 6),
            ]
        );
        // The flag is renamed where it is a flag: the line that only says "met" stays.
        let none = TextNames::new();
        let (text, lines) = rename_in_script(src, NameKind::Flag, "met", "met_elder", &none);
        assert_eq!(lines, [2, 3]);
        assert!(text.contains("flag(\"met_elder\")") && text.contains("set_flag(\"met_elder\", true)") && text.contains("say(\"met\")"));
        assert_eq!(rename_in_script(src, NameKind::Variable, "met", "x", &none).1, Vec::<usize>::new());
    }

    #[test]
    fn placeholders_in_texts_read_a_text_variable_or_a_variable_and_follow_a_rename() {
        // What is a placeholder and what isn't.
        let got: Vec<String> = placeholders("Hello {hero}, {player}! You have {gold} gold, {sir|madam}, {item:coin} coins, {c:gold}x{/c} {self} {two words} {{odd}}").into_iter().map(|(n, _)| n).collect();
        assert_eq!(got, ["hero", "gold", "odd"]);
        assert_eq!(rename_placeholders("{gold} and {gold}, not {golden}", "gold", "coins"), ("{coins} and {coins}, not {golden}".to_string(), 2));
        // In a script's line: a text variable (set_text names it) and a number.
        let src = "fn greet() {\n    set_text(\"hero\", \"Ann\");\n    say(\"Hi {hero}, {gold} gold\");\n}\n";
        let held: Vec<(String, usize)> = placeholders_in_script(src).into_iter().map(|(n, _, line)| (n, line)).collect();
        assert_eq!(held, [("hero".to_string(), 3), ("gold".to_string(), 3)]);
        let texts: TextNames = ["hero".to_string()].into();
        let (text, lines) = rename_in_script(src, NameKind::Text, "hero", "name", &texts);
        assert_eq!(lines, [2, 3]);
        assert!(text.contains("set_text(\"name\", \"Ann\")") && text.contains("say(\"Hi {name}, {gold} gold\")"), "{text}");
        // A variable's rename leaves a text variable's placeholder of the same name alone.
        assert_eq!(rename_in_script(src, NameKind::Variable, "hero", "x", &texts).1, Vec::<usize>::new());
        let (text, lines) = rename_in_script(src, NameKind::Variable, "gold", "coins", &texts);
        assert_eq!(lines, [3]);
        assert!(text.contains("{coins} gold"));
        // In a definition: a line of talk and a choice's answers.
        let mut v = serde_json::json!({"on": "Interact", "conditions": [], "actions": [
            {"Dialog": {"speaker": "{self}", "text": "You owe me {debt} coins, {hero}."}},
            {"Choice": {"speaker": "", "text": "Pay {debt}?", "options": ["Pay {debt}", "No"], "var": "pay"}}
        ], "once": false});
        let found: Vec<String> = placeholders_in(schema::trigger(), &v).into_iter().map(|(n, _)| n).collect();
        assert_eq!(found, ["debt", "hero", "debt", "debt"]);
        assert_eq!(rename_in(schema::trigger(), &mut v, NameKind::Variable, "debt", "owed", &texts), 3);
        assert_eq!(v["actions"][0]["Dialog"]["text"], "You owe me {owed} coins, {hero}.");
        assert_eq!(v["actions"][1]["Choice"]["options"][0], "Pay {owed}");
        assert_eq!(rename_in(schema::trigger(), &mut v, NameKind::Text, "hero", "name", &texts), 1);
        assert_eq!(v["actions"][0]["Dialog"]["text"], "You owe me {owed} coins, {name}.");
    }

    #[test]
    fn a_placeholder_counts_as_reading_in_the_survey() {
        let dir = std::env::temp_dir().join(format!("rustpg-names-placeholders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        // A variable set by an action and shown by a line; a text variable only shown by a script's line.
        std::fs::write(dir.join("scripts/main.rhai"), "fn greet() {\n    add_var(\"debt\", 5);\n    set_text(\"hero\", \"Ann\");\n    say(\"{hero}, you owe {debt}.\");\n}\n").unwrap();
        let ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let all = ws.survey_names();
        let of = |kind: NameKind, name: &str| all.iter().find(|n| n.kind == kind && n.name == name).cloned().unwrap_or_else(|| panic!("{name} isn't surveyed: {all:?}"));
        let debt = of(NameKind::Variable, "debt");
        assert_eq!((debt.count(How::Set), debt.count(How::Read), debt.warning()), (1, 1, None), "{debt:?}");
        assert!(debt.uses.iter().any(|u| u.how == How::Read && u.place == "main.rhai:4"));
        let hero = of(NameKind::Text, "hero");
        assert_eq!((hero.count(How::Set), hero.count(How::Read)), (1, 1));
        assert!(!all.iter().any(|n| n.kind == NameKind::Variable && n.name == "hero"), "a text variable's placeholder is no variable");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_enabled_plugin_sets_and_reads_names_too() {
        let dir = std::env::temp_dir().join(format!("rustpg-names-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        // The project reads a flag a plugin's script sets; the plugin's own common event reads it too.
        let plugin = dir.join("plugins/cal");
        std::fs::create_dir_all(plugin.join("scripts")).unwrap();
        std::fs::create_dir_all(plugin.join("defs")).unwrap();
        std::fs::write(plugin.join("plugin.ron"), "(name: \"Cal\", version: \"1.0\")").unwrap();
        std::fs::write(plugin.join("scripts/cal.rhai"), "fn cal_start() {\n    set_flag(\"cal_on\", true);\n}\n").unwrap();
        std::fs::write(plugin.join("defs/common_events.ron"), "[(id: \"cal_tick\", name: \"Tick\", trigger: Parallel(flag: \"cal_on\"), actions: [])]").unwrap();
        std::fs::write(dir.join("scripts/main.rhai"), "fn x() {\n    if flag(\"cal_on\") { say(\"day\"); }\n}\n").unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let of = |ws: &Workspace| ws.survey_names().into_iter().find(|n| n.kind == NameKind::Flag && n.name == "cal_on").unwrap();
        // Not enabled: read, and nothing sets it.
        assert_eq!(of(&ws).warning(), Some("read, but nothing sets it"));
        ws.project.config.plugins.push(rustpg_engine::plugins::PluginRef::new("cal"));
        let named = of(&ws);
        assert_eq!((named.count(How::Set), named.count(How::Read), named.warning()), (1, 2, None), "{:?}", named.uses);
        assert!(named.uses.iter().any(|u| u.place == "plugin cal: cal.rhai:2"), "{:?}", named.uses);
        assert!(named.uses.iter().any(|u| u.place.starts_with("plugin cal: ") && u.target == Target::Setting("/plugins".into())), "{:?}", named.uses);
        // Switched off: left out again.
        ws.project.config.plugins[0].enabled = false;
        assert_eq!(of(&ws).count(How::Set), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_field_is_a_name_by_what_the_schema_says() {
        assert_eq!(of_site("Action.SetFlag.name"), Some((NameKind::Flag, How::Set)));
        assert_eq!(of_site("Cond.Flag.name"), Some((NameKind::Flag, How::Read)));
        assert_eq!(of_site("Action.Choice.var"), Some((NameKind::Variable, How::Set)));
        assert_eq!(of_site("Cond.Var.name"), Some((NameKind::Variable, How::Read)));
        assert_eq!(of_site("Action.InputText.var"), Some((NameKind::Text, How::Set)));
        assert_eq!(of_site("Cond.TextVar.name"), Some((NameKind::Text, How::Read)));
        assert_eq!(of_site("Action.Dialog.text"), None);
        assert!(valid_name("quest.stage_2") && !valid_name("two words") && !valid_name(""));
    }
}
