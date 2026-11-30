//! The asset library filtered by what a kind is about: a spell's level, school and classes, an
//! item's kind and rarity, a monster's challenge rating, type and size, what a prop does. One
//! table ([`FILTERS`]) says which fields of a kind's definitions make good filters; what they
//! are called and what their values read as comes from the field schema ([`crate::schema`]),
//! and the values offered are the ones that occur in the library's assets of that kind (read
//! once a library change, with the list: [`crate::library::LibAsset::facets`]). Several filters
//! combine with "and"; the Library tab, its script words and the agent tools take the same.

use std::collections::BTreeMap;

use rustpg2d_engine::defs::Database;
use rustpg2d_engine::refactor::RefKind;
use serde_json::Value;

use crate::library::LibAsset;

/// How a filter reads its values from a definition (as JSON, the way its file holds it).
pub enum Take {
    /// The value at the pointer: a text, a number, a choice's variant, yes / no; a list gives
    /// each of its entries (a spell's classes). Left out of the file: the schema's default.
    Value,
    /// The value's first word ("humanoid (goblinoid)": humanoid).
    FirstWord,
    /// Whether the field at the pointer holds something (yes / no): an item's magic.
    Set,
    /// Which of these fields hold something (not their default): each such field is a value,
    /// called by its label (the schema's, or the one given). What an item is, what a prop does.
    Has(&'static [(&'static str, &'static str)]),
    /// What the id starts with (the start, the value), else the last: a sound's sort, which no
    /// field says (`music_village`, `amb_river`).
    IdStart(&'static [(&'static str, &'static str)], &'static str),
}

/// A filter of a kind: its word in scripts and agent tools, the field it reads, its label
/// ("" = the schema's label of the field), how it reads.
pub struct Filter {
    pub kind: RefKind,
    pub key: &'static str,
    pub pointer: &'static str,
    label: &'static str,
    pub take: Take,
}

const fn f(kind: RefKind, key: &'static str, pointer: &'static str, label: &'static str, take: Take) -> Filter {
    Filter { kind, key, pointer, label, take }
}

/// The filters of each kind, in the order the Library tab shows them. A kind not named has none
/// (search, pack, licence and tag still work for every kind).
pub const FILTERS: &[Filter] = {
    use RefKind::*;
    use Take::*;
    &[
        f(Spell, "level", "/level", "Level", Value),
        f(Spell, "school", "/school", "", Value),
        f(Spell, "class", "/classes", "Class", Value),
        f(Spell, "concentration", "/concentration", "", Value),
        f(Spell, "ritual", "/ritual", "", Value),
        f(
            Item,
            "kind",
            "",
            "Kind",
            Has(&[
                ("weapon", ""),
                ("armor", "Armour"),
                ("magic", "Magic"),
                ("consumable", "Used up"),
                ("food", ""),
                ("poison", ""),
                ("tool", "Tool"),
                ("coin_cp", "Money"),
                ("teaches", "Teaches a spell"),
                ("crop", "Seed"),
                ("light", "Light"),
                ("bag_slots", "Bag"),
                ("furniture", "Furniture"),
            ]),
        ),
        f(Item, "rarity", "/magic/rarity", "Rarity", Value),
        f(Item, "magic", "/magic", "Magic", Set),
        f(Item, "worn", "/armor/slot", "Worn on", Value),
        f(Item, "weapon", "/weapon/category", "Weapon", Value),
        f(Character, "cr", "/stats/cr", "Challenge rating", Value),
        f(Character, "type", "/stats/creature_type", "Type", FirstWord),
        f(Character, "size", "/stats/size", "Size", Value),
        f(Character, "hostile", "/hostile", "", Value),
        f(
            Prop,
            "does",
            "",
            "Does",
            Has(&[
                ("container", "Holds things"),
                ("lock", "Locks"),
                ("door", "Door"),
                ("light", "Gives light"),
                ("use_spot", "Sat or lain on"),
                ("gather", "Gathered"),
                ("plot", "Farm plot"),
                ("climb", "Climbed"),
                ("trap", "Trap"),
                ("building", "Building"),
                ("counter", "Counter"),
            ]),
        ),
        f(Sound, "sort", "", "Sort", IdStart(&[("music_", "music"), ("amb_", "ambience"), ("fanfare_", "fanfare")], "effect")),
        f(Model, "piece", "/part/slot", "Piece for", Value),
        f(Model, "playable", "/playable", "", Value),
        f(Recipe, "station", "/station", "", Value),
    ]
};

/// The filters of `kind`, in their order.
pub fn of_kind(kind: RefKind) -> impl Iterator<Item = &'static Filter> {
    FILTERS.iter().filter(move |f| f.kind == kind)
}

