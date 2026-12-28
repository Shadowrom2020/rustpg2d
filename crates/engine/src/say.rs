//! Messages: what the game, its rules and its loading have to say about bad data and events that did nothing
//! ("the game never panics on bad data: it says so and carries on"). `say!(Events, "Rush to: no character '{t}'")`
//! prints `[events] Rush to: no character …` on the terminal's error output, as an `eprintln!` would, and keeps the line:
//!
//! - **In a list** ([`List`], its last [`KEPT`] lines) with its [`Kind`], the game's play time, the map and, where the
//!   caller has it at hand, whose event or which thing it is about and the script function it came from ([`Place`]). The
//!   list is a game's own, as its look and its dice are (`runtime::look`): put in place while the game runs, so two games
//!   in the editor (the Play tab, a preview) don't mix their lines. A thread that works for a game takes the game's list
//!   along ([`carried`]). What is said while no list is in place (the editor's own messages) goes to one of the process
//!   ([`outside`]). The editor's Play tab lists a game's lines (`Game::said`), the autoplay prints them (`said`).
//! - **In a file**, when the program opened one ([`open_log`]: the game does, `log.txt` beside its saves): whatever is
//!   said in the process, written line by line, so a crash leaves them; a panic's message too ([`log_panics`]).
//!
//! What a program answers with (`status`, `[autoplay]`, `[perf]`, scripts' `print`) is no message: those stay `println!`
//! / `eprintln!` of their own (test `every_message_is_said`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};

/// Says a line of a kind: `say!(Events, "Show emotion: no character '{target}'")`; about a thing with its number and name
/// at hand: `say!(Game, at (e.uid, &e.name), "…")`. (A kind is a name of [`Kind`], without its path.)
#[macro_export]
macro_rules! say {
    ($kind:ident, at $thing:expr, $($t:tt)+) => {{
        let (uid, name) = $thing;
        $crate::say::said($crate::say::Kind::$kind, Some((uid, name.to_string())), format_args!($($t)+))
    }};
    ($kind:ident, $($t:tt)+) => {
        $crate::say::said($crate::say::Kind::$kind, None, format_args!($($t)+))
    };
}

macro_rules! kinds {
    ($($name:ident = $prefix:literal,)*) => {
        /// What a message is about: the word in brackets before it.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Kind {
            $(#[doc = concat!("`[", $prefix, "] …`")] $name,)*
        }

        impl Kind {
            /// Every kind, in the order of their words.
            pub const ALL: &'static [Kind] = &[$(Kind::$name,)*];

            /// The word printed in brackets before the kind's lines.
            pub fn prefix(self) -> &'static str {
                match self {
                    $(Kind::$name => $prefix,)*
                }
            }
        }
    };
}

kinds! {
    Scene = "3d",
    Achievements = "achievements",
    Assets = "assets",
    Audio = "audio",
    Camera = "camera",
    Classes = "classes",
    Cutscene = "cutscene",
    Defs = "defs",
    Editor = "editor",
    Events = "events",
    Feats = "feats",
    Form = "form",
    Fx = "fx",
    Game = "game",
    Gfx = "gfx",
    Help = "help",
    Lang = "lang",
    Library = "library",
    Map = "map",
    Mcp = "mcp",
    Models = "models",
    Packs = "packs",
    Paths = "paths",
    Pictures = "pictures",
    Plugins = "plugins",
    Render = "render",
    Routes = "routes",
    Rules = "rules",
    Script = "script",
    Settings = "settings",
    Skin = "skin",
    Starter = "starter",
    Studio = "studio",
    Timers = "timers",
    Travel = "travel",
}

impl Kind {
    /// The kind of this word (`events`).
    pub fn named(word: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.prefix() == word)
    }
}

/// Where a line was said, as far as it is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// The map being played ("" = none yet).
    pub map: String,
    /// The character, prop or item it is about, or whose event was running: its number and its name (its definition's
    /// id without one).
    pub thing: Option<(u32, String)>,
    /// The script function that was running ("" = none).
    pub function: String,
}

impl Place {
    /// The number of its thing when that stands on the map file (one that came in play, a party member of another map
    /// and the hero have numbers of the game's own).
    pub fn placed(&self) -> Option<u32> {
        self.thing.as_ref().map(|t| t.0).filter(|&uid| uid != 0 && uid < crate::state::FIRST_UID_OF_PLAY)
    }

