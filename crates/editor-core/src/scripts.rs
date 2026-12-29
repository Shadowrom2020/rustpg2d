//! Scripts for an editor of them, without its window: where the cursor is (in code, in a
//! string argument of which call), what to suggest there (the script API, the project's own
//! functions and ids), the signature of the call being written, what typing a bracket or Enter
//! adds, how a script is painted, and what is wrong in a text before it is saved.

use std::collections::HashMap;
use std::path::PathBuf;

use rustpg_engine::defs::Database;

pub use rustpg_engine::script_api::{ApiFn, Arg, API};

use crate::workspace::Workspace;

pub const KEYWORDS: &[&str] = &[
    "fn", "let", "const", "if", "else", "while", "loop", "for", "in", "return", "break", "continue", "switch", "do", "until", "true", "false",
    "private", "throw", "try", "catch", "import", "export", "as", "global", "this",
];

/// The engine's lexer: tokens covering every byte (comments and whitespace included).
use rustpg_engine::script_refs::Lexeme as Tk;

/// Splits source into contiguous tokens covering every byte: (kind, start, end).
fn lex(src: &str) -> Vec<(Tk, usize, usize)> {
    rustpg_engine::script_refs::lex(src).into_iter().map(|t| (t.kind, t.start, t.end)).collect()
}

/// Names of `fn` definitions in a source (the engine's finder).
pub fn defined_functions(src: &str) -> Vec<String> {
    rustpg_engine::script_refs::functions(src).into_iter().map(|f| f.name).collect()
}

/// Functions defined in a source with their parameter names: `fn name(a, b)`.
pub fn defined_signatures(src: &str) -> Vec<(String, Vec<String>)> {
    rustpg_engine::script_refs::functions(src).into_iter().map(|f| (f.name, f.params)).collect()
}

/// `let` / `const` names in a source.
fn local_names(src: &str) -> Vec<String> {
    let toks: Vec<_> = lex(src).into_iter().filter(|t| t.0 != Tk::Space && t.0 != Tk::Comment).collect();
    let mut v: Vec<String> = toks
        .windows(2)
        .filter(|w| w[0].0 == Tk::Ident && matches!(&src[w[0].1..w[0].2], "let" | "const") && w[1].0 == Tk::Ident)
        .map(|w| src[w[1].1..w[1].2].to_string())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// What a piece of a script is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Comment,
    Str,
    Num,
    Keyword,
    /// A function of the script API.
    Api,
    /// Another function (the project's own, or anything called).
    Func,
    /// `SELF`.
    Const,
    Text,
    Punct,
}

/// A script as pieces to paint, covering every byte: (what, start, end). `user_fns`: the
/// functions the project's scripts define.
pub fn paint(src: &str, user_fns: &[String]) -> Vec<(Paint, usize, usize)> {
    let toks = lex(src);
    let next_sig = |k: usize| toks[k + 1..].iter().find(|t| t.0 != Tk::Space).map(|t| &src[t.1..t.2]);
    toks.iter()
        .enumerate()
        .map(|(k, &(kind, s, e))| {
            let text = &src[s..e];
            let what = match kind {
                Tk::Comment => Paint::Comment,
                Tk::Str { .. } => Paint::Str,
                Tk::Num => Paint::Num,
                Tk::Space => Paint::Text,
                Tk::Punct => Paint::Punct,
                Tk::Ident if KEYWORDS.contains(&text) => Paint::Keyword,
                Tk::Ident if text == "SELF" => Paint::Const,
                Tk::Ident if next_sig(k) == Some("(") && API.iter().any(|f| f.name == text) => Paint::Api,
                Tk::Ident if next_sig(k) == Some("(") || user_fns.iter().any(|f| f == text) => Paint::Func,
                Tk::Ident => Paint::Text,
            };
            (what, s, e)
        })
        .collect()
}

/// The innermost function call around a position.
#[derive(Clone, Debug, PartialEq)]
pub struct CallAt {
    pub name: String,
    pub arg: usize,
    /// The first argument when it is a complete string literal (teleport's map).
    pub first: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// In code; `partial` = identifier being typed (from byte `start`).
    Code { partial: String, start: usize },
    /// Inside a string literal (content typed so far from byte `start`).
    Str { partial: String, start: usize },
    Comment,
}

/// Where the cursor is (`prefix` = the text before it) and the call it is in.
pub fn analyze(prefix: &str) -> (Place, Option<CallAt>) {
    struct Frame {
        name: Option<String>,
        arg: usize,
        first: Option<String>,
    }
    let toks = lex(prefix);
    let mut stack: Vec<Frame> = Vec::new();
    let mut last_ident: Option<String> = None;
    for &(kind, s, e) in &toks {
        let t = &prefix[s..e];
        match kind {
            Tk::Space | Tk::Comment => continue,
            Tk::Punct if t == "(" => stack.push(Frame { name: last_ident.take(), arg: 0, first: None }),
            Tk::Punct if t == "[" || t == "{" => stack.push(Frame { name: None, arg: 0, first: None }),
            Tk::Punct if t == ")" || t == "]" || t == "}" => {
                stack.pop();
            }
            Tk::Punct if t == "," => {
                if let Some(f) = stack.last_mut() {
                    f.arg += 1;
                }
            }
            Tk::Str { closed: true } if t.starts_with('"') => {
                if let Some(f) = stack.last_mut() {
                    if f.arg == 0 && f.first.is_none() {
                        f.first = Some(t[1..t.len() - 1].to_string());
                    }
                }
            }
            _ => {}
        }
        last_ident = (kind == Tk::Ident).then(|| t.to_string());
    }
    let call = stack.iter().rev().find(|f| f.name.is_some()).map(|f| CallAt { name: f.name.clone().unwrap(), arg: f.arg, first: f.first.clone() });
    // The direct call only counts for string arguments (not inside nested [..]).
    let direct = stack.last().filter(|f| f.name.is_some()).map(|f| CallAt { name: f.name.clone().unwrap(), arg: f.arg, first: f.first.clone() });
    let place = match toks.last() {
        Some(&(Tk::Comment, s, e)) if !prefix[s..e].starts_with("/*") || !prefix[s..e].ends_with("*/") => Place::Comment,
        Some(&(Tk::Str { closed: false }, s, e)) if prefix[s..].starts_with('"') => Place::Str { partial: prefix[s + 1..e].to_string(), start: s + 1 },
        Some(&(Tk::Ident, s, e)) => Place::Code { partial: prefix[s..e].to_string(), start: s },
        _ => Place::Code { partial: String::new(), start: prefix.len() },
    };
    match place {
        Place::Str { .. } => (place, direct),
        _ => (place, call),
    }
}