/// The filter of `kind` called `key` (its word, or its label; any case).
pub fn find(kind: RefKind, key: &str) -> Option<&'static Filter> {
    of_kind(kind).find(|f| f.key.eq_ignore_ascii_case(key)).or_else(|| of_kind(kind).find(|f| f.label().eq_ignore_ascii_case(key)))
}

/// The value at `pointer` of a definition: left out of its file (a default not written), the
/// schema's default while the place around it is there (`None`: an optional part it hasn't).
fn value_at<'a>(kind: RefKind, v: &'a Value, pointer: &str) -> Option<std::borrow::Cow<'a, Value>> {
    if let Some(x) = v.pointer(pointer) {
        return Some(std::borrow::Cow::Borrowed(x));
    }
    let parent = &pointer[..pointer.rfind('/')?];
    if !parent.is_empty() && !v.pointer(parent).is_some_and(Value::is_object) {
        return None;
    }
    crate::schema::of_kind(kind)?.at(pointer)?.default().map(|d| std::borrow::Cow::Owned(d.clone()))
}

/// A value as filters keep it: "3", "evocation", "VeryRare", "yes" (lists: each entry).
fn words(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if !s.trim().is_empty() => out.push(s.trim().to_string()),
        Value::Number(n) => out.push(match n.as_f64() {
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", x as i64),
            _ => n.to_string(),
        }),
        Value::Bool(b) => out.push(if *b { "yes" } else { "no" }.into()),
        Value::Array(a) => a.iter().for_each(|x| words(x, out)),
        Value::Object(m) if m.len() == 1 => out.push(m.keys().next().expect("one key").clone()),
        _ => {}
    }
}

/// Whether a field holds something: not nothing, off, empty or 0, nor its default.
fn holds(kind: RefKind, v: &Value, pointer: &str) -> bool {
    let Some(x) = v.pointer(pointer) else { return false };
    let empty = match x {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::String(s) => s.is_empty(),
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
    };
    !empty && crate::schema::of_kind(kind).and_then(|n| n.at(pointer)).and_then(|n| n.default()) != Some(x)
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

impl Filter {
    /// What it is called: the table's word, else the schema's label of its field.
    pub fn label(&self) -> String {
        if !self.label.is_empty() {
            return self.label.to_string();
        }
        crate::schema::of_kind(self.kind).and_then(|n| n.label_at(self.pointer)).unwrap_or_else(|| crate::schema::plain_label(self.key))
    }

    /// The values a definition (its JSON, its id) has for this filter (none: it fits no choice
    /// of it).
    pub fn values(&self, v: &Value, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        match &self.take {
            Take::Value => {
                if let Some(x) = value_at(self.kind, v, self.pointer) {
                    words(&x, &mut out);
                }
            }
            Take::FirstWord => {
                if let Some(Value::String(s)) = value_at(self.kind, v, self.pointer).as_deref() {
                    out.extend(s.split([' ', '(']).find(|w| !w.is_empty()).map(str::to_lowercase));
                }
            }
            Take::Set => out.push(if holds(self.kind, v, self.pointer) { "yes" } else { "no" }.into()),
            Take::Has(fields) => out.extend(fields.iter().filter(|(field, _)| holds(self.kind, v, &format!("/{field}"))).map(|(field, _)| field.to_string())),
            Take::IdStart(starts, rest) => out.push(starts.iter().find(|(start, _)| id.starts_with(start)).map_or(*rest, |(_, value)| *value).to_string()),
        }
        out
    }

    /// How a value of it reads: a choice's variant in words ("Very rare"), a number with what 0
    /// means there ("0 (a cantrip)"), a field by its label, yes / no, a text capitalised.
    pub fn value_label(&self, raw: &str) -> String {
        if let Take::Has(fields) = &self.take {
            let label = fields.iter().find(|(f, _)| *f == raw).map_or("", |(_, l)| *l);
            if !label.is_empty() {
                return label.to_string();
            }
            return crate::schema::of_kind(self.kind).and_then(|n| n.label_at(&format!("/{raw}"))).unwrap_or_else(|| crate::schema::plain_label(raw));
        }
        if matches!(self.take, Take::Value) {
            if let Some(node) = crate::schema::of_kind(self.kind).and_then(|n| n.at(self.pointer)) {
                let mut node = node;
                while let crate::schema::Shape::Optional(inner) | crate::schema::Shape::List(inner) = node.shape() {
                    node = inner;
                }
                match node.shape() {
                    crate::schema::Shape::Choice(variants) => {
                        if let Some(v) = variants.iter().find(|v| v.name == raw) {
                            return v.label();
                        }
                    }
                    crate::schema::Shape::Int { .. } | crate::schema::Shape::Float if raw == "0" => {
                        if let Some(means) = node.zero_means() {
                            return format!("0 ({means})");
                        }
                    }
                    _ => {}
                }
            }
        }
        capitalised(raw)
    }

    /// Where a value goes among the others: a choice's variants in their own order (Tiny before
    /// Small), numbers ("1/4" too) by size, the rest by their words.
    fn order(&self, raw: &str) -> (u8, f64, String) {
        if matches!(self.take, Take::Value) {
            if let Some(mut node) = crate::schema::of_kind(self.kind).and_then(|n| n.at(self.pointer)) {
                while let crate::schema::Shape::Optional(inner) | crate::schema::Shape::List(inner) = node.shape() {
                    node = inner;
                }
                if let crate::schema::Shape::Choice(variants) = node.shape() {
                    if let Some(k) = variants.iter().position(|v| v.name == raw) {
                        return (0, k as f64, String::new());
                    }
                }
            }
        }
        let number = match raw.split_once('/') {
            Some((a, b)) => a.trim().parse::<f64>().ok().zip(b.trim().parse::<f64>().ok()).filter(|(_, b)| *b != 0.0).map(|(a, b)| a / b),
            None => raw.parse::<f64>().ok(),
        };
        match number {
            Some(n) => (1, n, String::new()),
            None => (2, 0.0, self.value_label(raw).to_lowercase()),
        }
    }

    /// The value of this filter a word names (its value, or how it reads; any case).
    pub fn value_named<'a>(&self, offered: &'a [OfferValue], word: &str) -> Option<&'a OfferValue> {
        let word = word.trim();
        offered.iter().find(|v| v.raw.eq_ignore_ascii_case(word)).or_else(|| offered.iter().find(|v| v.label.eq_ignore_ascii_case(word)))
    }
}