    /// `village, Mira, greet()` ("" when nothing is known).
    pub fn said(&self) -> String {
        let mut parts = Vec::new();
        if !self.map.is_empty() {
            parts.push(self.map.clone());
        }
        parts.extend(self.thing.as_ref().map(|(uid, name)| if name.is_empty() { format!("#{uid}") } else { name.clone() }));
        if !self.function.is_empty() {
            parts.push(format!("{}()", self.function));
        }
        parts.join(", ")
    }
}

/// A kept line.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
    /// The game's play time when it was said (the last time), in seconds.
    pub at: f64,
    /// How often it was said in a short while (an event trying again each frame is one line).
    pub times: u32,
    pub place: Place,
}

impl Line {
    /// The line in a list or a file: `12.3 s  village, Mira  [events] Rush to: … (10 times)`
    /// (one line, also of a text of several: ` | ` between them).
    pub fn whole(&self) -> String {
        let place = self.place.said();
        let place = if place.is_empty() { String::new() } else { format!("{place}  ") };
        let times = if self.times > 1 { format!(" ({} times)", self.times) } else { String::new() };
        format!("{:.1} s  {place}[{}] {}{times}", self.at, self.kind.prefix(), self.text.replace('\n', " | "))
    }
}

/// Lines a list keeps: the newest.
pub const KEPT: usize = 400;
/// A line said again within this many of the last ones is counted there, not kept again.
const AGAIN: usize = 16;

#[derive(Debug, Default)]
struct Kept {
    lines: VecDeque<Line>,
    /// The play time and the map of the game whose list it is.
    now: f64,
    map: String,
}

impl Kept {
    /// Keeps a line, the newest last; the line as it is kept now.
    fn keep(&mut self, kind: Kind, text: String, place: Place) -> Line {
        let from = self.lines.len().saturating_sub(AGAIN);
        let again = self.lines.iter().skip(from).position(|l| l.kind == kind && l.text == text && l.place == place).and_then(|i| self.lines.remove(from + i));
        let line = Line { kind, text, at: self.now, times: again.map_or(1, |l| l.times.saturating_add(1)), place };
        if self.lines.len() >= KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(line.clone());
        line
    }
}

/// Kept lines, a handle to them: a game's own, or the process's ([`outside`]).
#[derive(Clone, Debug, Default)]
pub struct List(Arc<Mutex<Kept>>);

impl List {
    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The lines, the newest last.
    pub fn lines(&self) -> Vec<Line> {
        self.lock().lines.iter().cloned().collect()
    }

    /// Forgets the lines.
    pub fn clear(&self) {
        self.lock().lines.clear();
    }

    /// How often each kind was said, of the lines kept: `events:2,travel:1` (`-`: nothing).
    pub fn counts(&self) -> String {
        let kept = self.lock();
        let of = |k: Kind| kept.lines.iter().filter(|l| l.kind == k).map(|l| l.times).sum::<u32>();
        let said: Vec<String> = Kind::ALL.iter().map(|&k| (k, of(k))).filter(|c| c.1 > 0).map(|(k, n)| format!("{}:{n}", k.prefix())).collect();
        if said.is_empty() { "-".into() } else { said.join(",") }
    }

    /// The play time and the map its lines are said at from now on.
    pub(crate) fn now(&self, time: f64, map: &str) {
        let mut kept = self.lock();
        kept.now = time;
        if kept.map != map {
            kept.map = map.to_string();
        }
    }

    /// Puts the list in place on this thread until the returned guard is dropped: what is said here is kept in it, and a
    /// game made here takes it for its own (so it has what was said while its project was read).
    pub fn enter(&self) -> Entered {
        listen_to_gfx();
        Entered(CURRENT.with(|c| c.borrow_mut().replace(self.clone())))
    }
}

/// A list is in place while this lives ([`List::enter`]).
#[must_use = "the list is in place only while the guard lives"]
pub struct Entered(Option<List>);

impl Drop for Entered {
    fn drop(&mut self) {
        let before = self.0.take();
        // (Not `with`: a thread that ends may have let go of it already.)
        let _ = CURRENT.try_with(|c| *c.borrow_mut() = before);
    }
}