/// A completion suggestion.
#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
    pub insert: String,
    pub label: String,
    pub detail: String,
}

/// What the project knows, for completion.
pub struct Known<'a> {
    pub db: &'a Database,
    pub maps: &'a [String],
    pub spawns: &'a HashMap<String, Vec<String>>,
    pub targets: &'a [String],
    pub flags: &'a [String],
    pub vars: &'a [String],
    pub functions: &'a [String],
    /// The project's script functions with their parameter names (signature hints).
    pub signatures: &'a [(String, Vec<String>)],
    /// Faction ids (the World page).
    pub factions: &'a [String],
}

/// The kind of the argument a call expects at `arg` (its first overload that has one).
pub fn arg_kind(name: &str, arg: usize) -> Option<Arg> {
    rustpg_engine::script_api::arg_kinds(name, arg).next()
}

fn rank(mut v: Vec<Cand>, partial: &str) -> Vec<Cand> {
    let p = partial.to_lowercase();
    v.retain(|c| p.is_empty() || c.insert.to_lowercase().contains(&p) || c.detail.to_lowercase().contains(&p));
    v.sort_by_key(|c| (!c.insert.to_lowercase().starts_with(&p), c.insert.clone()));
    v.dedup_by(|a, b| a.insert == b.insert);
    v.truncate(40);
    v
}

pub fn candidates(place: &Place, call: Option<&CallAt>, known: &Known, src: &str, force: bool) -> Vec<Cand> {
    let c = |insert: &str, detail: &str| Cand { insert: insert.to_string(), label: insert.to_string(), detail: detail.to_string() };
    match place {
        Place::Comment => Vec::new(),
        Place::Str { partial, .. } => {
            let Some(call) = call else { return Vec::new() };
            let db = known.db;
            let list: Vec<Cand> = match arg_kind(&call.name, call.arg) {
                Some(Arg::Item) => db.items.iter().map(|d| c(&d.id, &d.name)).collect(),
                Some(Arg::Map) => known.maps.iter().map(|m| c(m, "map")).collect(),
                Some(Arg::Spawn) => call.first.as_ref().and_then(|m| known.spawns.get(m)).into_iter().flatten().map(|s| c(s, "spawn point")).collect(),
                Some(Arg::Sound) => db.sounds.iter().map(|d| c(&d.id, &d.file)).collect(),
                Some(Arg::Quest) => db.quests.iter().map(|q| c(&q.id, &q.title)).collect(),
                Some(Arg::Skill) => rustpg_engine::srd::abilities::proficiency_choices().iter().map(|id| c(id, &rustpg_engine::srd::abilities::proficiency_name(id))).collect(),
                Some(Arg::Spell) => db.spells.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Texture) => db.textures.iter().map(|q| c(&q.id, &q.image)).collect(),
                Some(Arg::State) => {
                    let mut v: Vec<Cand> = db.props.iter().flat_map(|p| p.state_names().into_iter().map(|s| (s, p.name.clone()))).map(|(s, p)| c(&s, &p)).collect();
                    v.sort_by(|a, b| a.insert.cmp(&b.insert));
                    v
                }
                Some(Arg::Target) => known.targets.iter().map(|t| c(t, if t == "self" { "the trigger's owner" } else if t == "player" { "the player" } else { "entity" })).collect(),
                Some(Arg::Flag) => known.flags.iter().map(|f| c(f, "flag")).collect(),
                Some(Arg::Var) => known.vars.iter().map(|v| c(v, "variable")).collect(),
                Some(Arg::Func) => known.functions.iter().map(|f| c(f, "script function")).collect(),
                Some(Arg::Dir) => ["up", "down", "left", "right"].iter().map(|d| c(d, "direction")).collect(),
                Some(Arg::Character) => db.characters.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Achievement) => db.achievements.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Prop) => db.props.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Common) => db.common_events.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Class) => db.classes.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Disease) => db.diseases.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Feat) => db.feats.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::God) => db.gods.iter().map(|q| c(&q.id, &q.name)).collect(),
                Some(Arg::Faction) => known.factions.iter().map(|f| c(f, "faction")).collect(),
                Some(Arg::Recipe) => db.recipes.iter().map(|q| c(&q.id, db.item(&q.result).map_or(q.result.as_str(), |d| d.name.as_str()))).collect(),
                Some(Arg::Station) => {
                    let mut v: Vec<String> = db.recipes.iter().map(|r| r.station.clone()).filter(|s| !s.is_empty()).collect();
                    v.sort();
                    v.dedup();
                    v.iter().map(|s| c(s, "crafting station")).collect()
                }
                Some(Arg::Effect) => rustpg_engine::srd::Condition::ALL.iter().map(|k| c(k.id(), k.name())).collect(),
                Some(Arg::Weather) => {
                    let mut v: Vec<Cand> = rustpg_engine::map::WeatherKind::ALL.iter().map(|k| c(k.id(), k.label())).collect();
                    v.push(c("default", "the map's own weather"));
                    v
                }
                _ => Vec::new(),
            };
            rank(list, partial)
        }
        Place::Code { partial, .. } => {
            // Without a typed prefix only Ctrl+Space lists everything.
            if partial.is_empty() && !force {
                return Vec::new();
            }
            let mut v: Vec<Cand> = Vec::new();
            for f in API {
                if v.iter().any(|x| x.insert == f.name) {
                    continue;
                }
                let sigs: Vec<String> = API.iter().filter(|g| g.name == f.name).map(signature).collect();
                // Deprecated ones say so (and what replaces them); new ones since when.
                let detail = match (f.deprecated, f.since) {
                    (Some(instead), _) => format!("DEPRECATED: use {instead}. {}", f.doc),
                    (None, "") => f.doc.to_string(),
                    (None, v) => format!("{} (since {v})", f.doc),
                };
                let label = if f.deprecated.is_some() { format!("{} (deprecated)", sigs.join("  |  ")) } else { sigs.join("  |  ") };
                v.push(Cand { insert: f.name.to_string(), label, detail });
            }
            for f in known.functions {
                v.push(Cand { insert: f.clone(), label: format!("{f}()"), detail: "script function".into() });
            }
            for l in local_names(src) {
                v.push(c(&l, "variable"));
            }
            for k in KEYWORDS {
                v.push(c(k, "keyword"));
            }
            v.push(c("SELF", "uid of the trigger's owner (-1 = none)"));
            let mut v = rank(v, partial);
            if partial.is_empty() {
                v.sort_by_key(|c| (c.detail == "keyword", c.insert.clone()));
            }
            v.retain(|x| x.insert != *partial);
            v
        }
    }
}