/// A definition's values for each filter of its kind: the filter's word, the values.
pub type Facets = Vec<(&'static str, Vec<String>)>;

/// A definition's values for each filter of its kind (by the filter's word).
pub fn facets_of(kind: RefKind, id: &str, v: &Value) -> Facets {
    of_kind(kind).map(|f| (f.key, f.values(v, id))).collect()
}

/// A value a filter offers: as kept, as it reads, how many of the kind's assets have it.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferValue {
    pub raw: String,
    pub label: String,
    pub count: usize,
}

/// A filter as offered for the library's assets of a kind: the values that occur there.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub key: &'static str,
    pub label: String,
    pub values: Vec<OfferValue>,
}

/// The filters of `kind` with the values its assets in `list` have (a filter no asset has a
/// value for is left out), each value in its order with how many have it.
pub fn offers(list: &[LibAsset], kind: RefKind) -> Vec<Offer> {
    let mut out = Vec::new();
    for f in of_kind(kind) {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for a in list.iter().filter(|a| a.kind == kind) {
            if let Some((_, values)) = a.facets.iter().find(|(k, _)| *k == f.key) {
                for v in values {
                    *counts.entry(v.as_str()).or_default() += 1;
                }
            }
        }
        if counts.is_empty() {
            continue;
        }
        let mut values: Vec<OfferValue> = counts.into_iter().map(|(raw, count)| OfferValue { raw: raw.to_string(), label: f.value_label(raw), count }).collect();
        values.sort_by(|a, b| f.order(&a.raw).partial_cmp(&f.order(&b.raw)).unwrap_or(std::cmp::Ordering::Equal));
        out.push(Offer { key: f.key, label: f.label(), values });
    }
    out
}

/// What of the library is shown: of a kind, searched, filtered. Filters of the kind's own
/// ([`FILTERS`]) hold one value each; all of them together must fit ("and").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibQuery {
    /// `None`: every kind.
    pub kind: Option<RefKind>,
    /// Words looked for in ids, names and tags.
    pub search: String,
    /// Only what the project doesn't have yet.
    pub only_new: bool,
    /// Only a pack's (by id; "" = the creator's own), of a licence, with a tag (`None`: any).
    pub pack: Option<String>,
    pub licence: Option<String>,
    pub tag: Option<String>,
    /// The kind's own filters: the filter's word, the value picked.
    pub facets: BTreeMap<&'static str, String>,
}