thread_local! {
    /// The list in place on this thread.
    static CURRENT: RefCell<Option<List>> = const { RefCell::new(None) };
    /// Whose event is running, and which script function.
    static THING: RefCell<Option<(u32, String)>> = const { RefCell::new(None) };
    static FUNCTION: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Changes the list in place for `list` (a game's list goes in, what was there comes back, and the other way round).
pub(crate) fn exchange(list: &mut Option<List>) {
    CURRENT.with(|c| std::mem::swap(&mut *c.borrow_mut(), list));
}

/// The list in place on this thread, if there is one.
pub fn here() -> Option<List> {
    CURRENT.try_with(|c| c.borrow().clone()).ok().flatten()
}

/// The list of what is said while no other is in place: the editor's own messages.
pub fn outside() -> &'static List {
    static OUTSIDE: OnceLock<List> = OnceLock::new();
    OUTSIDE.get_or_init(List::default)
}

/// `work` for another thread, with this thread's list along: `spawn(say::carried(move || …))`.
pub fn carried<R>(work: impl FnOnce() -> R) -> impl FnOnce() -> R {
    let list = here();
    move || {
        let _in = list.as_ref().map(List::enter);
        work()
    }
}

/// While it lives, lines are about this thing or from this function ([`about`], [`in_function`]).
#[must_use = "the place is known only while the guard lives"]
pub struct Known {
    thing: Option<Option<(u32, String)>>,
    function: Option<String>,
}

/// Whose event runs until the guard is dropped (`None`: nobody's, a map's or a zone's).
pub fn about(thing: Option<(u32, String)>) -> Known {
    Known { thing: Some(THING.with(|t| t.replace(thing))), function: None }
}

/// The script function that runs until the guard is dropped.
pub fn in_function(name: &str) -> Known {
    Known { thing: None, function: Some(FUNCTION.with(|f| f.replace(name.to_string()))) }
}

impl Drop for Known {
    fn drop(&mut self) {
        if let Some(t) = self.thing.take() {
            let _ = THING.try_with(|c| c.replace(t));
        }
        if let Some(f) = self.function.take() {
            let _ = FUNCTION.try_with(|c| c.replace(f));
        }
    }
}

/// Prints a message and keeps it: what [`say!`] calls.
pub fn said(kind: Kind, thing: Option<(u32, String)>, text: std::fmt::Arguments) {
    let text = text.to_string();
    eprintln!("[{}] {text}", kind.prefix()); // (Printed: this is what prints them.)
    keep(kind, thing, text);
}

fn keep(kind: Kind, thing: Option<(u32, String)>, text: String) {
    let thing = thing.or_else(|| THING.try_with(|t| t.borrow().clone()).ok().flatten());
    let function = FUNCTION.try_with(|f| f.borrow().clone()).unwrap_or_default();
    let list = here().unwrap_or_else(|| outside().clone());
    let line = {
        let mut kept = list.lock();
        let map = kept.map.clone();
        kept.keep(kind, text, Place { map, thing, function })
    };
    // (Said over and over: the file has it at 1, 10, 100… times.)
    if is_power_of_ten(line.times) {
        if let Some(log) = log().as_mut() {
            log.write(&line.whole());
        }
    }
}

fn is_power_of_ten(n: u32) -> bool {
    n > 0 && 10u32.pow(n.ilog10()) == n
}

/// `gfx` lies below the engine and prints its own messages: they are kept too.
fn listen_to_gfx() {
    gfx::logging::listen(|line| {
        let (kind, text) = line.strip_prefix('[').and_then(|l| l.split_once("] ")).and_then(|(word, text)| Some((Kind::named(word)?, text))).unwrap_or((Kind::Gfx, line));
        keep(kind, None, text.to_string());
    });
}

// ---------------------------------------------------------------- the file

/// The log's file name, in the folder of the saves.
pub const LOG_FILE: &str = "log.txt";
/// Bytes a log takes at most: then it says so and ends (a panic is still written). What went wrong first tells most, and
/// a message said over and over is written a few times only.
const LOG_MOST: u64 = 4 * 1024 * 1024;

struct Log {
    file: std::fs::File,
    written: u64,
    most: u64,
    full: bool,
}

impl Log {
    /// The file begun anew with its first line.
    fn begin(path: &Path, head: &str, most: u64) -> std::io::Result<Log> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        // (Emptied, then added to at its end: a second game started beside this one leaves no hole in the file.)
        std::fs::File::create(path)?;
        let file = std::fs::OpenOptions::new().append(true).open(path)?;
        let mut log = Log { file, written: 0, most, full: false };
        log.write(head);
        Ok(log)
    }

    /// Adds a line, at once: nothing waits in memory for a crash to lose. (A disk that is full loses it: no message of a
    /// message.)
    fn write(&mut self, line: &str) {
        if self.full {
            return;
        }
        if self.written + line.len() as u64 > self.most {
            self.full = true;
            let _ = self.file.write_all(format!("The log ends here: it has reached {} MB.\n", self.most / (1024 * 1024)).as_bytes());
            return;
        }
        self.written += line.len() as u64 + 1;
        let _ = self.file.write_all(format!("{line}\n").as_bytes());
    }
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn log() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the log of a game with its saves in `saves` goes: `log.txt` there; `RUSTPG_LOG=PATH` says another file,
/// `RUSTPG_LOG=0` none. A test binary writes none unless it is asked.
pub fn log_path(saves: &Path) -> Option<PathBuf> {
    log_path_for(std::env::var("RUSTPG_LOG").ok().as_deref(), saves, crate::paths::under_test().is_some())
}

fn log_path_for(asked: Option<&str>, saves: &Path, test: bool) -> Option<PathBuf> {
    match asked.map(str::trim) {
        Some("0") => None,
        None | Some("") => (!test).then(|| saves.join(LOG_FILE)),
        Some(path) => Some(PathBuf::from(path)),
    }
}

/// Begins the process's log at `path`, anew: `head` first, then what was said before in the list in place here, then each
/// line as it is said.
pub fn open_log(path: &Path, head: &str) -> std::io::Result<()> {
    let before = here().unwrap_or_else(|| outside().clone()).lines();
    let mut new = Log::begin(path, head, LOG_MOST)?;
    before.iter().for_each(|l| new.write(&l.whole()));
    *log() = Some(new);
    Ok(())
}

/// Writes a line into the log alone (what the game draws with): nothing without a log.
pub fn log_note(line: &str) {
    if let Some(log) = log().as_mut() {
        log.write(line);
    }
}

/// From now on a panic's message goes into the log before what happened until now (the terminal; a message box on Windows,
/// `desktop.rs`).
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // (Never waiting: the thread that panicked may be the one that was writing.)
        let mut held = match LOG.try_lock() {
            Ok(l) => Some(l),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        };
        if let Some(log) = held.as_mut().and_then(|l| l.as_mut()) {
            let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no message)".into());
            // (Past the end of a full log too: why the game stopped is what the file is read for.)
            log.full = false;
            log.most = u64::MAX;
            log.write(&format!("[panic] thread '{}'{at}: {what}", std::thread::current().name().unwrap_or("?")));
        }
        drop(held);
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(list: &List) -> Vec<String> {
        list.lines().iter().map(Line::whole).collect()
    }

    #[test]
    fn a_line_is_kept_with_its_kind_time_and_place() {
        let list = List::default();
        let _in = list.enter();
        crate::say!(Defs, "items.ron:\n{} unread", 1);
        list.now(12.34, "village");
        crate::say!(Game, at (7, "Mira"), "no way");
        {
            let _a = about(Some((9, "gate".into())));
            let _f = in_function("open_up");
            let id = "sad";
            crate::say!(Events, "no emotion '{id}'");
        }
        crate::say!(Events, "no emotion");
        assert_eq!(texts(&list), ["0.0 s  [defs] items.ron: | 1 unread", "12.3 s  village, Mira  [game] no way", "12.3 s  village, gate, open_up()  [events] no emotion 'sad'", "12.3 s  village  [events] no emotion"]);
        assert_eq!(list.counts(), "defs:1,events:2,game:1");
        let lines = list.lines();
        assert_eq!((lines[1].place.placed(), lines[3].place.placed()), (Some(7), None));
        // The hero's number, and one of a thing that came in play, are on no map file.
        let of = |uid| Place { thing: Some((uid, String::new())), ..Default::default() }.placed();
        assert_eq!((of(crate::character::HERO_UID), of(crate::state::DROPPED_UID_BASE), of(3)), (None, None, Some(3)));
        list.clear();
        assert_eq!(list.counts(), "-");
    }

    #[test]
    fn the_newest_lines_are_kept_and_a_repeated_one_is_counted() {
        let list = List::default();
        let _in = list.enter();
        for i in 0..KEPT + 10 {
            crate::say!(Fx, "line {i}");
        }
        let lines = list.lines();
        assert_eq!((lines.len(), lines[0].text.as_str(), lines[KEPT - 1].text.as_str()), (KEPT, "line 10", "line 409"));
        list.clear();
        // Two that say theirs every frame are two lines, the one said last at the end.
        for _ in 0..12 {
            crate::say!(Fx, "a");
            crate::say!(Fx, "b");
        }
        crate::say!(Fx, "a");
        assert_eq!(texts(&list), ["0.0 s  [fx] b (12 times)", "0.0 s  [fx] a (13 times)"]);
        assert_eq!(list.counts(), "fx:25");
    }

    /// Two lists on one thread don't mix, a thread's work is said in the list of who asked for it, and without a list a
    /// line goes to the process's.
    #[test]
    fn a_line_goes_to_the_list_in_place() {
        let (one, two) = (List::default(), List::default());
        let work = {
            let _in = one.enter();
            crate::say!(Fx, "one");
            {
                let _in = two.enter();
                crate::say!(Fx, "two");
            }
            crate::say!(Fx, "one again");
            crate::threads::run_side_by_side(&[1, 2, 3], 3, &|i| crate::say!(Assets, "picture {i}"));
            carried(|| crate::say!(Map, "read beside the frame"))
        };
        std::thread::spawn(work).join().unwrap();
        crate::say!(Fx, "said outside, by a test");
        assert_eq!(two.counts(), "fx:1");
        assert_eq!(one.counts(), "assets:3,fx:2,map:1");
        assert!(outside().lines().iter().any(|l| l.text == "said outside, by a test"));
    }

    #[test]
    fn gfx_messages_are_kept_under_their_own_words() {
        let list = List::default();
        let _in = list.enter();
        gfx::logging::write("warn", "[audio] no sound device: none");
        gfx::logging::write("error", "no word before it");
        gfx::logging::write("info", "an answer, not a message");
        assert_eq!(texts(&list), ["0.0 s  [audio] no sound device: none", "0.0 s  [gfx] no word before it"]);
    }

    #[test]
    fn where_the_log_goes() {
        let saves = Path::new("saves");
        assert_eq!(log_path_for(None, saves, false), Some(saves.join("log.txt")));
        assert_eq!(log_path_for(None, saves, true), None, "a test writes none");
        assert_eq!(log_path_for(Some("0"), saves, false), None);
        assert_eq!(log_path_for(Some("x/a.log"), saves, true), Some("x/a.log".into()));
        assert_eq!(log_path(saves), None, "this is a test");
    }

    /// The log: its first line, a line at a time, its end, begun anew by the next start.
    #[test]
    fn the_log_is_written_line_by_line_and_ends_at_its_size() {
        let dir = std::env::temp_dir().join(format!("rustpg-say-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("saves").join(LOG_FILE);
        let mut log = Log::begin(&path, "Glen", 30).unwrap();
        log.write("a line");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Glen\na line\n", "there before the log is closed");
        log.write("too long for what is left of it");
        log.write("lost");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Glen\na line\nThe log ends here: it has reached 0 MB.\n");
        let _second = Log::begin(&path, "Glen again", 30).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Glen again\n");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Outside tests the engine and what is built on it print messages with [`say!`] alone: an `eprintln!` is lost to the
    /// Play tab and the log. An answer (`[perf]`, a tool's error) says why in a comment beginning `(Printed:` on its line.
    #[test]
    fn every_message_is_said() {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else if e.path().extension().is_some_and(|x| x == "rs") {
                    out.push(e.path());
                }
            }
        }
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for of in ["src", "../gfx/src", "../content/src", "../editor-core/src", "../studio/src", "../game/src"] {
            walk(&here.join(of), &mut files);
        }
        // (Modules that are only built for tests.)
        files.retain(|f| !f.file_name().is_some_and(|n| n.to_string_lossy().ends_with("tests.rs")) && !f.ends_with("golden.rs") && !f.ends_with("snapshots.rs") && !f.components().any(|c| c.as_os_str() == "tests"));
        assert!(files.len() > 300, "the sources are found: {}", files.len());
        let mut printed = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
            // (A module of tests: from its `#[cfg(test)]` to the bracket that closes it.)
            let mut test = false;
            let lines: Vec<&str> = text.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                if l.starts_with("#[cfg(") && l.contains("test") && lines.get(i + 1).is_some_and(|n| n.contains("mod ") && n.ends_with('{')) {
                    test = true;
                } else if test && *l == "}" {
                    test = false;
                }
                let code = l.trim_start();
                if !test && !code.starts_with("//") && (code.contains("eprintln!(") || code.contains("eprint!(")) && !code.contains("(Printed:") {
                    printed.push(format!("{}:{}: {code}", f.display(), i + 1));
                }
            }
        }
        assert!(printed.is_empty(), "say these with say!(Kind, …) (crate::say):\n{}", printed.join("\n"));
    }
}