pub fn signature(f: &ApiFn) -> String {
    let ps: Vec<&str> = f.params.iter().map(|p| p.0).collect();
    format!("{}({})", f.name, ps.join(", "))
}

/// The call being written, for a hint above the text: its parameters, which of them the
/// cursor is in, and what the function does. Engine functions first (the overload that has
/// the current argument), then the project's own (`signatures`).
pub fn signature_of(call: &CallAt, signatures: &[(String, Vec<String>)]) -> Option<(Vec<String>, String)> {
    match API.iter().filter(|f| f.name == call.name).find(|f| f.params.len() > call.arg).or_else(|| API.iter().find(|f| f.name == call.name)) {
        Some(f) => Some((f.params.iter().map(|p| p.0.to_string()).collect(), f.doc.to_string())),
        None => {
            let (_, ps) = signatures.iter().find(|(n, _)| *n == call.name)?;
            Some((ps.clone(), "script function".to_string()))
        }
    }
}

/// The suggestions open under the cursor.
#[derive(Clone, Debug, Default)]
pub struct Completion {
    pub cands: Vec<Cand>,
    pub sel: usize,
    /// Char range replaced when accepting (start .. cursor).
    pub start: usize,
    pub cursor: usize,
    /// Opened with Ctrl+Space (stays open without a typed prefix).
    pub forced: bool,
}

/// The suggestions for the cursor at char `ci` of `text` (`None`: none to show). `typed`:
/// something was just typed; `force`: asked for with Ctrl+Space; `open`: a list is open.
pub fn complete(text: &str, ci: usize, known: &Known, typed: bool, force: bool, open: Option<&Completion>) -> Option<Completion> {
    let b = byte_of(text, ci);
    let (place, call) = analyze(&text[..b]);
    // Right after "(" or "," an id argument (item, map, sheet, function, ...) offers its ids at
    // once, inserted with their quotes.
    let id_arg = matches!(&place, Place::Code { partial, .. } if partial.is_empty()) && text[..b].trim_end().ends_with(['(', ',']) && call.as_ref().and_then(|c| arg_kind(&c.name, c.arg)).is_some_and(Arg::is_id);
    let start_b = match &place {
        Place::Code { start, .. } | Place::Str { start, .. } => *start,
        Place::Comment => b,
    };
    let show = match &place {
        Place::Str { .. } => typed || force || open.is_some(),
        Place::Code { partial, .. } => !partial.is_empty() || force,
        Place::Comment => false,
    };
    let cands = if id_arg && (typed || force || open.is_some()) {
        let ids = candidates(&Place::Str { partial: String::new(), start: b }, call.as_ref(), known, text, force);
        ids.into_iter().map(|c| Cand { insert: format!("\"{}\"", c.insert), ..c }).collect()
    } else if show {
        candidates(&place, call.as_ref(), known, text, force)
    } else {
        Vec::new()
    };
    let moved = open.is_some_and(|c| c.cursor != ci) && !typed;
    if cands.is_empty() || moved {
        return None;
    }
    let sel = open.map_or(0, |c| c.sel).min(cands.len() - 1);
    Some(Completion { cands, sel, start: text[..start_b].chars().count(), cursor: ci, forced: force })
}

/// Takes suggestion `k` of `comp` into `text`. Returns where the cursor goes (a char index).
pub fn accept_at(text: &mut String, comp: &Completion, k: usize) -> Option<usize> {
    let cand = comp.cands.get(k)?;
    let prefix = text[..byte_of(text, comp.cursor)].to_string();
    let is_str = matches!(analyze(&prefix).0, Place::Str { .. });
    Some(accept(text, comp, cand, is_str))
}

