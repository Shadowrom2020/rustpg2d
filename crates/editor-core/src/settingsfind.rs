//! *Find a setting*: the game's settings are spread over the pages of [`schema::PAGES`]; this
//! finds one by its label, its help text (the engine's doc comment) or the group it is in,
//! wherever it is, down to the fields inside a setting (the title screen's logo, the rules'
//! carrying). Each hit names its page and the JSON pointer of its place, and the chain of form
//! sites on the way there, so a form can open the groups and mark the field.
//!
//! The fields of every kind of definition are found the same way (a field of the items' form,
//! *Stack size*): such a hit names its kind, and its pointer is `KIND:/pointer` (`item:/max_stack`).

use std::sync::OnceLock;

use rustpg2d_engine::refactor::RefKind;

use crate::schema::{self, Node, Shape};
use crate::workspace::Workspace;

/// How deep inside a setting the fields are listed (a setting = 1, a field of it = 2…).
const DEPTH: usize = 3;

/// A setting (or a field inside one) as *Find a setting* lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingHit {
    /// The page it is on (a title of [`schema::PAGES`]).
    pub page: &'static str,
    /// Its place in the settings (`/title/logo/x`; a variant's fields by its name:
    /// `/title/background/Map/hour`).
    pub pointer: String,
    pub label: String,
    /// What the engine's doc comment says it is for (may be empty).
    pub help: String,
    /// The groups it is in, as the form names them (`Title screen › Logo`; empty for a setting
    /// of the page itself).
    pub section: String,
    /// The form's sites on the way to it (`ProjectConfig.title`, `TitleScreen.logo`,
    /// `TitleLogo.x`): a form opens the groups of the first ones and marks the last.
    pub sites: Vec<String>,
    /// Shown only with *Show all fields*.
    pub advanced: bool,
    /// A field of this kind's form (its definitions'), not a setting.
    pub kind: Option<RefKind>,
}

impl SettingHit {
    /// Where it is, in words: `Title & menus › Title screen › Logo`.
    pub fn place(&self) -> String {
        if let Some(kind) = self.kind {
            return if self.section.is_empty() { crate::words::plural(kind.label()) } else { format!("{} › {}", crate::words::plural(kind.label()), self.section) };
        }
        if self.section.is_empty() {
            self.page.to_string()
        } else {
            format!("{} › {}", self.page, self.section)
        }
    }
}

/// Every setting of every page, and the fields inside them, in the pages' order.
pub fn all() -> &'static [SettingHit] {
    static ALL: OnceLock<Vec<SettingHit>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = Vec::new();
        let Shape::Struct(fields) = schema::project().shape() else { return out };
        for (page, _, list) in schema::PAGES {
            for key in list.split_whitespace() {
                let advanced = key.starts_with('~');
                let Some(f) = fields.iter().find(|f| f.key == key.trim_start_matches('~')) else { continue };
                let hit = SettingHit { page, pointer: format!("/{}", f.key), label: f.label(), help: f.node.help(), section: String::new(), sites: vec![f.site()], advanced, kind: None };
                out.push(hit.clone());
                inside(&mut out, &hit, f.node, 2);
            }
        }
        out
    })
}

/// Every field of every kind of definition's form, and the fields inside them, kind by kind in
/// the order of their forms: what *Find a setting* also finds.
pub fn def_fields() -> &'static [SettingHit] {
    static ALL: OnceLock<Vec<SettingHit>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = Vec::new();
        for kind in RefKind::ALL {
            let Some(node) = schema::of_kind(kind) else { continue };
            let Shape::Struct(fields) = node.shape() else { continue };
            for (title, list) in schema::sections(node.ty) {
                for key in list.split_whitespace() {
                    let advanced = key.starts_with('~');
                    let Some(f) = fields.iter().find(|f| f.key == key.trim_start_matches('~') && f.key != "id") else { continue };
                    let hit = SettingHit { page: kind.label(), pointer: format!("{}:/{}", kind.name(), f.key), label: f.label(), help: f.node.help(), section: title.to_string(), sites: vec![f.site()], advanced, kind: Some(kind) };
                    out.push(hit.clone());
                    // (Inside: the groups on the way are the field's label, not its section's.)
                    let parent = SettingHit { section: String::new(), ..hit };
                    let start = out.len();
                    inside(&mut out, &parent, f.node, 2);
                    for h in &mut out[start..] {
                        h.section = format!("{title} › {}", h.section);
                    }
                }
            }
        }
        out
    })
}

