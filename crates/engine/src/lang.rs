//! Languages: a game is written in one language (`ProjectConfig::language`) and translated by
//! files `lang/<code>.ron` in the project, keyed by the original text:
//!
//! ```text
//! (
//!     name: "Deutsch",
//!     texts: { "Welcome, {player}!": "Willkommen, {player}!", "Apple": "Apfel" },
//!     ui: { "New game": "Neues Spiel" },
//! )
//! ```
//!
//! - **`texts`**: the game's content — dialog lines, choices, names and descriptions of items,
//!   props, characters, quests, skills, spells, recipes, achievements and races, signs, script `say`
//!   texts. Looked up whole ([`tr`]) where content reaches the player: `WorldState::expand_text`
//!   (before `{player}` etc. are filled in) and the translated database ([`translate_db`]).
//! - **`ui`**: the runtime's own texts (menus, windows, HUD, messages). R(ust)PG ships them for
//!   German (`engine/lang/de.ron`); a project's `ui` entries add to or replace those. They are
//!   looked up when text is drawn ([`tr_ui`]), so keys are the finished English strings; `{}`
//!   stands for a value (`"Lv {}": "Stufe {}"`, `"{} coins": "{} Münzen"`), `{0}`, `{1}` in a
//!   translation reorder them.
//!
//! A missing entry shows the original text. The current language is global (one game per
//! process); [`set`] switches it.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

/// A translation file `lang/<code>.ron`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LangFile {
    /// The language's own name ("Deutsch"), shown in *Options › Language*.
    pub name: String,
    /// Content: original text → translation.
    pub texts: BTreeMap<String, String>,
    /// Runtime texts: English → translation (adds to / replaces the built-in table).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ui: BTreeMap<String, String>,
    /// The units the runtime shows lengths, weights and distances in for this language
    /// ([`feet`], [`pounds`], [`miles`]).
    #[serde(skip_serializing_if = "Units::is_auto")]
    pub units: Units,
}

/// The units a language shows lengths, weights and travel distances in. The rules and the data
/// stay in feet and pounds; only what players read is converted (the SRD's metric editions: 5 ft
/// = 1.5 m, 1 lb = 0.5 kg, 1 mile = 1.5 km).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    /// Feet, pounds and miles for English, metres, kilograms and kilometres for every other
    /// language.
    #[default]
    Auto,
    Imperial,
    Metric,
}

impl Units {
    fn is_auto(&self) -> bool {
        *self == Units::Auto
    }
}

/// Built-in translations of the runtime's texts (the `ui` part of a [`LangFile`]).
const BUILTIN: [(&str, &str); 9] = [
    ("de", include_str!("../lang/de.ron")),
    ("fr", include_str!("../lang/fr.ron")),
    ("es", include_str!("../lang/es.ron")),
    ("pt-br", include_str!("../lang/pt-br.ron")),
    ("it", include_str!("../lang/it.ron")),
    ("pl", include_str!("../lang/pl.ron")),
    ("ru", include_str!("../lang/ru.ron")),
    ("ja", include_str!("../lang/ja.ron")),
    ("zh-hans", include_str!("../lang/zh-hans.ron")),
];

/// The built-in runtime file for a project's language code (case does not matter; `zh` and
/// `zh-cn` use Simplified Chinese, `pt` Brazilian Portuguese).
fn builtin_src(code: &str) -> Option<&'static str> {
    let code = match code.to_lowercase().as_str() {
        "zh" | "zh-cn" | "zh-sg" => "zh-hans".to_string(),
        "pt" => "pt-br".to_string(),
        c => c.to_string(),
    };
    BUILTIN.iter().find(|(c, _)| *c == code).map(|(_, src)| *src)
}

/// Whether the runtime's texts are built in for `code` (also `pt`, `zh`, `zh-cn`).
pub fn is_builtin(code: &str) -> bool {
    builtin_src(code).is_some()
}

/// The language codes whose runtime texts (menus, HUD, windows) are built in.
pub fn builtin_codes() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|(c, _)| *c)
}

/// The built-in runtime texts of a language (English → translation), if it has them.
pub fn builtin_ui(code: &str) -> BTreeMap<String, String> {
    builtin_src(code).and_then(|src| ron::from_str::<LangFile>(src).ok()).map(|f| f.ui).unwrap_or_default()
}

/// Names of common languages by code, each in its own language and script (the Options menu,
/// the editor's language list); codes in any case (`pt-BR`).
pub fn language_name(code: &str) -> String {
    match code.to_lowercase().as_str() {
        "en" => "English",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        "nl" => "Nederlands",
        "pt" => "Português",
        "pl" => "Polski",
        "sv" => "Svenska",
        "da" => "Dansk",
        "fi" => "Suomi",
        "no" | "nb" => "Norsk",
        "pt-br" => "Português (Brasil)",
        "cs" => "Čeština",
        "hu" => "Magyar",
        "ro" => "Română",
        "tr" => "Türkçe",
        "el" => "Ελληνικά",
        "ru" => "Русский",
        "uk" => "Українська",
        "ja" => "日本語",
        "ko" => "한국어",
        "zh" | "zh-hans" | "zh-cn" => "简体中文",
        "zh-hant" | "zh-tw" | "zh-hk" => "繁體中文",
        _ => return code.to_string(),
    }
    .to_string()
}

/// A `ui` key with `{}` placeholders, split into its literal pieces.
#[derive(Debug)]
struct Template {
    pieces: Vec<String>,
    to: String,
}

impl Template {
    /// The values in `text` if it has this template's shape (every value non-empty).
    fn captures(&self, text: &str) -> Option<Vec<String>> {
        let (first, last) = (self.pieces.first()?, self.pieces.last()?);
        let mut rest = text.strip_prefix(first.as_str())?;
        rest = rest.strip_suffix(last.as_str())?;
        let mut out = Vec::new();
        let middle = &self.pieces[1..self.pieces.len() - 1];
        for p in middle {
            // The value runs to the next piece (the first occurrence after a non-empty value;
            // its first character may take several bytes: "Überzeugen").
            let skip = rest.chars().next()?.len_utf8();
            let at = rest[skip..].find(p.as_str())? + skip;
            out.push(rest[..at].to_string());
            rest = &rest[at + p.len()..];
        }
        if rest.is_empty() {
            return None;
        }
        out.push(rest.to_string());
        Some(out)
    }
}