/// What typing adds by itself, after the text changed with the cursor now at char `ci`:
/// the indent of a new line (`enter`), the closer of a bracket or quote just typed (`typed`),
/// and nothing twice when a closer is typed over the one put there. Returns where the cursor
/// goes when it moves.
pub fn after_typing(text: &mut String, ci: usize, typed: Option<char>, enter: bool) -> Option<usize> {
    let b = byte_of(text, ci);
    if enter && text[..b].ends_with('\n') {
        let prev = text[..b - 1].rsplit('\n').next().unwrap_or("");
        let mut indent: String = prev.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        if prev.trim_end().ends_with('{') {
            indent.push_str("    ");
        }
        // Typing Enter in front of '}' keeps it one level back.
        if text[b..].trim_start_matches([' ', '\t']).starts_with('}') && indent.len() >= 4 && !prev.trim_end().ends_with('{') {
            indent.truncate(indent.len() - 4);
        }
        if !indent.is_empty() {
            text.insert_str(b, &indent);
            return Some(ci + indent.chars().count());
        }
        return None;
    }
    let c = typed?;
    // A '}' typed as the first thing on its line goes one step back (four spaces or a tab).
    let mut moved = None;
    let (mut b, mut ci) = (b, ci);
    if c == '}' && text[..b].ends_with('}') {
        let start = text[..b - 1].rfind('\n').map_or(0, |i| i + 1);
        let indent = &text[start..b - 1];
        if !indent.is_empty() && indent.chars().all(|ch| ch == ' ' || ch == '\t') {
            let cut = if indent.ends_with('\t') {
                1
            } else {
                let spaces = indent.len() - indent.trim_end_matches(' ').len();
                match spaces % 4 {
                    0 => 4.min(spaces),
                    n => n,
                }
            };
            text.replace_range(b - 1 - cut..b - 1, "");
            (b, ci) = (b - cut, ci - cut);
            moved = Some(ci);
        }
    }
    let next = text[b..].chars().next();
    let closer = match c {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        _ => None,
    };
    if matches!(c, ')' | ']' | '}' | '"') && next == Some(c) && b > 0 {
        // Typed over an auto-inserted closer: drop the duplicate.
        text.remove(b);
        return moved;
    }
    let Some(cl) = closer else { return moved };
    let line_before = text[..b].rsplit('\n').next().unwrap_or("");
    let open_quote = c != '"' || line_before.matches('"').count() % 2 == 1;
    let free = next.is_none_or(|n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ';'));
    if open_quote && free {
        text.insert(b, cl);
        return Some(ci);
    }
    None
}

/// The function name the char at `ci` of `text` is in ("" when it is in none).
pub fn word_at(text: &str, ci: usize) -> &str {
    let b = byte_of(text, ci);
    let start = text[..b].rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + 1);
    let end = text[b..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(text.len(), |i| b + i);
    &text[start..end]
}

/// Something wrong in a script's text.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// The bytes it is about, and their line (from 1).
    pub span: (usize, usize),
    pub line: usize,
    pub message: String,
    pub warning: bool,
}

impl Workspace {
    /// The project's script files, by their names (`main.rhai`).
    pub fn script_names(&self) -> Vec<(String, PathBuf)> {
        self.project.script_files().into_iter().map(|p| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), p)).collect()
    }

    /// The functions the project's scripts define with their parameters; `instead`: the text
    /// of one file as it is being edited, in place of what its file holds.
    pub fn script_signatures(&self, instead: Option<(&PathBuf, &str)>) -> Vec<(String, Vec<String>)> {
        let mut all = Vec::new();
        for f in self.project.script_files() {
            match instead {
                Some((path, text)) if *path == f => all.extend(defined_signatures(text)),
                _ => all.extend(std::fs::read_to_string(&f).map(|src| defined_signatures(&src)).unwrap_or_default()),
            }
        }
        all
    }

    /// The functions a script of the project can call besides the API's: those of every script
    /// file (also of one that doesn't compile: its error is said, not each call of its functions)
    /// and of the enabled plugins.
    pub fn known_functions(&self) -> std::collections::BTreeSet<String> {
        self.script_signatures(None).into_iter().map(|(n, _)| n).chain(self.refs.plugin_functions.iter().cloned()).collect()
    }

    /// What is wrong in `text`, a script of the project not saved yet: ids that aren't there,
    /// functions called or named in strings that nothing defines (`functions`: those the
    /// project's scripts have), and what the compiler says.
    pub fn script_issues(&self, text: &str, functions: &[String]) -> Vec<Issue> {
        let known: std::collections::BTreeSet<String> = functions.iter().chain(&self.refs.plugin_functions).cloned().collect();
        let ids = rustpg_engine::script_refs::check_script(text, &self.project.db, &self.refs.maps, &self.refs.spawns);
        let calls = rustpg_engine::script_refs::unknown_calls(text, &known);
        let mut out: Vec<Issue> = ids.into_iter().chain(calls).map(|i| Issue { span: i.span, line: i.line, message: i.message, warning: i.warning }).collect();
        for a in rustpg_engine::script_refs::function_refs(text) {
            if !known.contains(&a.value) {
                out.push(Issue { span: a.span, line: a.line, message: format!("{}(): there is no script function {}()", a.func, a.value), warning: false });
            }
        }
        if let Err(e) = rustpg_engine::script::ScriptHost::new().compile_check(text) {
            // (The compiler names a line: the whole of it is marked.)
            let line = crate::problems::message_line(&e).unwrap_or(1);
            let start: usize = text.split_inclusive('\n').take(line.saturating_sub(1)).map(str::len).sum();
            let end = start + text[start.min(text.len())..].lines().next().map_or(0, str::len);
            out.push(Issue { span: (start.min(text.len()), end.min(text.len()).max(start.min(text.len()))), line, message: e, warning: false });
        }
        out.sort_by_key(|i| i.span.0);
        out
    }

    /// Where a script error of the running game is (`Game::script_errors`): the script file and
    /// the char its line starts at, as *Go there* opens it. `None`: it names no place.
    pub fn script_error_place(&self, error: &str) -> Option<(PathBuf, usize)> {
        let files: Vec<(PathBuf, String)> = self.project.script_files().into_iter().filter_map(|f| std::fs::read_to_string(&f).ok().map(|src| (f, src))).collect();
        let (file, line) = error_place(error, &files)?;
        let src = &files.iter().find(|(f, _)| *f == file)?.1;
        let start: usize = src.split_inclusive('\n').take(line.saturating_sub(1)).map(|l| l.chars().count()).sum();
        Some((file, start))
    }

    /// Where an event the running game recorded (`Game::recorded_events`) is written: the placed thing or the zone whose event
    /// it is, on its map; the map's own events; the definition of a character, prop, item, quest or common event. What the
    /// game does of itself leads to the thing it was about. `None`: nothing of this project (a timer, a thing gone since).
    pub fn event_place(&self, event: &rustpg_engine::runtime::Event) -> Option<crate::search::Target> {
        use crate::search::Target;
        use rustpg_engine::refactor::RefKind;
        use rustpg_engine::runtime::{Cause, Whose};
        let on_map = |map: &str, there: &dyn Fn(&rustpg_engine::map::Map) -> bool| match &self.doc {
            Some(d) if d.map.name == map => there(&d.map),
            _ => self.maps.iter().any(|m| m == map) && self.project.load_map(map).is_ok_and(|m| there(&m)),
        };
        let placed = |map: &str, uid: u32| on_map(map, &|m| m.entity(uid).is_some()).then(|| Target::Entity(map.to_string(), uid));
        let def = |kind: RefKind, id: &str| self.project.db.has(kind, id).then(|| Target::Def(kind, id.to_string()));
        match &event.cause {
            Cause::Trigger { whose, .. } => match whose {
                Whose::Placed { map, uid } => placed(map, *uid),
                Whose::Definition { kind, def: id } => def(crate::mapedit::kind_ref(*kind), id),
                Whose::Zone { map, uid, .. } => on_map(map, &|m| m.zones.iter().any(|z| z.uid == *uid)).then(|| Target::Zone(map.clone(), *uid)),
                Whose::Map(map) => self.maps.contains(map).then(|| Target::MapTriggers(map.clone())),
                Whose::Item(id) => def(RefKind::Item, id),
            },
            Cause::Quest(id) => def(RefKind::Quest, id),
            Cause::Common(id) => def(RefKind::CommonEvent, id),
            Cause::Timer(_) | Cause::Game => event.owner.as_ref().and_then(|(uid, _)| placed(&event.map, *uid)),
        }
    }

    /// Where a message of the running game was said (`Game::said`): a script error's line, the script function that ran,
    /// the thing on its map whose event it was, else the map. `None`: it names no place of this project.
    pub fn said_place(&self, line: &rustpg_engine::say::Line) -> Option<crate::search::Target> {
        use crate::search::Target;
        let place = &line.place;
        if let Some((file, at)) = line.text.strip_prefix("error: ").and_then(|e| self.script_error_place(e)) {
            return Some(Target::Script(file, at));
        }
        if !place.function.is_empty() {
            let found = self.project.script_files().into_iter().find_map(|f| {
                let at = crate::search::script_functions(&std::fs::read_to_string(&f).ok()?).into_iter().find(|(name, _)| *name == place.function)?.1;
                Some(Target::Script(f, at))
            });
            if found.is_some() {
                return found;
            }
        }
        if !self.maps.contains(&place.map) {
            return None;
        }
        let there = |uid: &u32| match &self.doc {
            Some(d) if d.map.name == place.map => d.map.entity(*uid).is_some(),
            _ => self.project.load_map(&place.map).is_ok_and(|m| m.entity(*uid).is_some()),
        };
        Some(place.placed().filter(there).map_or_else(|| Target::Map(place.map.clone()), |uid| Target::Entity(place.map.clone(), uid)))
    }
}