/// The fields inside `node` (the value of `parent`): a group's fields, a variant's.
fn inside(out: &mut Vec<SettingHit>, parent: &SettingHit, node: Node<'static>, depth: usize) {
    if depth > DEPTH {
        return;
    }
    let mut node = node;
    while let Shape::Optional(inner) = node.shape() {
        node = inner;
    }
    let section = if parent.section.is_empty() { parent.label.clone() } else { format!("{} › {}", parent.section, parent.label) };
    match node.shape() {
        Shape::Struct(fields) => {
            for f in fields {
                let mut sites = parent.sites.clone();
                sites.push(f.site());
                let hit = SettingHit { page: parent.page, pointer: format!("{}/{}", parent.pointer, f.key), label: f.label(), help: f.node.help(), section: section.clone(), sites, advanced: parent.advanced, kind: parent.kind };
                out.push(hit.clone());
                inside(out, &hit, f.node, depth + 1);
            }
        }
        Shape::Choice(variants) => {
            for v in variants {
                let Some(data) = v.data.filter(|d| matches!(d.shape(), Shape::Struct(_))) else { continue };
                // (A variant is no field of its own: its fields are in the group of the setting.)
                let through = SettingHit { pointer: format!("{}/{}", parent.pointer, v.name), label: schema::variant_label(v.name), ..parent.clone() };
                let Shape::Struct(fields) = data.shape() else { continue };
                let section = format!("{section} › {}", through.label);
                for f in fields {
                    let mut sites = parent.sites.clone();
                    sites.push(f.site());
                    let hit = SettingHit { page: parent.page, pointer: format!("{}/{}", through.pointer, f.key), label: f.label(), help: f.node.help(), section: section.clone(), sites, advanced: parent.advanced, kind: parent.kind };
                    out.push(hit.clone());
                    inside(out, &hit, f.node, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// The setting at `pointer`, or the field of a definition's form at `KIND:/pointer`.
pub fn at(pointer: &str) -> Option<&'static SettingHit> {
    all().iter().chain(def_fields()).find(|h| h.pointer == pointer)
}

/// The settings `text` finds, best first: each of its words in the label, the groups it is in,
/// the help text or the page (its title and what it says it holds: the *Game* page is "where
/// it starts"). A word in the label counts most; settings themselves before the fields inside
/// them.
pub fn find(text: &str) -> Vec<SettingHit> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let both: Vec<&'static SettingHit> = all().iter().chain(def_fields()).collect();
    let mut scored: Vec<(i32, usize)> = both
        .iter()
        .enumerate()
        .filter_map(|(k, h)| {
            let about = schema::PAGES.iter().find(|(t, ..)| *t == h.page).map_or("", |(_, a, _)| a);
            // (A definition's field: its kind's name in both numbers is its page.)
            let page = match h.kind {
                Some(k) => format!("{} {} {}", k.label(), crate::words::plural(k.label()), k.name()),
                None => format!("{} {about}", h.page),
            };
            let (label, section, help, page) = (h.label.to_lowercase(), h.section.to_lowercase(), h.help.to_lowercase(), page.to_lowercase());
            let mut score = 0;
            for w in &words {
                score += if label.contains(w.as_str()) {
                    if label.starts_with(w.as_str()) || label.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w.as_str())) {
                        12
                    } else {
                        9
                    }
                } else if section.contains(w.as_str()) {
                    5
                } else if help.contains(w.as_str()) {
                    3
                } else if page.contains(w.as_str()) {
                    2
                } else {
                    return None;
                };
            }
            // (The game's settings before the definitions' fields when as good.)
            Some((score * 10 - h.sites.len() as i32 * 4 - if h.kind.is_some() { 2 } else { 0 }, k))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, k)| both[k].clone()).collect()
}

impl Workspace {
    /// *Find a setting*: the settings `text` finds, best first.
    pub fn find_setting(&self, text: &str) -> Vec<SettingHit> {
        find(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_by_its_label_its_help_and_its_group() {
        // Every setting of every page is there, on its page.
        for (page, _, list) in schema::PAGES {
            for key in list.split_whitespace() {
                let pointer = format!("/{}", key.trim_start_matches('~'));
                let hit = at(&pointer).unwrap_or_else(|| panic!("{pointer} is not listed"));
                assert_eq!(hit.page, *page);
                assert_eq!(hit.advanced, key.starts_with('~'));
            }
        }
        // "start": the start map first, the hour new games start at, the hero's spawn point
        // (on the page of "where it starts").
        let hits = find("start");
        let pointers: Vec<&str> = hits.iter().map(|h| h.pointer.as_str()).collect();
        assert_eq!(pointers[0], "/start_map", "{pointers:?}");
        assert!(pointers.contains(&"/start_spawn") && pointers.contains(&"/start_hour"), "{pointers:?}");
        assert_eq!(hits[0].page, "Game");
        assert_eq!(hits[0].label, "It starts on");
        // A word only the help text has finds its field: the day's length by "real".
        let day = at("/day_minutes").unwrap();
        assert!(day.help.to_lowercase().contains("real") && !day.label.to_lowercase().contains("real"), "{}", day.help);
        assert!(find("real minutes").iter().any(|h| h.pointer == "/day_minutes"));
        // Every word of every help text finds its setting.
        for s in all().iter().filter(|s| !s.help.is_empty()) {
            let word = s.help.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).max_by_key(|w| w.len()).unwrap_or_default();
            assert!(find(&word).iter().any(|h| h.pointer == s.pointer), "{word} for {}", s.pointer);
        }
        // Inside a setting: the title screen's logo, with the groups it is in and the sites on
        // the way for the form.
        let logo = find("logo");
        let x = logo.iter().find(|h| h.pointer == "/title/logo/x").expect("the logo's x");
        assert_eq!(x.page, "Title & menus");
        assert_eq!(x.section, "Title screen › Logo");
        assert_eq!(x.sites, ["ProjectConfig.title", "TitleScreen.logo", "TitleLogo.x"]);
        // A variant's fields: the title's hour over a map.
        assert!(find("title hour").iter().any(|h| h.pointer == "/title/background/Map/hour"));
        // A field of a definition's form: found by its label and its kind, named by its kind.
        let stack = find("stack size");
        let first = stack.iter().find(|h| h.kind.is_some()).expect("the items' stack size");
        assert_eq!((first.kind, first.pointer.as_str(), first.place().as_str()), (Some(RefKind::Item), "item:/max_stack", "Items › Basics"));
        assert_eq!(at("item:/max_stack").map(|h| h.sites.clone()), Some(vec!["ItemDef.max_stack".to_string()]));
        assert!(find("prop hitbox").first().is_some_and(|h| h.pointer == "prop:/hitbox"), "{:?}", find("prop hitbox").iter().map(|h| &h.pointer).take(3).collect::<Vec<_>>());
        let damage = find("weapon damage type");
        assert!(damage.iter().any(|h| h.pointer == "item:/weapon/damage_type" && h.sites == ["ItemDef.weapon", "Weapon.damage_type"] && h.section == "Equipment › Weapon"), "{:?}", damage.iter().map(|h| (&h.pointer, &h.section)).take(4).collect::<Vec<_>>());
        // Words must all fit; nothing typed finds nothing.
        assert!(find("logo zzyzx").is_empty());
        assert!(find("  ").is_empty());
    }
}