/// Fills `{}` (in order) and `{0}`, `{1}`… in a translation.
fn fill(to: &str, values: &[String]) -> String {
    let mut out = String::with_capacity(to.len() + 16);
    let mut next = 0;
    let mut rest = to;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(0) => {
                out.push_str(values.get(next).map_or("", |s| s.as_str()));
                next += 1;
                rest = &after[1..];
            }
            Some(j) if after[..j].chars().all(|c| c.is_ascii_digit()) => {
                let k: usize = after[..j].parse().unwrap_or(0);
                out.push_str(values.get(k).map_or("", |s| s.as_str()));
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The translations of one language, ready for lookups.
#[derive(Debug, Default)]
pub struct Translations {
    pub code: String,
    pub name: String,
    texts: HashMap<String, String>,
    ui: HashMap<String, String>,
    templates: Vec<Template>,
    /// Results of template lookups (texts with values repeat every frame).
    cache: RefCell<HashMap<String, Option<String>>>,
}

impl Translations {
    /// The built-in runtime texts of `code` plus a project's file for it (either may be missing).
    pub fn new(code: &str, project: Option<LangFile>) -> Translations {
        let mut ui: BTreeMap<String, String> = BTreeMap::new();
        if let Some(src) = builtin_src(code) {
            match ron::from_str::<LangFile>(src) {
                Ok(f) => ui.extend(f.ui),
                Err(e) => crate::say!(Lang, "built-in {code}: {e}"),
            }
        }
        let project = project.unwrap_or_default();
        ui.extend(project.ui);
        let name = if project.name.is_empty() { language_name(code) } else { project.name };
        let mut t = Translations { code: code.to_string(), name, texts: project.texts.into_iter().filter(|(_, v)| !v.is_empty()).collect(), ..Default::default() };
        for (k, v) in ui.into_iter().filter(|(_, v)| !v.is_empty()) {
            if k.contains("{}") {
                let pieces: Vec<String> = k.split("{}").map(str::to_string).collect();
                // A key needs some words of its own ("{}" or "{}: {}" alone would match anything).
                if pieces.iter().map(|p| p.chars().filter(|c| c.is_alphabetic()).count()).sum::<usize>() >= 2 {
                    t.templates.push(Template { pieces, to: v });
                }
            } else {
                t.ui.insert(k, v);
            }
        }
        // Longer keys first: "{} of {} unlocked" before "{} of {}".
        t.templates.sort_by_key(|tpl| std::cmp::Reverse(tpl.pieces.iter().map(String::len).sum::<usize>()));
        t
    }

    /// Content translation of `text` (whole), if there is one.
    pub fn text(&self, text: &str) -> Option<&str> {
        self.texts.get(text).map(String::as_str)
    }

    /// Runtime-text translation of `text`, if there is one.
    pub fn ui(&self, text: &str) -> Option<String> {
        if let Some(t) = self.ui.get(text) {
            return Some(t.clone());
        }
        if self.templates.is_empty() || text.is_empty() {
            return None;
        }
        if let Some(hit) = self.cache.borrow().get(text) {
            return hit.clone();
        }
        let found = self.templates.iter().find_map(|tpl| tpl.captures(text).map(|v| fill(&tpl.to, &v)));
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 4096 {
            cache.clear();
        }
        cache.insert(text.to_string(), found.clone());
        found
    }
}

thread_local! {
    /// The language in place: the game's while it runs (`runtime::look`), else none (English).
    static CURRENT: RefCell<Option<Rc<Translations>>> = const { RefCell::new(None) };
    /// The units runtime texts show ([`set_units`]): metric when true.
    static METRIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The language a game speaks and the units it shows.
#[derive(Default)]
pub struct Spoken {
    texts: Option<Rc<Translations>>,
    metric: bool,
}

/// Puts `s` in place on this thread and what was spoken there into `s`.
pub fn exchange(s: &mut Spoken) {
    CURRENT.with_borrow_mut(|c| std::mem::swap(c, &mut s.texts));
    s.metric = METRIC.replace(s.metric);
}

/// Whether the language `code` shows metric units: what its file (`project`, a project's
/// `lang/<code>.ron`) says, else what its built-in file says, else metric for every language but
/// English.
pub fn metric_for(code: &str, project: Option<&LangFile>) -> bool {
    let builtin = || builtin_src(code).and_then(|src| ron::from_str::<LangFile>(src).ok()).map(|f| f.units);
    match project.map(|f| f.units).filter(|u| !u.is_auto()).or_else(builtin).unwrap_or_default() {
        Units::Metric => true,
        Units::Imperial => false,
        Units::Auto => {
            let c = code.to_lowercase();
            !(c == "en" || c.starts_with("en-") || c.starts_with("en_"))
        }
    }
}

/// Switches the units runtime texts show (metric when `metric`).
pub fn set_units(metric: bool) {
    METRIC.with(|m| m.set(metric));
}

/// Whether runtime texts show metric units now.
pub fn metric() -> bool {
    METRIC.with(|m| m.get())
}

/// A unit's word in the current language: the `ui` entry `unit:WORD` (`"unit:m": "м"`), else
/// `english`.
fn unit_word(word: &str, english: &str) -> String {
    let key = format!("unit:{word}");
    match tr_ui(&key) {
        std::borrow::Cow::Owned(t) => t,
        std::borrow::Cow::Borrowed(_) => english.to_string(),
    }
}

/// A runtime text said differently by place: the ui key `key` (`"None (piece)"`, `"Light
/// (weapon)"`), else `english` as any runtime text, else the English. English players read
/// `english`, never the key.
pub fn tr_ui_in(key: &str, english: &str) -> String {
    match tr_ui(key) {
        std::borrow::Cow::Owned(t) => t,
        std::borrow::Cow::Borrowed(_) => tr_ui(english).into_owned(),
    }
}

/// A condition's or boon's badge abbreviation in the current language (`srd::conditions`'s
/// `badge_in`): the ui key `badge:KEY`, else the English abbreviation as a ui key (`AC`, `STR`
/// have theirs), else the English.
pub fn badge(key: &str, english: &str) -> String {
    tr_ui_in(&format!("badge:{key}"), english)
}

/// `x` with at most `decimals` decimals, without trailing zeros, with the current language's
/// decimal mark (`ui` entry `unit:decimal`, `,` in German).
pub fn number(x: f32, decimals: usize) -> String {
    let mut s = format!("{x:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    let mark = unit_word("decimal", ".");
    if mark != "." {
        s = s.replace('.', &mark);
    }
    s
}

/// A length given in feet, as players of the current language read it: `30 ft`, or by the SRD's
/// metric rule (5 ft = 1.5 m) `9 m` (below a metre in centimetres: 1 ft = `30 cm`).
pub fn feet(ft: f32) -> String {
    if !metric() {
        return format!("{} {}", number(ft, 1), unit_word("ft", "ft"));
    }
    let m = ft * 0.3;
    if m != 0.0 && m.abs() < 1.0 {
        format!("{} {}", number(ft * 30.0, 0), unit_word("cm", "cm"))
    } else {
        format!("{} {}", number(m, 1), unit_word("m", "m"))
    }
}

/// [`feet`]' number alone, in feet or metres (`6` of `6/18 m`).
pub fn feet_number(ft: f32) -> String {
    number(if metric() { ft * 0.3 } else { ft }, 1)
}

/// A weight given in pounds: `10 lb`, or metric (1 lb = 0.5 kg) `5 kg`.
pub fn pounds(lb: f32) -> String {
    format!("{} {}", pounds_number(lb), if metric() { unit_word("kg", "kg") } else { unit_word("lb", "lb") })
}

/// [`pounds`]' number alone (`6,5` of `6,5 / 120 kg`).
pub fn pounds_number(lb: f32) -> String {
    if metric() {
        number(lb * 0.5, 3)
    } else {
        number(lb, 2)
    }
}

/// A travel distance given in miles: `24 miles`, or metric (1 mile = 1.5 km) `36 km`.
pub fn miles(mi: f32) -> String {
    if metric() {
        format!("{} {}", number(mi * 1.5, 1), unit_word("km", "km"))
    } else {
        format!("{} {}", number(mi, 1), if mi == 1.0 { unit_word("mile", "mile") } else { unit_word("mi", "miles") })
    }
}

/// Dice as players of the current language write them: the `d` of `1d10`, `d8+3`, `3/3 d10` as
/// the `ui` entry `unit:die` says (`1W10` in German), other words left alone.
pub fn dice(text: &str) -> String {
    let die = unit_word("die", "d");
    if die == "d" {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        let before_ok = i == 0 || !chars[i - 1].is_alphabetic();
        let after_digit = chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if c == 'd' && before_ok && after_digit {
            out.push_str(&die);
        } else {
            out.push(c);
        }
    }
    out
}

/// Switches the language (`None` = the game's original language).
pub fn set(t: Option<Translations>) {
    CURRENT.with(|c| *c.borrow_mut() = t.map(Rc::new));
}

/// The current language's code, if a translation is active.
pub fn current() -> Option<String> {
    CURRENT.with(|c| c.borrow().as_ref().map(|t| t.code.clone()))
}

/// Content text in the current language (the original if there is no translation for it).
pub fn tr(text: &str) -> String {
    CURRENT.with(|c| c.borrow().as_ref().and_then(|t| t.text(text).map(str::to_string))).unwrap_or_else(|| text.to_string())
}

/// A runtime text (menus, HUD, messages) in the current language.
pub fn tr_ui(text: &str) -> std::borrow::Cow<'_, str> {
    match CURRENT.with(|c| c.borrow().as_ref().and_then(|t| t.ui(text))) {
        Some(t) => std::borrow::Cow::Owned(t),
        None => std::borrow::Cow::Borrowed(text), // (English, or no translation: nothing copied)
    }
}

/// Reads `lang/<code>.ron` of a project (None if it has none or it can't be read).
pub fn load_file(root: &Path, code: &str) -> Option<LangFile> {
    let path = root.join("lang").join(format!("{code}.ron"));
    let src = crate::sys::read_to_string(&path).ok()?;
    match ron::from_str(&src) {
        Ok(f) => Some(f),
        Err(e) => {
            crate::say!(Lang, "{}: {e}", path.display());
            None
        }
    }
}

/// The languages a project offers: its original (`config.language`) and every `lang/<code>.ron`
/// listed in `config.languages`, as (code, name).
pub fn offered(root: &Path, config: &crate::project::ProjectConfig) -> Vec<(String, String)> {
    let mut out = vec![(config.language.clone(), language_name(&config.language))];
    for code in &config.languages {
        if *code == config.language || out.iter().any(|(c, _)| c == code) {
            continue;
        }
        let name = load_file(root, code).map(|f| f.name).filter(|n| !n.is_empty()).unwrap_or_else(|| language_name(code));
        out.push((code.clone(), name));
    }
    out
}

/// The player's system language (two-letter code): `LANGUAGE` / `LC_ALL` / `LC_MESSAGES` /
/// `LANG`.
pub fn system_language() -> Option<String> {
    let raw = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty() && s != "C" && s != "POSIX"));
    let code: String = raw?.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
    (code.len() >= 2).then_some(code)
}

/// The names of the actions among a feature's, a trait's, a feat's or an item's effects (the menu *Class*: "Cunning
/// Action: Dash").
fn act_names(effects: &[crate::classes::FeatureEffect]) -> impl Iterator<Item = &str> {
    effects.iter().filter_map(|e| if let crate::classes::FeatureEffect::Act { name, .. } = e { Some(name.as_str()) } else { None }).filter(|n| !n.is_empty())
}

/// [`act_names`], to be changed.
fn act_names_mut(effects: &mut [crate::classes::FeatureEffect]) -> impl Iterator<Item = &mut String> {
    effects.iter_mut().filter_map(|e| if let crate::classes::FeatureEffect::Act { name, .. } = e { Some(name) } else { None })
}

/// The database with names and descriptions in the current language (the game keeps the
/// original to switch back): items, props, characters, quests and their stages' texts, skills,
/// spells, achievements, classes (their subclasses and features). Texts inside triggers, locks and containers are translated where they
/// are shown (`WorldState::expand_text`, `tr`).
pub fn translate_db(db: &crate::defs::Database) -> crate::defs::Database {
    let mut d = db.clone();
    if current().is_none() {
        return d;
    }
    let t = |s: &mut String| {
        if !s.is_empty() {
            *s = tr(s);
        }
    };
    for i in &mut d.items {
        t(&mut i.name);
        t(&mut i.description);
        i.magic.iter_mut().flat_map(|m| act_names_mut(&mut m.effects)).for_each(t);
    }
    for p in &mut d.props {
        t(&mut p.name);
    }
    for c in &mut d.characters {
        t(&mut c.name);
        t(&mut c.description);
    }
    for q in &mut d.quests {
        t(&mut q.title);
        t(&mut q.description);
        for s in &mut q.stages {
            t(s);
        }
    }
    for s in &mut d.spells {
        t(&mut s.name);
        t(&mut s.description);
        // (A mode's name is offered when the spell is cast: Chromatic Orb's "Acid".)
        for p in &mut s.parts {
            if let crate::skills::SpellPart::Mode { name, .. } = p {
                t(name);
            }
            // (A travel spell's places are offered by their names: Teleportation Circle's circles.)
            if let crate::skills::SpellPart::Travel { places, .. } = p {
                for pl in places {
                    t(&mut pl.name);
                }
            }
        }
    }
    for a in &mut d.achievements {
        t(&mut a.name);
        t(&mut a.description);
    }
    for r in &mut d.races {
        t(&mut r.name);
        t(&mut r.description);
        for tr in &mut r.traits {
            t(&mut tr.name);
            t(&mut tr.description);
            act_names_mut(&mut tr.effects).for_each(t);
        }
        for c in &mut r.choices {
            t(&mut c.label);
            for n in c.names.values_mut() {
                t(n);
            }
        }
    }
    for b in &mut d.backgrounds {
        t(&mut b.name);
        t(&mut b.description);
    }
    for c in &mut d.classes {
        t(&mut c.name);
        t(&mut c.description);
        t(&mut c.subclass_title);
        for s in &mut c.subclasses {
            t(&mut s.name);
            t(&mut s.description);
        }
        for f in &mut c.features {
            t(&mut f.name);
            t(&mut f.text);
            act_names_mut(&mut f.effects).for_each(t);
        }
    }
    for x in &mut d.diseases {
        t(&mut x.name);
        t(&mut x.description);
    }
    for w in &mut d.world_maps {
        t(&mut w.name);
        for p in &mut w.places {
            t(&mut p.name);
            t(&mut p.description);
        }
        for r in &mut w.routes {
            t(&mut r.terrain);
            t(&mut r.needs.text);
        }
        // (The terrains' names as the routes': they are matched in the game's language.)
        for te in &mut w.terrains {
            t(&mut te.terrain);
        }
    }
    for v in &mut d.vehicles {
        t(&mut v.name);
        t(&mut v.description);
    }
    for f in &mut d.feats {
        t(&mut f.name);
        t(&mut f.description);
        act_names_mut(&mut f.effects).for_each(t);
    }
    for g in &mut d.gods {
        t(&mut g.name);
        t(&mut g.title);
        t(&mut g.description);
        t(&mut g.domains);
        t(&mut g.pantheon);
    }
    for s in &mut d.sounds {
        t(&mut s.caption);
    }
    d.reindex();
    d
}

/// Whether `s` is a text worth translating: it has words of its own (not "{self}" or "...").
fn worth(s: &str) -> bool {
    crate::dialog_codes::plain(s).replace('{', " {").split_whitespace().filter(|w| !w.starts_with('{')).any(|w| w.chars().any(char::is_alphabetic))
}

/// The texts players read in a list of actions (dialogs, choices, inputs, barks, a crafting
/// window's title).
fn action_texts(list: &[crate::events::Action], add: &mut dyn FnMut(&str)) {
    use crate::events::Action;
    crate::events::walk_actions(list, &mut |a| match a {
        Action::Dialog { speaker, text } => {
            add(speaker);
            add(crate::dialog_codes::split_box_at(text).1);
        }
        Action::InputNumber { text, .. } | Action::InputText { text, .. } | Action::ScrollText { text, .. } => add(text),
        Action::Choice { speaker, text, options, .. } => {
            add(speaker);
            add(crate::dialog_codes::split_box_at(text).1);
            options.iter().for_each(|o| add(o));
        }
        Action::OpenCrafting { title, .. } => add(title),
        Action::Bark { lines, .. } => lines.iter().for_each(|l| add(l)),
        _ => {}
    });
}

/// The texts of one place's triggers, with the lock, container and trap texts of the prop or
/// placed thing they belong to.
fn site_texts(site: crate::events::TriggerSite, ts: &[crate::events::Trigger], add: &mut dyn FnMut(&str)) {
    let lock_texts = |lock: Option<&crate::defs::LockSpec>, container: Option<&crate::defs::ContainerSpec>, add: &mut dyn FnMut(&str)| {
        if let Some(l) = lock {
            add(&l.locked_text);
            add(&l.unlock_text);
        }
        if let Some(c) = container {
            add(&c.locked_text);
        }
    };
    match site {
        crate::events::TriggerSite::Prop(p) => {
            lock_texts(p.lock.as_ref(), p.container.as_ref(), add);
            // (A trap's line when it springs.)
            if let Some(t) = &p.trap {
                add(&t.text);
            }
        }
        crate::events::TriggerSite::Zone { zone, .. } => {
            if let crate::map::ZoneKind::Trap { trap } = &zone.kind {
                add(&trap.text);
            }
        }
        crate::events::TriggerSite::Entity { entity, .. } => {
            lock_texts(entity.lock.as_ref(), entity.container.as_ref(), add);
            // (What a sign says where it stands: `self_text()`; a merchant's own shop's title.)
            add(&entity.text);
            if let Some(shop) = &entity.shop {
                add(&shop.title);
            }
        }
        _ => {}
    }
    for t in ts {
        action_texts(&t.actions, add);
    }
}

/// The texts a script shows players: the text arguments of `say` / `choice` / `text`…, a choice's
/// answers, script windows' lines and buttons, HUD bars' labels.
pub fn script_texts(src: &str, add: &mut dyn FnMut(&str)) {
    for a in crate::script_refs::string_args(src) {
        // say(text) / say(speaker, text) / choice(text, [options], var), choice_shown: the text arguments.
        if crate::script_api::is_text_arg(&a.func, a.arg) {
            add(&a.value);
        }
    }
    for l in crate::script_refs::list_args(src) {
        if matches!(l.func.as_str(), "choice" | "choice_shown") && l.arg == 1 {
            l.values.iter().for_each(|v| add(v));
        }
    }
    crate::script_refs::ui_texts(src).iter().for_each(|t| add(t));
}

/// The player-facing texts of the definitions in `db`: names and descriptions, quest stages and
/// what the quest editor describes, shops' titles, classes with their subclasses and features,
/// the dialog / choice texts of the definitions' triggers, common events and cut-scenes, and the
/// lock, container and trap texts of props.
pub fn db_texts(db: &crate::defs::Database, add: &mut dyn FnMut(&str)) {
    for i in &db.items {
        add(&i.name);
        add(&i.description);
        // (What a magic item's mishaps say: Hat of Many Spells.)
        for m in i.magic.iter().flat_map(|m| &m.mishaps).filter(|m| !m.text.is_empty()) {
            add(&m.text);
        }
        i.magic.iter().flat_map(|m| act_names(&m.effects)).for_each(&mut *add);
    }
    for p in &db.props {
        add(&p.name);
        if let Some(spot) = &p.use_spot {
            add(&spot.refuse_text);
        }
    }
    for c in &db.characters {
        add(&c.name);
        add(&c.description);
        // (A merchant's shop window's title.)
        if let Some(shop) = &c.shop {
            add(&shop.title);
        }
    }
    for q in &db.quests {
        add(&q.title);
        add(&q.description);
        q.stages.iter().for_each(|s| add(s));
        // What the quest editor describes: the offer, the steps' lines and actions, the rewards.
        add(&q.giver_name);
        let o = &q.offer;
        for l in o.lines.iter().chain(&o.accepted).chain(&o.declined).chain([&o.question, &o.accept, &o.decline]) {
            add(l);
        }
        for s in &q.steps {
            add(&s.giver_line);
            if let crate::quest::StepGoal::Talk { lines, speaker, .. } = &s.done {
                add(speaker);
                lines.iter().for_each(|l| add(l));
            }
            action_texts(&s.on_start, add);
            action_texts(&s.on_done, add);
        }
        action_texts(&q.rewards.actions, add);
    }
    for c in &db.common_events {
        action_texts(&c.actions, add);
    }
    for c in &db.cutscenes {
        for t in &c.tracks {
            for q in &t.cues {
                action_texts(std::slice::from_ref(&q.action), add);
            }
        }
    }
    for s in &db.spells {
        add(&s.name);
        add(&s.description);
        for p in &s.parts {
            if let crate::skills::SpellPart::Mode { name, .. } = p {
                add(name);
            }
            if let crate::skills::SpellPart::Travel { places, .. } = p {
                for pl in places.iter().filter(|pl| !pl.name.is_empty()) {
                    add(&pl.name);
                }
            }
        }
        // (The header line's components and duration: `V, S, M` is `V, G, M` in German. The
        // definition keeps the English, which the rules read: `M` asks for a focus.)
        for t in [&s.components, &s.duration] {
            if !t.is_empty() {
                add(t);
            }
        }
    }
    for a in &db.achievements {
        add(&a.name);
        add(&a.description);
    }
    for r in &db.races {
        add(&r.name);
        add(&r.description);
        for tr in &r.traits {
            add(&tr.name);
            add(&tr.description);
            act_names(&tr.effects).for_each(&mut *add);
        }
        for c in &r.choices {
            add(&c.label);
            for n in c.names.values() {
                add(n);
            }
        }
    }
    for b in &db.backgrounds {
        add(&b.name);
        add(&b.description);
    }
    // (0.39) Classes: what the creator, the character window and the level-up window show.
    for c in &db.classes {
        add(&c.name);
        add(&c.description);
        add(&c.subclass_title);
        for s in &c.subclasses {
            add(&s.name);
            add(&s.description);
        }
        for f in &c.features {
            add(&f.name);
            add(&f.text);
            act_names(&f.effects).for_each(&mut *add);
        }
    }
    for x in &db.diseases {
        add(&x.name);
        add(&x.description);
    }
    for w in &db.world_maps {
        add(&w.name);
        for p in &w.places {
            add(&p.name);
            add(&p.description);
        }
        for r in &w.routes {
            add(&r.terrain);
            add(&r.needs.text);
        }
    }
    for v in &db.vehicles {
        add(&v.name);
        add(&v.description);
    }
    for f in &db.feats {
        add(&f.name);
        add(&f.description);
        act_names(&f.effects).for_each(&mut *add);
    }
    for g in &db.gods {
        add(&g.name);
        add(&g.title);
        add(&g.description);
        add(&g.domains);
        add(&g.pantheon);
    }
    for s in &db.sounds {
        add(&s.caption);
    }
    // The character creator's colour rows.
    for f in db.models.iter().flat_map(|m| &m.features).filter(|f| !f.colors.is_empty()) {
        add(&f.label());
    }
    // Pieces the character creator offers: their names in its rows.
    for p in db.models.iter().filter_map(|m| m.part.as_ref()).filter(|p| p.offer) {
        add(&p.label());
    }
    // The bodies a race offers: their names in the character creator's *Body* row.
    for id in db.races.iter().flat_map(|r| r.bodies_male.iter().chain(&r.bodies_female)) {
        if let Some(m) = db.model(id) {
            add(m.label());
        }
    }
    crate::events::walk_db_triggers(db, &mut |site, ts| site_texts(site, ts, add));
}

/// The texts of library assets to translate: the definitions in `db` and the script functions
/// `scripts` (whole source texts), as a translation file's keys.
pub fn asset_texts<'a>(db: &crate::defs::Database, scripts: impl IntoIterator<Item = &'a str>) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut add = |s: &str| {
        if worth(s) {
            out.insert(s.to_string());
        }
    };
    db_texts(db, &mut add);
    for src in scripts {
        script_texts(src, &mut add);
    }
    out
}