/// Where an error of the game's scripts is, among `files` (path and text): the file and the
/// line (1-based). A file that didn't compile is named first (`main.rhai: Syntax error … (line
/// 4, position 2)`); an error while running names the function (`calling greet(): …`, or
/// deeper `… in call to function 'helper'`), whose file is the one that defines it, and the
/// first line Rhai gives is in that function's file.
pub fn error_place(error: &str, files: &[(PathBuf, String)]) -> Option<(PathBuf, usize)> {
    // (The first line Rhai names is where it went wrong; later ones are where it was called from.)
    let line = error.find("(line ").and_then(|i| error[i + 6..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()).unwrap_or(1);
    let named = |name: &str| files.iter().find(|(f, _)| f.file_name().is_some_and(|n| n == name)).map(|(f, _)| f.clone());
    if let Some(file) = error.split_once(".rhai: ").and_then(|(head, _)| named(&format!("{}.rhai", head.trim()))) {
        return Some((file, line));
    }
    let function = error
        .split_once("in call to function '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map(|(f, _)| f.to_string())
        .or_else(|| error.strip_prefix("calling ").and_then(|rest| rest.split_once("()")).map(|(f, _)| f.trim().to_string()))?;
    let file = files.iter().find(|(_, src)| defined_functions(src).contains(&function)).map(|(f, _)| f.clone())?;
    Some((file, line))
}

/// The byte char `ci` of `text` starts at.
pub fn byte_of(text: &str, ci: usize) -> usize {
    text.char_indices().nth(ci).map_or(text.len(), |(b, _)| b)
}

/// Inserts a completion: replaces the typed part and moves the cursor behind it.
fn accept(text: &mut String, comp: &Completion, cand: &Cand, place_is_str: bool) -> usize {
    let (a, b) = (byte_of(text, comp.start), byte_of(text, comp.cursor));
    let mut ins = cand.insert.clone();
    let after = &text[b..];
    let api_fn = !place_is_str && (API.iter().any(|f| f.name == ins) || cand.label.ends_with("()"));
    if api_fn && !after.starts_with('(') {
        // name() with the cursor between the parentheses.
        ins.push_str("()");
        text.replace_range(a..b, &ins);
        return comp.start + ins.chars().count() - 1;
    }
    if !place_is_str && cand.detail == "keyword" && !matches!(ins.as_str(), "true" | "false" | "this") && !after.starts_with(' ') {
        ins.push(' ');
    }
    // In a string: complete the closing quote and continue after it.
    let skip = usize::from(place_is_str && after.starts_with('"'));
    if place_is_str && skip == 0 {
        ins.push('"');
    }
    text.replace_range(a..b, &ins);
    comp.start + ins.chars().count() + skip
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_error_of_the_game_leads_to_its_file_and_line() {
        let dir = rustpg_engine::paths::test_scratch("script-errors");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rhai"), "fn greet() {\n    let a = 1;\n    helper();\n}\n\nfn plain() {\n    no_such_thing();\n}\n").unwrap();
        std::fs::write(dir.join("util.rhai"), "fn helper() {\n\n    let b = nope;\n}\n").unwrap();
        std::fs::write(dir.join("broken.rhai"), "fn ok() {}\n\nfn x( {\n").unwrap();
        // The errors as the game has them: a file that doesn't compile, a call that fails deeper
        // down, one that fails in the function called.
        let mut host = rustpg_engine::script::ScriptHost::new();
        host.load_dir(&dir);
        let mut world = rustpg_engine::state::WorldState::default();
        host.call(&mut world, "greet", None);
        host.call(&mut world, "plain", None);
        assert_eq!(host.errors.len(), 3, "{:?}", host.errors);
        let files: Vec<(PathBuf, String)> = ["main.rhai", "util.rhai", "broken.rhai"].iter().map(|f| (dir.join(f), std::fs::read_to_string(dir.join(f)).unwrap())).collect();
        let place = |e: &str| error_place(e, &files).map(|(f, line)| (f.file_name().unwrap().to_string_lossy().to_string(), line));
        let at = |part: &str| host.errors.iter().find(|e| e.contains(part)).unwrap_or_else(|| panic!("{part}: {:?}", host.errors)).clone();
        assert_eq!(place(&at("broken.rhai")), Some(("broken.rhai".into(), 3)));
        assert_eq!(place(&at("greet")), Some(("util.rhai".into(), 3)), "{}", at("greet"));
        assert_eq!(place(&at("plain")), Some(("main.rhai".into(), 7)), "{}", at("plain"));
        // A line run in the game's console (*Run in the game*) that fails in a project function:
        // listed as `console LINE: …`, at that function's line.
        let (r, _) = host.eval(&mut world, "greet()");
        let console = format!("console greet(): {}", r.unwrap_err());
        assert_eq!(place(&console), Some(("util.rhai".into(), 3)), "{console}");
        assert_eq!(place(&format!("console nothing(): {}", host.eval(&mut world, "nothing()").0.unwrap_err())), None, "the typed line itself: no file");
        assert_eq!(place("something else entirely"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_message_of_the_game_leads_to_its_script_its_thing_or_its_map() {
        use crate::search::Target;
        use rustpg_engine::say::{Kind, Line, Place};
        let dir = rustpg_engine::paths::test_scratch("said-place");
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/util.rhai"), "// é\nfn helper() {\n    nope();\n}\n").unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let map = ws.maps[0].clone();
        let mut m = ws.project.load_map(&map).unwrap();
        let uid = m.alloc_uid();
        m.entities.push(rustpg_engine::entity::EntityInstance::new(uid, rustpg_engine::entity::EntityKind::Prop, "none", 16.0, 16.0));
        rustpg_engine::map::io::save(&m, &ws.project.map_path(&map)).unwrap();
        ws.doc = None;
        let at = |text: &str, thing: Option<u32>, function: &str, map: &str| ws.said_place(&Line { kind: Kind::Events, text: text.into(), at: 0.0, times: 1, place: Place { map: map.into(), thing: thing.map(|t| (t, String::new())), function: function.into() } });
        let script = dir.join("scripts/util.rhai");
        assert_eq!(at("error: calling helper(): Function not found: nope () (line 3, position 5)", Some(uid), "helper", &map), Some(Target::Script(script.clone(), 19)));
        assert_eq!(at("revive: nobody", Some(uid), "helper", &map), Some(Target::Script(script, 5)));
        assert_eq!(at("no character", Some(uid), "", &map), Some(Target::Entity(map.clone(), uid)));
        assert_eq!(at("no character", Some(uid + 1), "gone", &map), Some(Target::Map(map.clone())), "what is gone leads to the map");
        assert_eq!(at("no character", None, "", ""), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An event the running game recorded leads to where it is written, and nowhere once that is gone.
    #[test]
    fn a_recorded_event_leads_to_its_place() {
        use crate::search::Target;
        use rustpg_engine::events::TriggerOn;
        use rustpg_engine::refactor::RefKind;
        use rustpg_engine::runtime::{Cause, Event, Whose};
        let dir = rustpg_engine::paths::test_scratch("event-place");
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let map = ws.maps[0].clone();
        let mut m = ws.project.load_map(&map).unwrap();
        let (uid, zone) = (m.alloc_uid(), m.alloc_uid());
        m.entities.push(rustpg_engine::entity::EntityInstance::new(uid, rustpg_engine::entity::EntityKind::Prop, "none", 16.0, 16.0));
        m.zones.push(rustpg_engine::map::Zone { name: "gate".into(), uid: zone, x: 1, y: 1, w: 2, h: 2, triggers: Vec::new(), kind: rustpg_engine::map::ZoneKind::Trigger, loot: None, shape: Default::default() });
        rustpg_engine::map::io::save(&m, &ws.project.map_path(&map)).unwrap();
        ws.doc = None;
        ws.project.db.items.push(rustpg_engine::defs::ItemDef { id: "bell".into(), ..Default::default() });
        ws.project.db.reindex();
        let at = |cause: Cause, owner: Option<u32>| ws.event_place(&Event { id: 1, cause, owner: owner.map(|u| (u, "it".into())), map: map.clone(), at: 0.0, steps: Vec::new(), more: 0, from: 0, times: 1 });
        let of = |whose: Whose| at(Cause::Trigger { on: TriggerOn::Interact, whose, at: 0 }, None);
        assert_eq!(of(Whose::Placed { map: map.clone(), uid }), Some(Target::Entity(map.clone(), uid)));
        assert_eq!(of(Whose::Placed { map: map.clone(), uid: 9999 }), None, "a thing that came in play, or is gone");
        assert_eq!(of(Whose::Zone { map: map.clone(), uid: zone, name: "gate".into() }), Some(Target::Zone(map.clone(), zone)));
        assert_eq!(of(Whose::Zone { map: "nowhere".into(), uid: zone, name: "gate".into() }), None);
        assert_eq!(of(Whose::Map(map.clone())), Some(Target::MapTriggers(map.clone())));
        assert_eq!(of(Whose::Item("bell".into())), Some(Target::Def(RefKind::Item, "bell".into())));
        assert_eq!(of(Whose::Definition { kind: rustpg_engine::entity::EntityKind::Item, def: "bell".into() }), Some(Target::Def(RefKind::Item, "bell".into())));
        assert_eq!(at(Cause::Quest("none".into()), None), None);
        assert_eq!(at(Cause::Game, Some(uid)), Some(Target::Entity(map.clone(), uid)));
        assert_eq!((at(Cause::Game, None), at(Cause::Timer("t".into()), None)), (None, None));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn context_at_cursor() {
        let (p, c) = analyze("fn a() {\n    give_item(\"po");
        assert_eq!(p, Place::Str { partial: "po".into(), start: 24 });
        assert_eq!(c.unwrap(), CallAt { name: "give_item".into(), arg: 0, first: None });
        let (p, c) = analyze("teleport(\"forest\", \"we");
        assert!(matches!(p, Place::Str { .. }));
        assert_eq!(c.unwrap(), CallAt { name: "teleport".into(), arg: 1, first: Some("forest".into()) });
        let (p, c) = analyze("if has_it");
        assert_eq!(p, Place::Code { partial: "has_it".into(), start: 3 });
        assert!(c.is_none());
        // Inside a nested list the string isn't the call's argument.
        let (p, c) = analyze("patrol(\"guard\", [[1, 2], \"x");
        assert!(matches!(p, Place::Str { .. }) && c.is_none());
        assert_eq!(analyze("say(\"hi\"); // give_item(\"").0, Place::Comment);
        assert_eq!(arg_kind("teleport", 1), Some(Arg::Spawn));
        assert_eq!(arg_kind("say", 1), Some(Arg::Line));
    }

    #[test]
    fn suggestions() {
        let mut db = Database::default();
        db.quests.push(rustpg_engine::quest::QuestDef { id: "pest_control".into(), title: "Pest Control".into(), ..Default::default() });
        let maps = vec!["village".to_string(), "forest".to_string()];
        let spawns: HashMap<String, Vec<String>> = [("forest".to_string(), vec!["west".to_string(), "cave".to_string()])].into();
        let none: Vec<String> = Vec::new();
        let funcs = vec!["guard_talk".to_string()];
        let sigs = vec![("guard_talk".to_string(), vec!["who".to_string(), "times".to_string()])];
        let known = Known { db: &db, maps: &maps, spawns: &spawns, targets: &none, flags: &none, vars: &none, functions: &funcs, signatures: &sigs, factions: &none };
        let get = |src: &str| {
            let (p, c) = analyze(src);
            candidates(&p, c.as_ref(), &known, src, false).into_iter().map(|c| c.insert).collect::<Vec<_>>()
        };
        assert_eq!(get("teleport(\"forest\", \""), vec!["cave", "west"]);
        assert_eq!(get("teleport(\"f"), vec!["forest"]);
        assert_eq!(get("start_quest(\"pe"), vec!["pest_control"]);
        assert_eq!(get("then_call(\""), vec!["guard_talk"]);
        // Spell effects: callbacks complete script functions, effects the textures.
        assert_eq!(get("aim(\""), vec!["guard_talk"]);
        assert_eq!(get("fly(\"fireball\", x, y, \""), vec!["guard_talk"]);
        assert!(get("light_").contains(&"light_at".to_string()));
        assert!(get("heal_a").contains(&"heal_area".to_string()));
        assert!(get("player_").contains(&"player_max_hp".to_string()));
        // Signature hints after every comma, also for the project's own functions.
        let hint = |src: &str| analyze(src).1.and_then(|c| signature_of(&c, &sigs).map(|(ps, _)| format!("{}({})", c.name, ps.join(", "))));
        for (src, want) in [
            ("light_at(player_x() + 1, ", "light_at(x, y, radius, seconds)"),
            ("fly(\"fireball\", x, y, \"f\", ", "fly(texture, x, y, function, options)"),
            ("say(\"Mira\", ", "say(speaker, text)"),
            ("guard_talk(1, ", "guard_talk(who, times)"),
            ("patrol(\"guard\", [[1, 2], ", "patrol(target, points)"),
        ] {
            assert!(hint(src).is_some_and(|h| h.starts_with(want)), "{src}: {:?}", hint(src));
        }
        assert_eq!(defined_signatures("fn a() {}\nfn guard_talk(who, times) { a(); }"), vec![("a".to_string(), vec![]), ("guard_talk".to_string(), vec!["who".to_string(), "times".to_string()])]);
        let code = get("let total = 1; tot");
        assert_eq!(code.first().map(String::as_str), Some("total"), "{code:?}");
        assert!(get("stop_pa").starts_with(&["stop_patrol".to_string()]));
        assert!(get("guard").contains(&"guard_talk".to_string()));
    }


    #[test]
    fn scripts_are_painted_and_their_functions_found() {
        let src = "fn a() { say(\"x\"); b(1); } // c\nfn b(n) {}";
        assert_eq!(defined_functions(src), vec!["a", "b"]);
        let pieces = paint(src, &[]);
        let of = |t: &str| pieces.iter().find(|p| &src[p.1..p.2] == t).map(|p| p.0);
        assert_eq!(of("fn"), Some(Paint::Keyword));
        assert_eq!(of("say"), Some(Paint::Api));
        assert_eq!(of("b"), Some(Paint::Func));
        assert_eq!(of("// c"), Some(Paint::Comment));
        assert_eq!(of("\"x\""), Some(Paint::Str));
        assert_eq!(pieces.iter().map(|p| p.2 - p.1).sum::<usize>(), src.len(), "every byte is in a piece");
    }

    #[test]
    fn typing_closes_brackets_and_indents() {
        // A bracket gets its closer, the cursor stays between them.
        let mut t = "say(".to_string();
        assert_eq!(after_typing(&mut t, 4, Some('('), false), Some(4));
        assert_eq!(t, "say()");
        // The closer typed over the one put there isn't there twice.
        let mut t = "say())".to_string();
        assert_eq!(after_typing(&mut t, 5, Some(')'), false), None);
        assert_eq!(t, "say()");
        // Enter after an opening brace indents a level; in front of the closing one, none.
        let mut t = "fn a() {\n".to_string();
        assert_eq!(after_typing(&mut t, 9, None, true), Some(13));
        assert_eq!(t, "fn a() {\n    ");
        let mut t = "    if x {\n        y();\n}".to_string();
        assert_eq!(after_typing(&mut t, 24, None, true), Some(28));
        // A '}' typed first on its line goes back a step; elsewhere on a line it stays.
        let mut t = "fn a() {\n    say(1);\n    }".to_string();
        assert_eq!(after_typing(&mut t, 26, Some('}'), false), Some(22));
        assert_eq!(t, "fn a() {\n    say(1);\n}");
        let mut t = "if x {\n    if y {\n        z();\n        }".to_string();
        assert_eq!(after_typing(&mut t, 40, Some('}'), false), Some(36));
        assert!(t.ends_with("\n    }"), "{t:?}");
        let mut t = "\t\t}".to_string();
        assert_eq!(after_typing(&mut t, 3, Some('}'), false), Some(2));
        assert_eq!(t, "\t}");
        let mut t = "let m = #{a: 1}".to_string();
        assert_eq!(after_typing(&mut t, 15, Some('}'), false), None);
        assert_eq!(t, "let m = #{a: 1}");
        // A suggestion taken: the name with its brackets, the cursor inside them.
        let db = Database::default();
        let (none, spawns): (Vec<String>, HashMap<String, Vec<String>>) = Default::default();
        let known = Known { db: &db, maps: &none, spawns: &spawns, targets: &none, flags: &none, vars: &none, functions: &none, signatures: &[], factions: &none };
        let mut t = "give_it".to_string();
        let comp = complete(&t, 7, &known, true, false, None).unwrap();
        assert_eq!(comp.cands[0].insert, "give_item");
        assert_eq!(accept_at(&mut t, &comp, 0), Some(10));
        assert_eq!(t, "give_item()");
        assert_eq!(word_at("  guard_talk(1)", 6), "guard_talk");
    }

    /// A call of a function nothing has is said by the script's own check, the project's and the
    /// agents'; one that another file or a plugin has isn't (E5 of the editor's complete test).
    #[test]
    fn a_call_of_a_function_nothing_has_is_a_problem() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("unknown-call");
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        ws.add_plugin_from_library("calendar").unwrap();
        ws.save_all().unwrap();
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/other.rhai"), "fn elsewhere() {\n    say(\"Hello\");\n}\n").unwrap();
        ws.refresh_refs();
        let of_plugin = ws.refs.plugin_functions.first().cloned().expect("the calendar's functions");
        let text = format!("fn walk() {{\n    elsewhere();\n    {of_plugin}();\n    no_such_function();\n}}\n");
        std::fs::write(dir.join("scripts/main.rhai"), &text).unwrap();
        ws.refresh_refs();
        ws.refresh_problems();
        let said: Vec<String> = ws.problems.list.iter().filter(|p| p.area == crate::problems::Area::Scripts).map(|p| p.line()).collect();
        assert_eq!(said, ["error [scripts] main.rhai:4: there is no function no_such_function(): neither the scripts nor the script API have it"]);
        let functions: Vec<String> = ws.script_signatures(None).into_iter().map(|(n, _)| n).collect();
        let issues = ws.script_issues(&text, &functions);
        assert_eq!(issues.iter().map(|i| (i.line, i.warning)).collect::<Vec<_>>(), [(4, false)], "{:?}", issues.iter().map(|i| &i.message).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// No false alarm about calls in what comes with the editor: the example's scripts and its
    /// plugins', the starter library's and its plugins'.
    #[test]
    fn the_scripts_that_come_with_the_editor_call_only_what_there_is() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for place in ["example_project", "assets/starter_library"] {
            let place = root.join(place);
            let read = |dir: &std::path::Path| -> Vec<(std::path::PathBuf, String)> { rustpg_engine::project::script_files_in(dir).into_iter().map(|f| (f.clone(), std::fs::read_to_string(f).unwrap())).collect() };
            let own = read(&place.join("scripts"));
            let mut sets = vec![own.clone()];
            for p in std::fs::read_dir(place.join("plugins")).unwrap().flatten() {
                sets.push(read(&p.path().join("scripts")));
            }
            assert!(sets.len() > 2 && sets.iter().all(|s| !s.is_empty()), "{}", place.display());
            let mut wrong = Vec::new();
            for files in &sets {
                // (A plugin may call the project's functions; the project its enabled plugins': none does here.)
                let known = files.iter().chain(&own).flat_map(|(_, src)| defined_functions(src)).collect();
                for (f, src) in files {
                    wrong.extend(rustpg_engine::script_refs::unknown_calls(src, &known).into_iter().map(|i| format!("{}:{}: {}", f.display(), i.line, i.message)));
                }
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        }
    }
}