impl LibQuery {
    /// Of `kind` (`None`: every kind); its own filters go (they are the old kind's).
    pub fn set_kind(&mut self, kind: Option<RefKind>) {
        if self.kind != kind {
            self.facets.clear();
        }
        self.kind = kind;
    }

    /// Whether `a` is shown. `project`: what the project has (for *only new*).
    pub fn fits(&self, a: &LibAsset, project: &Database) -> bool {
        let f = self.search.trim().to_lowercase();
        self.kind.is_none_or(|k| k == a.kind)
            && (f.is_empty() || a.id.to_lowercase().contains(&f) || a.name.to_lowercase().contains(&f) || a.tags.iter().any(|t| t.to_lowercase().contains(&f)))
            && !(self.only_new && project.has(a.kind, &a.id))
            && self.pack.as_ref().is_none_or(|p| a.pack.as_ref().map_or(p.is_empty(), |(id, _)| id == p))
            && self.licence.as_ref().is_none_or(|l| a.licence == *l)
            && self.tag.as_ref().is_none_or(|t| a.tags.iter().any(|x| x.eq_ignore_ascii_case(t)))
            && self.facets.iter().all(|(key, want)| a.facets.iter().any(|(k, values)| k == key && values.iter().any(|v| v == want)))
    }

    /// What of `list` is shown.
    pub fn rows<'a>(&self, list: &'a [LibAsset], project: &Database) -> Vec<&'a LibAsset> {
        list.iter().filter(|a| self.fits(a, project)).collect()
    }

    /// The kind's filter `key` set to the value `word` names (`-`: any again), checked against
    /// what the library offers (`list`). The kind must be picked first.
    pub fn set_facet(&mut self, list: &[LibAsset], key: &str, word: &str) -> Result<(), String> {
        let kind = self.kind.ok_or("pick a kind first (library kind KIND): its filters are its own")?;
        let words = || of_kind(kind).map(|f| f.key).collect::<Vec<_>>().join(", ");
        let filter = find(kind, key).ok_or_else(|| format!("{} have no filter {key}{}", kind.label().to_lowercase(), if words().is_empty() { String::new() } else { format!(": {}", words()) }))?;
        if word.trim() == "-" || word.trim().is_empty() {
            self.facets.remove(filter.key);
            return Ok(());
        }
        let offer = offers(list, kind).into_iter().find(|o| o.key == filter.key);
        let values = offer.map(|o| o.values).unwrap_or_default();
        let v = filter.value_named(&values, word).ok_or_else(|| format!("no {} of the library has {} {word}: {}", kind.label().to_lowercase(), filter.label().to_lowercase(), values.iter().map(|v| v.raw.as_str()).collect::<Vec<_>>().join(", ")))?;
        self.facets.insert(filter.key, v.raw.clone());
        Ok(())
    }

    /// The filters set, as the script's status says them: `level:3,school:evocation` (`-`: none).
    pub fn facets_said(&self) -> String {
        if self.facets.is_empty() {
            return "-".into();
        }
        self.facets.iter().map(|(k, v)| format!("{k}:{}", v.replace(' ', "_"))).collect::<Vec<_>>().join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Workspace;
    use rustpg2d_engine::project::Project;

    /// Every filter's field is one of its kind's definitions (a field renamed in the engine
    /// would make a filter that never offers anything).
    #[test]
    fn every_filter_reads_a_field_of_its_kind() {
        for f in FILTERS {
            let node = crate::schema::of_kind(f.kind).unwrap_or_else(|| panic!("{} has no schema", f.kind.name()));
            match &f.take {
                Take::Has(fields) => {
                    for (field, _) in *fields {
                        assert!(node.at(&format!("/{field}")).is_some(), "{} has no field {field} (filter {})", f.kind.name(), f.key);
                    }
                }
                Take::IdStart(..) => {}
                _ => assert!(node.at(f.pointer).is_some(), "{} has no field {} (filter {})", f.kind.name(), f.pointer, f.key),
            }
            assert!(!f.label().is_empty() && find(f.kind, f.key).is_some());
        }
        // (Words are unique in a kind.)
        for f in FILTERS {
            assert_eq!(FILTERS.iter().filter(|g| g.kind == f.kind && g.key == f.key).count(), 1, "{} {}", f.kind.name(), f.key);
        }
    }

    /// The starter library's spells, items, monsters, props and sounds offer the values they
    /// have, in order, reading as a creator says them; the filters combine with "and".
    #[test]
    fn the_starter_library_offers_its_values_and_the_filters_combine() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-libfilter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let lib = Project::load(&root.join("assets/starter_library")).unwrap();
        let spells = lib.db.spells.clone();
        ws.lib.lib = Some(lib);
        let list = ws.library_assets();
        let offer = |kind: RefKind, key: &str| offers(&list, kind).into_iter().find(|o| o.key == key).unwrap_or_else(|| panic!("no offer {key}"));
        let labels = |o: &Offer| o.values.iter().map(|v| v.label.clone()).collect::<Vec<_>>();
        // Spells: levels 0 to 9 in order, 0 read as the schema says it; schools; classes.
        let level = offer(RefKind::Spell, "level");
        assert_eq!(level.values.iter().map(|v| v.raw.as_str()).collect::<Vec<_>>(), ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
        assert_eq!(level.values[0].label, "0 (a cantrip)");
        assert_eq!(level.values[3].count, spells.iter().filter(|s| s.level == 3).count());
        assert!(labels(&offer(RefKind::Spell, "school")).contains(&"Evocation".to_string()));
        assert!(offer(RefKind::Spell, "class").values.iter().any(|v| v.raw == "wizard"));
        // Items: rarity in its own order; the kind by the fields that hold something.
        let rarity = labels(&offer(RefKind::Item, "rarity"));
        let (u, vr) = (rarity.iter().position(|r| r == "Uncommon").unwrap(), rarity.iter().position(|r| r == "Very rare").unwrap());
        assert!(u < vr, "{rarity:?}");
        let kinds = offer(RefKind::Item, "kind");
        assert!(kinds.values.iter().any(|v| v.raw == "weapon" && v.label == "Weapon") && kinds.values.iter().any(|v| v.raw == "armor" && v.label == "Armour"), "{kinds:?}");
        // Monsters: challenge ratings by size ("1/8" before "1/4" before "1"), the type's first word, sizes in order.
        let cr: Vec<String> = offer(RefKind::Character, "cr").values.iter().map(|v| v.raw.clone()).collect();
        let at = |x: &str| cr.iter().position(|c| c == x).unwrap();
        assert!(at("0") < at("1/8") && at("1/8") < at("1/4") && at("1/2") < at("1") && at("2") < at("10"), "{cr:?}");
        let types = offer(RefKind::Character, "type");
        assert!(types.values.iter().any(|v| v.raw == "humanoid") && !types.values.iter().any(|v| v.raw.contains('(')), "{types:?}");
        let sizes: Vec<String> = offer(RefKind::Character, "size").values.iter().map(|v| v.raw.clone()).collect();
        assert!(sizes.iter().position(|s| s == "Tiny") < sizes.iter().position(|s| s == "Medium") && sizes.contains(&"Medium".to_string()), "a size left out of the file is the default: {sizes:?}");
        assert!(offer(RefKind::Prop, "does").values.iter().any(|v| v.raw == "container"));
        assert!(offer(RefKind::Sound, "sort").values.iter().any(|v| v.raw == "music"));
        // Level 3: exactly the library's level 3 spells; with a school too, only those of both.
        let mut q = LibQuery::default();
        assert!(q.set_facet(&list, "level", "3").is_err(), "a kind first");
        q.set_kind(Some(RefKind::Spell));
        q.set_facet(&list, "level", "3").unwrap();
        let shown: Vec<&str> = q.rows(&list, &ws.project.db).iter().map(|a| a.id.as_str()).collect();
        let want: Vec<&str> = spells.iter().filter(|s| s.level == 3).map(|s| s.id.as_str()).collect();
        assert_eq!(shown.len(), want.len());
        assert!(want.iter().all(|w| shown.contains(w)));
        q.set_facet(&list, "School", "Evocation").unwrap();
        let both = q.rows(&list, &ws.project.db).len();
        assert_eq!(both, spells.iter().filter(|s| s.level == 3 && s.school == "evocation").count());
        assert!(both > 0 && both < want.len());
        assert_eq!(q.facets_said(), "level:3,school:evocation");
        assert!(q.set_facet(&list, "level", "12").is_err() && q.set_facet(&list, "colour", "red").is_err());
        q.set_facet(&list, "school", "-").unwrap();
        assert_eq!(q.rows(&list, &ws.project.db).len(), want.len());
        // Another kind: the filters were the spells'.
        q.set_kind(Some(RefKind::Item));
        assert!(q.facets.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