/// Every player-facing text of a project, for a translation template: the game's name, its menus'
/// own entries and credits, the texts of its definitions ([`db_texts`]), the maps' titles, the
/// dialog / choice texts of the maps' triggers (maps, map objects, zones) and the texts scripts
/// (the project's and its enabled plugins') pass to `say` / `choice` / `text`….
pub fn content_texts(project: &crate::project::Project) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut add = |s: &str| {
        if worth(s) {
            out.insert(s.to_string());
        }
    };
    // The game's name (title screen).
    add(&project.config.name);
    // The menus' own entries and the Credits page.
    for e in project.config.title.entries.iter().chain(&project.config.menu.entries) {
        if let crate::menus::MenuEntry::Custom { label, detail, .. } = e {
            add(label);
            add(detail);
        }
    }
    // (The action bar's custom entries.)
    for e in &project.config.action_bar {
        if let crate::menus::BarEntry::Custom { label, detail, .. } = e {
            add(label);
            add(detail);
        }
    }
    add(&project.config.credits);
    db_texts(&project.db, &mut add);
    // The maps' titles (the map screen, its exits, the save list) and their triggers.
    for m in project.list_maps() {
        add(&project.config.map_title(&m));
        let Ok(map) = project.load_map(&m) else { continue };
        crate::events::walk_map_triggers(&m, &map, &mut |site, ts| site_texts(site, ts, &mut add));
    }
    // The project's scripts and its enabled plugins' (what a plugin's script shows players).
    let plugin_scripts = crate::plugins::enabled(project).0.into_iter().map(|(id, _)| crate::plugins::plugin_dir(&project.root, &id).join("scripts"));
    let script_files = std::iter::once(project.scripts_dir()).chain(plugin_scripts).flat_map(|d| crate::sys::files_in(&d).unwrap_or_default());
    for f in script_files {
        let Ok(src) = crate::sys::read_to_string(&f) else { continue };
        script_texts(&src, &mut add);
    }
    out
}

/// A translation file for `code` with every content text of the project: `existing`
/// translations are kept, new texts get an empty translation (shown in the original until
/// filled in). Returns the file and the keys of `existing` no longer used (kept, so nothing
/// typed is lost; delete them by hand).
pub fn template(project: &crate::project::Project, code: &str, existing: Option<LangFile>) -> (LangFile, Vec<String>) {
    let texts = content_texts(project);
    let mut file = existing.unwrap_or_default();
    if file.name.is_empty() {
        file.name = language_name(code);
    }
    let unused: Vec<String> = file.texts.keys().filter(|k| !texts.contains(*k)).cloned().collect();
    for t in texts {
        file.texts.entry(t).or_default();
    }
    (file, unused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_named_in_their_own_script() {
        assert_eq!(language_name("ja"), "日本語");
        assert_eq!(language_name("pt-BR"), "Português (Brasil)");
        assert_eq!(language_name("ZH-hant"), "繁體中文");
        assert_eq!(language_name("xx"), "xx");
    }

    fn de() -> Translations {
        let file = LangFile {
            name: "Deutsch".into(),
            texts: [("Apple".to_string(), "Apfel".to_string()), ("Hello, {player}!".into(), "Hallo, {player}!".into()), ("Unfinished".into(), String::new())].into(),
            ui: [("{} of {} unlocked".to_string(), "{} von {} freigeschaltet".to_string()), ("Lv {}".into(), "Stufe {}".into()), ("{} sold {}".into(), "{1} von {0} verkauft".into()), ("{}: {}".into(), "nope".into())].into(),
            ..Default::default()
        };
        Translations::new("de", Some(file))
    }

    #[test]
    fn content_is_looked_up_whole() {
        let t = de();
        assert_eq!(t.text("Apple"), Some("Apfel"));
        assert_eq!(t.text("Apples"), None);
        assert_eq!(t.text("Unfinished"), None, "empty translations count as missing");
        set(Some(de()));
        assert_eq!(tr("Hello, {player}!"), "Hallo, {player}!");
        assert_eq!(tr("Pear"), "Pear");
        set(None);
        assert_eq!(tr("Apple"), "Apple");
    }

    #[test]
    fn ui_texts_with_values() {
        let t = de();
        // Built in (engine/lang/de.ron) and from the project.
        assert_eq!(t.ui("New game").as_deref(), Some("Neues Spiel"));
        assert_eq!(t.ui("3 of 6 unlocked").as_deref(), Some("3 von 6 freigeschaltet"));
        assert_eq!(t.ui("Lv 12").as_deref(), Some("Stufe 12"));
        assert_eq!(t.ui("Tilda sold Apple").as_deref(), Some("Apple von Tilda verkauft"), "reordered");
        assert_eq!(t.ui("Lv "), None, "values aren't empty");
        // The bed's question, filled in by the engine (runtime/furniture.rs).
        assert_eq!(t.ui("Sleep until 07:00?").as_deref(), Some("Bis 07:00 schlafen?"));
        assert_eq!(t.ui("Not now").as_deref(), Some("Jetzt nicht"));
        assert_eq!(t.ui("a: b"), None, "keys without words of their own are ignored");
        assert_eq!(t.ui("Something else"), None);
        // A value may start with a letter of several bytes (an already translated skill name).
        assert_eq!(t.ui("Überzeugen: 3 vs DC 5 - failure").as_deref(), Some("Überzeugen: 3 gegen SG 5 - Fehlschlag"));
        assert_eq!(fill("{0}-{}-{1}{x}", &["a".into(), "b".into()]), "a-a-b{x}");
    }

    #[test]
    fn lengths_weights_and_distances_follow_the_language() {
        // English: feet, pounds and miles, as the rules count them.
        set(None);
        set_units(false);
        assert_eq!((feet(30.0), feet(5.0), feet(-10.0), pounds(240.0), pounds(0.25), miles(1.0), miles(24.0)), ("30 ft".into(), "5 ft".into(), "-10 ft".into(), "240 lb".into(), "0.25 lb".into(), "1 mile".into(), "24 miles".into()));
        // German: the SRD's metric edition (5 ft = 1.5 m, 1 lb = 0.5 kg, 1 mile = 1.5 km), its
        // decimal comma and words.
        set(Some(Translations::new("de", None)));
        set_units(metric_for("de", None));
        assert!(metric());
        assert_eq!((feet(30.0), feet(5.0), feet(15.0), feet(1.0), feet(0.0), feet(-10.0)), ("9 m".into(), "1,5 m".into(), "4,5 m".into(), "30 cm".into(), "0 m".into(), "-3 m".into()));
        assert_eq!((pounds(240.0), pounds(1.0), pounds(0.25), miles(1.0), miles(24.0)), ("120 kg".into(), "0,5 kg".into(), "0,125 kg".into(), "1,5 km".into(), "36 km".into()));
        // A template's value: the runtime fills in the length, the language its words around it.
        assert_eq!(tr_ui(&format!("You fall {}.", feet(20.0))), "Du stürzt 6 m tief.");
        // Dice with the language's letter, the ability scores' abbreviations and the armor class.
        assert_eq!((dice("1d10 fire"), dice("3/3 d10"), dice("d8+3 and 2d6")), ("1W10 fire".into(), "3/3 W10".into(), "W8+3 and 2W6".into()));
        assert_eq!((crate::srd::abilities::Ability::Str.shown(), crate::srd::abilities::Ability::Wis.shown(), tr_ui("AC").into_owned()), ("STÄ".into(), "WEI".into(), "RK".into()));
        set(None);
        assert_eq!(dice("1d10 fire"), "1d10 fire");
        set_units(false);
        // Which units: a project's file, else the built-in file, else metric but for English.
        let says = |u: Units| LangFile { units: u, ..Default::default() };
        assert!(metric_for("de", None) && metric_for("ja", None) && metric_for("nl", None));
        assert!(!metric_for("en", None) && !metric_for("en-GB", None));
        assert!(!metric_for("de", Some(&says(Units::Imperial))) && metric_for("en", Some(&says(Units::Metric))) && metric_for("fr", Some(&says(Units::Auto))));
        for (code, _) in BUILTIN {
            assert!(metric_for(code, None), "{code}: the built-in languages are metric");
        }
    }

    #[test]
    fn decimals_take_the_languages_mark() {
        // The one formatter of numbers players read (the inventory's reach in metres,
        // food and water, the photo mode's zoom, travel hours).
        set(None);
        assert_eq!((number(0.8, 1), number(0.35, 2), number(1.5, 1), number(6.0, 1), number(-0.01, 1)), ("0.8".into(), "0.35".into(), "1.5".into(), "6".into(), "0".into()));
        set(Some(Translations::new("de", None)));
        assert_eq!((number(0.8, 1), number(0.35, 2), number(1.5, 1), number(6.0, 1)), ("0,8".into(), "0,35".into(), "1,5".into(), "6".into()));
        // Inside the runtime's templates.
        assert_eq!(tr_ui(&format!("Reach       {} m", number(1.5, 1))), "Reichweite  1,5 m");
        set(None);
    }

    #[test]
    fn a_word_said_two_ways_has_a_key_per_place() {
        // English players read the word, never the key.
        set(None);
        assert_eq!((tr_ui_in("None (piece)", "None"), tr_ui_in("Light (weapon)", "Light")), ("None".into(), "Light".into()));
        // German says each place's own word.
        set(Some(Translations::new("de", None)));
        let none = ["piece", "background", "conditions"].map(|p| tr_ui_in(&format!("None ({p})"), "None"));
        assert_eq!(none, ["Ohne".to_string(), "Keiner".into(), "Keine".into()]);
        assert_eq!((tr_ui_in("Light (weapon)", "Light"), tr_ui("Light").into_owned()), ("Leicht".into(), "Licht".into()));
        // A spell's level (the fight menu) and a character's (the level-up's title).
        assert_eq!((tr_ui_in("level (spell)", "level"), tr_ui("level").into_owned()), ("Grad".into(), "Stufe".into()));
        // The SRD's German weapon property, the attack window's verb beside "Werfen", the view size.
        assert_eq!([tr_ui("Reach"), tr_ui("Strike"), tr_ui("Throw"), tr_ui("Wider"), tr_ui("Next")].map(|c| c.into_owned()), ["Weitreichend", "Zuschlagen", "Werfen", "Weiter weg", "Weiter"].map(String::from));
        // A key with its place that a language lacks falls back to the word's own translation.
        assert_eq!(tr_ui_in("Strike (nowhere)", "Strike"), "Zuschlagen");
        set(None);
    }

    #[test]
    fn badges_are_said_in_the_players_language() {
        use crate::srd::conditions::{apply, apply_buff, badge_cut, BadgeWord, Buff, Condition, ConditionSpec};
        let mut list = Vec::new();
        apply(&mut list, &ConditionSpec::new(Condition::Poisoned, 5.0));
        apply_buff(&mut list, Buff::Speed { feet: 10 }, 60.0, "item:boots@player");
        apply_buff(&mut list, Buff::Resistance { types: vec!["fire".into()] }, 60.0, "item:potion@player");
        apply_buff(&mut list, Buff::AbilityScore { ability: crate::srd::Ability::Str, score: 21 }, 60.0, "item:elixir@player");
        apply_buff(&mut list, Buff::Sense { sense: crate::srd::conditions::Sense::SeeInvisible, feet: 30 }, 60.0, "item:glasses@player");
        // As the runtime says them: the language file's abbreviations, a damage type's word cut.
        let shown = |list: &[crate::srd::conditions::ActiveCondition]| -> Vec<String> {
            list.iter().map(|a| a.badge_in(&|k, e| badge(k, e), &|what, id| badge_cut(&if what == BadgeWord::DamageType { tr_ui(id).into_owned() } else { id.to_string() }))).collect()
        };
        set(None);
        assert_eq!(shown(&list), vec!["PSN 5", "SPD 60", "FIR 60", "STR 60", "INV 60"]);
        set(Some(Translations::new("de", None)));
        assert_eq!(shown(&list), vec!["GIF 5", "TMP 60", "FEU 60", "STÄ 60", "USE 60"]);
        // The English badge stays for tests and the fight log.
        assert_eq!(list[0].badge(), "PSN 5");
        set(None);
    }

    /// No badge reads like an ability's short name (Confusion's was CON), in any language: neither an abbreviation, nor a damage
    /// type's or a skill's word cut, nor a spell's name.
    #[test]
    fn no_badge_reads_like_an_ability() {
        use crate::srd::conditions::{apply, apply_buff, badge_cut, BadgeWord, Buff, Condition, ConditionSpec, Ongoing};
        let mut list = Vec::new();
        for c in Condition::ALL {
            apply(&mut list, &ConditionSpec::new(c, 5.0));
        }
        apply_buff(&mut list, Buff::Confused, 60.0, "confusion@player");
        apply_buff(&mut list, Buff::Guarded, 60.0, "charm-person@player");
        for a in crate::srd::Ability::ALL {
            apply_buff(&mut list, Buff::Disadvantage { saves: true, attacks: false, checks: false, once: false, ability: None }, 60.0, &format!("{}@player", a.name()));
        }
        for t in crate::srd::DamageType::ALL {
            apply_buff(&mut list, Buff::Resistance { types: vec![t.id().into()] }, 60.0, &format!("item:{}@player", t.id()));
            apply(&mut list, &ConditionSpec { ongoing: Some(Ongoing { dice: "1d4".into(), damage_type: Some(t) }), seconds: 5.0, ..Default::default() });
        }
        for s in crate::srd::abilities::SKILLS {
            apply_buff(&mut list, Buff::SkillBonus { skill: s.0.into(), bonus: 1 }, 60.0, &format!("item:{}@player", s.0));
        }
        for code in std::iter::once("en").chain(BUILTIN.iter().map(|b| b.0)) {
            set((code != "en").then(|| Translations::new(code, None)));
            let short: Vec<String> = crate::srd::Ability::ALL.iter().map(|a| badge(a.short(), a.short())).collect();
            for a in &list {
                let label = a.badge_in(&|k, e| badge(k, e), &|what, id| {
                    badge_cut(&match what {
                        BadgeWord::DamageType => tr_ui(id).into_owned(),
                        BadgeWord::Skill => tr_ui(crate::srd::abilities::skill(id).map_or(id, |s| s.1)).into_owned(),
                        BadgeWord::Source => id.to_string(),
                    })
                });
                assert!(!short.iter().any(|s| label.split(' ').next() == Some(s)), "{code}: {label} for {a:?}");
            }
        }
        set(None);
        assert_eq!(list.iter().find(|a| a.source.starts_with("confusion")).map(|a| a.badge()).as_deref(), Some("CNF 60"));
    }

    #[test]
    fn template_collects_every_kind_of_text() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).unwrap();
        let texts = content_texts(&project);
        // Database (item, quest stage), a map's dialog, a script's say(), the game's name.
        // (And a spell's components and duration, from its header line.)
        for t in ["Apple", "Return to Elder Rowan.", "Halt, traveller! ... {player}? Thank the stars, you came!", "Ta-da!", "R(ust)PG example", "V, S, M", "Instantaneous", "Cunning Action: Dash", "Breath Weapon (cone)"] {
            assert!(texts.contains(t), "{t}");
        }
        assert!(!texts.iter().any(|t| t.is_empty() || t == "{self}"));
        // Existing translations stay, unknown keys are reported (and kept).
        let old = LangFile { name: String::new(), texts: [("Apple".to_string(), "Apfel".to_string()), ("Gone".to_string(), "Weg".to_string())].into(), ..Default::default() };
        let (file, unused) = template(&project, "de", Some(old));
        assert_eq!(file.name, "Deutsch");
        assert_eq!(file.texts.get("Apple").map(String::as_str), Some("Apfel"));
        assert_eq!(file.texts.get("Ta-da!").map(String::as_str), Some(""));
        assert_eq!(unused, vec!["Gone".to_string()]);
        // The example's German file covers everything.
        let de = load_file(&root, "de").unwrap();
        assert!(texts.iter().all(|t| de.texts.get(t).is_some_and(|v| !v.is_empty())));
    }

    /// The example's German file has no leftovers: every text it translates is still in the game
    /// (edit the translation along with the content, e.g. with the AI agent server's
    /// `write_translation`).
    #[test]
    fn example_translation_has_no_unused_entries() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).unwrap();
        let (_, unused) = template(&project, "de", Some(load_file(&root, "de").unwrap()));
        assert!(unused.is_empty(), "example_project/lang/de.ron translates texts the example no longer has: {unused:?}");
    }

    /// The starter library's German file is complete and has no leftovers, as the example's: every
    /// text of its assets is translated, and none it no longer has.
    #[test]
    fn starter_translation_is_complete_without_leftovers() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library");
        let project = crate::project::Project::load(&root).unwrap();
        let (file, unused) = template(&project, "de", Some(load_file(&root, "de").unwrap()));
        assert!(unused.is_empty(), "assets/starter_library/lang/de.ron translates texts the library no longer has: {unused:?}");
        let missing: Vec<&String> = file.texts.iter().filter(|(_, v)| v.is_empty()).map(|(k, _)| k).collect();
        assert!(missing.is_empty(), "assets/starter_library/lang/de.ron lacks: {missing:?}");
    }

    #[test]
    fn builtin_languages_parse_and_have_their_templates_right() {
        let german: LangFile = ron::from_str(BUILTIN[0].1).unwrap();
        assert!(german.ui.len() > 100, "{}", german.ui.len());
        for (code, src) in BUILTIN {
            let f: LangFile = ron::from_str(src).unwrap_or_else(|e| panic!("{code}: {e}"));
            assert!(!f.name.is_empty(), "{code}");
            // Every language translates the same runtime texts as German (the reference).
            let missing: Vec<&String> = german.ui.keys().filter(|k| f.ui.get(*k).is_none_or(|v| v.is_empty())).collect();
            let extra: Vec<&String> = f.ui.keys().filter(|k| !german.ui.contains_key(*k)).collect();
            assert!(missing.is_empty() && extra.is_empty(), "{code}: missing {missing:?}, not in de.ron {extra:?}");
            for (k, v) in &f.ui {
                let values = k.matches("{}").count();
                let indexed: Vec<usize> = (0..10).filter(|i| v.contains(&format!("{{{i}}}"))).collect();
                if indexed.is_empty() {
                    assert_eq!(values, v.matches("{}").count(), "{code}: placeholders of {k:?} → {v:?}");
                } else {
                    // ({0}, {1} pick values; one may be left out, e.g. an English plural "s".)
                    assert!(v.matches("{}").count() == 0 && indexed.iter().all(|i| *i < values), "{code}: placeholders of {k:?} → {v:?}");
                }
                let keys = |s: &str| {
                    let mut t: Vec<String> = s.match_indices("{key:").map(|(i, _)| s[i..].split_inclusive('}').next().unwrap_or("").to_string()).collect();
                    t.sort();
                    t
                };
                assert_eq!(keys(k), keys(v), "{code}: key tokens of {k:?} → {v:?}");
            }
        }
        // The clock's line (`runtime/lights.rs`: "Day 08:37", "Night 22:10") is the time of day's
        // word and the time, in every language (not "the 08:37th day").
        for (code, _) in BUILTIN {
            let t = Translations::new(code, None);
            for (word, line) in [("Day", "Day 08:37"), ("Night", "Night 22:10")] {
                let shown = t.ui(line).unwrap_or_else(|| panic!("{code}: {line:?} is not translated"));
                assert_eq!(shown, format!("{} {}", t.ui(word).unwrap(), &line[word.len() + 1..]), "{code}: {line:?}");
            }
        }
        assert_eq!(builtin_ui("ZH").get("New game").map(String::as_str), Some("新游戏"));
        assert_eq!(builtin_ui("pt-BR").get("New game").map(String::as_str), Some("Novo jogo"));
        assert!(builtin_ui("xx").is_empty());
    }
}
