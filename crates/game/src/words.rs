//! The commands of an automated run (`RUSTPG_AUTOPLAY`, the manual's `17-testing.md`): one table, a command a line in alphabetical
//! order, so two branches that each add one meet only when their names are neighbours, and below it what each does.
//! `Autoplay::step` (main.rs) looks here. A new command: its line, its function and its entry in the manual (the test
//! `autoplay_docs_are_complete` reads this table).

use super::*;
use rustpg_engine::runtime::input::{inject, key_from_name, MouseInject};

/// What the run does after a command.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The next command, in the same frame.
    Command,
    /// A frame of the game first.
    Frame,
    /// The run ends.
    Quit,
}

/// What a command does, with its whole line (its own name first).
pub type Run = fn(&mut Autoplay, &Game, &[String]) -> Next;

/// The commands and what each does, in alphabetical order (a test keeps it so).
pub const WORDS: &[(&str, Run)] = &[
    ("alignment", Autoplay::faith_words),
    ("answer", Autoplay::answer_word),
    ("attackanswer", Autoplay::attackanswer_word),
    ("attune", Autoplay::skill_words),
    ("bagtab", Autoplay::bagtab_word),
    ("bar", Autoplay::skill_words),
    ("barpick", Autoplay::skill_words),
    ("builder", Autoplay::builder_word),
    ("call", Autoplay::skill_words),
    ("cast", Autoplay::skill_words),
    ("chasm", Autoplay::chasm_word),
    ("chasmmenu", Autoplay::chasmmenu_word),
    ("click", Autoplay::click_words),
    ("clickenemy", Autoplay::click_words),
    ("clickpx", Autoplay::clickpx_word),
    ("close", Autoplay::close_word),
    ("console", Autoplay::console_word),
    ("craft", Autoplay::craft_word),
    ("crit", Autoplay::skill_words),
    ("desc", Autoplay::desc_word),
    ("detail", Autoplay::detail_word),
    ("drag", Autoplay::drag_word),
    ("encounters", Autoplay::skill_words),
    ("equip", Autoplay::skill_words),
    ("filter", Autoplay::filter_word),
    ("formation", Autoplay::formation_word),
    ("formwin", Autoplay::formwin_word),
    ("god", Autoplay::faith_words),
    ("hold", Autoplay::hold_word),
    ("hover", Autoplay::hover_word),
    ("hoverpx", Autoplay::hoverpx_word),
    ("hud", Autoplay::hud_word),
    ("increase", Autoplay::increase_word),
    ("keydown", Autoplay::keydown_word),
    ("keyup", Autoplay::keyup_word),
    ("lead", Autoplay::lead_word),
    ("learn", Autoplay::skill_words),
    ("levelup", Autoplay::levelup_word),
    ("lock", Autoplay::lock_word),
    ("lootbody", Autoplay::skill_words),
    ("lootslot", Autoplay::lootslot_word),
    ("mapbtn", Autoplay::mapbtn_word),
    ("mastery", Autoplay::mastery_word),
    ("minigame", Autoplay::minigame_word),
    ("opt", Autoplay::opt_word),
    ("partyrow", Autoplay::partyrow_word),
    ("prepare", Autoplay::skill_words),
    ("press", Autoplay::press_word),
    ("quit", Autoplay::quit_word),
    ("rclick", Autoplay::click_words),
    ("rclickpx", Autoplay::rclickpx_word),
    ("reflections", Autoplay::reflections_word),
    ("rhold", Autoplay::rhold_word),
    ("said", Autoplay::said_word),
    ("seed", Autoplay::skill_words),
    ("select", Autoplay::select_word),
    ("settime", Autoplay::settime_word),
    ("shop", Autoplay::shop_word),
    ("shot", Autoplay::shot_word),
    ("slot", Autoplay::slot_word),
    ("slotdrag", Autoplay::slotdrag_word),
    ("spawners", Autoplay::spawners_word),
    ("status", Autoplay::status_word),
    ("talkto", Autoplay::click_words),
    ("travelclick", Autoplay::travelclick_word),
    ("turn", Autoplay::turn_word),
    ("type", Autoplay::type_word),
    ("unattune", Autoplay::skill_words),
    ("unprepare", Autoplay::skill_words),
    ("use", Autoplay::skill_words),
    ("wait", Autoplay::wait_word),
    ("waitmap", Autoplay::waitmap_word),
    ("waitparty", Autoplay::waitparty_word),
    ("waitpeace", Autoplay::waitpeace_word),
    ("waitturn", Autoplay::waitturn_word),
    ("wheel", Autoplay::wheel_word),
    ("window", Autoplay::window_word),
    ("wintab", Autoplay::wintab_word),
];

/// What `word` does, when it is a command.
pub fn find(word: &str) -> Option<Run> {
    WORDS.iter().find(|(w, _)| *w == word).map(|(_, run)| *run)
}

/// The words of a line by number, "" for one that isn't there (0 = the command itself).
fn args<'a>(cmd: &'a [String]) -> impl Fn(usize) -> &'a str + 'a {
    |i| cmd.get(i).map(String::as_str).unwrap_or("")
}

/// The words of a line as numbers, 0.5 for one that isn't there or is none.
fn secs(cmd: &[String]) -> impl Fn(usize) -> f32 + '_ {
    |i| args(cmd)(i).parse::<f32>().unwrap_or(0.5)
}

/// A click at `p`: a frame pressed, a frame let go, a frame resting there.
fn click(frames: &mut std::collections::VecDeque<MouseInject>, p: Vec2, b: MouseButton) {
    frames.push_back(MouseInject { pos: p, pressed: vec![b], down: vec![b], ..Default::default() });
    frames.push_back(MouseInject { pos: p, released: vec![b], ..Default::default() });
    frames.push_back(MouseInject { pos: p, ..Default::default() });
}

impl Autoplay {
    fn hold_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        self.held = arg(1).split('+').filter_map(key_from_name).collect();
        self.timer = secs(2);
        inject(&self.held, &[]);
        Next::Frame
    }

    /// keydown KEY[+KEY]: hold keys while the next commands run · keyup [KEY]: let go
    /// (all without a key)
    fn keydown_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        self.sticky.extend(arg(1).split('+').filter_map(key_from_name));
        inject(&self.sticky, &[]);
        self.timer = 0.05;
        Next::Frame
    }

    fn keyup_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let up: Vec<_> = arg(1).split('+').filter_map(key_from_name).collect();
        self.sticky.retain(|k| !up.is_empty() && !up.contains(k));
        inject(&self.sticky, &[]);
        self.timer = 0.05;
        Next::Frame
    }

    fn press_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let keys: Vec<_> = arg(1).split('+').filter_map(key_from_name).collect();
        let down = [keys.as_slice(), self.sticky.as_slice()].concat();
        inject(&down, &keys); // held too, so "shift+g" works
        // Let one frame consume the press, then idle a little.
        self.timer = 0.1;
        Next::Frame
    }

    /// answer: E as `press e`, only while a dialog box is open (its line closed, a choice's first option
    /// taken), else nothing: talks to nobody after a fight
    fn answer_word(&mut self, game: &Game, _cmd: &[String]) -> Next {
        if !game.dialog_showing() {
            return Next::Command;
        }
        let down = [&[KeyCode::E][..], self.sticky.as_slice()].concat();
        inject(&down, &[KeyCode::E]);
        self.timer = 0.1;
        Next::Frame
    }

    /// click X Y [right]: mouse click on a tile (tile coordinates)
    /// talkto NAME: right-click the character named NAME where it stands now (walks
    /// there and talks)
    fn click_words(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        let p = if arg(0) == "clickenemy" {
            let Some((x, y)) = game.nearest_enemy_tile() else { return Next::Command };
            game.tile_to_screen(x, y)
        } else if arg(0) == "talkto" {
            // (The rest of the line: names have spaces, "Warden Elm".)
            let name = cmd[1.min(cmd.len())..].join(" ");
            let Some(p) = game.talkto_point(&name) else {
                say!("[autoplay] talkto: nobody named '{name}' here");
                return Next::Command;
            };
            // (The click is made all the same, as a player's would be; the script reads why nobody answers.)
            if let Some(why) = game.talkto_misses(&name, p) {
                say!("[autoplay] talkto: failed: '{name}' {why}");
            }
            p
        } else {
            game.tile_to_screen(secs(1), secs(2))
        };
        let b = if matches!(arg(0), "rclick" | "talkto") { MouseButton::Right } else { MouseButton::Left };
        click(&mut self.mouse_frames, p, b);
        Next::Frame
    }

    /// hover X Y: the pointer moved over tile (X, Y) without a click (it rests there
    /// after; `status` then says what it marks: `marked=`)
    fn hover_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        let p = game.tile_to_screen(secs(1), secs(2));
        self.mouse_frames.push_back(MouseInject { pos: p, ..Default::default() });
        Next::Frame
    }

    /// hoverpx X Y / clickpx X Y / rclickpx X Y: the pointer at screen point (X, Y) (the pixels of a
    /// `shot`), without a click or with a right-click: for what is drawn upright there
    /// (a door on a wall) rather than the ground's tile
    fn hoverpx_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        self.mouse_frames.push_back(MouseInject { pos: px(secs(1), secs(2)), ..Default::default() });
        Next::Frame
    }

    fn rclickpx_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        click(&mut self.mouse_frames, px(secs(1), secs(2)), MouseButton::Right);
        Next::Frame
    }

    fn clickpx_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        click(&mut self.mouse_frames, px(secs(1), secs(2)), MouseButton::Left);
        Next::Frame
    }

    /// rhold X Y SECS: press the right mouse button on a tile and keep it down for SECS
    fn rhold_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        let p = game.tile_to_screen(secs(1), secs(2));
        let r = MouseButton::Right;
        self.mouse_frames.push_back(MouseInject { pos: p, pressed: vec![r], down: vec![r], ..Default::default() });
        self.mouse_held = vec![r];
        self.timer = secs(3);
        Next::Frame
    }

    /// hud bag|character|skills|map: click a button in the bottom-right corner
    fn hud_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.hud_button_pos(arg(1)) else { return Next::Command };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// lock key|pick|knock|force|leave|N: click that row of the open lock menu (a locked
    /// door's or chest's; N its number from 0)
    fn lock_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.lock_choice_pos(arg(1)) else {
            say!("[autoplay] lock: no lock menu open, or no row {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// attackanswer yes|no: click an answer of the question before a friendly being is attacked (0.46)
    fn attackanswer_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.attack_answer_pos(arg(1)) else {
            say!("[autoplay] attackanswer: no question open, or not yes or no: {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// bagtab player|NAME: click a name above the right-hand panel of the open companion window (the hero's
    /// inventory, or another member's bag there; 0.44)
    fn bagtab_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.bag_tab_pos(arg(1)) else {
            say!("[autoplay] bagtab: no companion window open, or no name {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// select NAME|player|party: walk one of the party alone (a member by name, the hero), or the whole party
    /// again (0.44; as walk_alone() / walk_together() do)
    fn select_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        // (Through the script function: an unknown name is said as `[script] walk_alone: …`.)
        let name = cmd[1.min(cmd.len())..].join(" ");
        self.console.push(format!("walk_alone({name:?})"));
        self.timer = 0.05;
        Next::Frame
    }

    /// formation NAME: the party walks in that formation (0.44: columns, wedge, file, diamond, own1, own2; as
    /// set_formation() does)
    fn formation_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        // (Through the script function: an unknown name is said as `[script] set_formation: …`.)
        self.console.push(format!("set_formation({:?})", arg(1)));
        self.timer = 0.05;
        Next::Frame
    }

    /// partyrow NAME|player [right]: click the party row of a member (by name) or of the hero under the HUD's
    /// panel: left walks that one alone (again: the whole party), right opens its window (0.44)
    fn partyrow_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.party_row_pos(arg(1)) else {
            say!("[autoplay] partyrow: no party row {}", arg(1));
            return Next::Command;
        };
        let b = if arg(2) == "right" { MouseButton::Right } else { MouseButton::Left };
        click(&mut self.mouse_frames, p, b);
        Next::Frame
    }

    /// formwin open|close|pick ID|drag NAME COL ROW|reset: the formation window (0.44): opened as its key does
    /// (refused in a fight), closed and reset by its buttons, a formation's button clicked, a member's portrait
    /// (`player` the hero's) dragged to grid tile COL ROW (columns -3 to 3, rows 0 to 7)
    fn formwin_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let (a, b) = match arg(1) {
            "open" => {
                // (Its key, as the player presses it: in a fight the game says no.)
                let keys = rustpg_engine::runtime::input::keys_of(rustpg_engine::runtime::input::Act::FormationWindow);
                let Some(key) = keys.first().copied() else {
                    say!("[autoplay] formwin: the Formation window action has no key");
                    return Next::Command;
                };
                inject(&[[key].as_slice(), self.sticky.as_slice()].concat(), &[key]);
                self.timer = 0.1;
                return Next::Frame;
            }
            "close" | "reset" => match game.formwin_control_pos(arg(1)) {
                Some(p) => (p, None),
                None => {
                    say!("[autoplay] formwin: no formation window open (reset: only on an own formation)");
                    return Next::Command;
                }
            },
            "pick" => match game.formwin_button_pos(arg(2)) {
                Some(p) => (p, None),
                None => {
                    say!("[autoplay] formwin: no formation window open, or no formation {}", arg(2));
                    return Next::Command;
                }
            },
            "drag" => {
                let to = (arg(3).parse::<i32>().ok(), arg(4).parse::<i32>().ok());
                let from = game.formwin_member_tile(arg(2)).and_then(|(c, r)| game.formwin_tile_pos(c, r));
                match (from, to) {
                    (Some(p), (Some(c), Some(r))) if game.formwin_tile_pos(c, r).is_some() => (p, game.formwin_tile_pos(c, r)),
                    _ => {
                        say!("[autoplay] formwin: drag NAME COL ROW: no window open, no member {} or no tile {} {}", arg(2), arg(3), arg(4));
                        return Next::Command;
                    }
                }
            }
            other => {
                say!("[autoplay] formwin: open, close, pick ID, drag NAME COL ROW or reset, not '{other}'");
                return Next::Command;
            }
        };
        match b {
            None => click(&mut self.mouse_frames, a, MouseButton::Left),
            Some(b) => {
                let l = MouseButton::Left;
                self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
                for k in 1..=8 {
                    self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
                }
                self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
                self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
            }
        }
        Next::Frame
    }

    /// lead: click the leader button of the open companion window (*Make leader* / *Take the lead back*)
    fn lead_word(&mut self, game: &Game, _cmd: &[String]) -> Next {
        let Some(p) = game.lead_button_pos() else {
            say!("[autoplay] lead: no companion window open");
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// chasmmenu jump|climb|stay: click that row of the open chasm menu (a jump across, a climb out)
    fn chasmmenu_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.chasm_choice_pos(arg(1)) else {
            say!("[autoplay] chasmmenu: no chasm menu open, or no row {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// wintab character|sheet|spells (skills = sheet): click a tab of the open character window
    fn wintab_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.window_tab_pos(arg(1)) else {
            say!("[autoplay] wintab: no such tab (or the window is closed)");
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// opt ROW prev|next|row: click the "<" / ">" arrows (or the label) of an Options row
    fn opt_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        let Some(p) = game.option_click_pos(secs(1) as usize, arg(2)) else {
            say!("[autoplay] opt: Options page not open");
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// slot player|chest|equip IDX [right|double]: click a slot of the open inventory / loot window
    fn slot_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        let Some(p) = game.slot_screen_pos(arg(1), secs(2) as usize) else { return Next::Command };
        let b = if arg(3) == "right" { MouseButton::Right } else { MouseButton::Left };
        click(&mut self.mouse_frames, p, b);
        if arg(3) == "double" {
            click(&mut self.mouse_frames, p, b);
        }
        Next::Frame
    }

    /// lootslot ITEM [right|double]: clicks the slot of the open loot window that holds ITEM (id or name)
    fn lootslot_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let how = cmd.last().map(String::as_str).filter(|w| cmd.len() > 2 && matches!(*w, "right" | "double")).unwrap_or("");
        let item = cmd[1.min(cmd.len())..cmd.len() - usize::from(!how.is_empty())].join(" ");
        match game.loot_slot_named(&item) {
            Ok((i, p)) => {
                say!("[autoplay] lootslot {item}: slot {i}");
                let b = if how == "right" { MouseButton::Right } else { MouseButton::Left };
                click(&mut self.mouse_frames, p, b);
                if how == "double" {
                    click(&mut self.mouse_frames, p, b);
                }
                Next::Frame
            }
            Err(why) => {
                say!("[autoplay] lootslot: {why}");
                Next::Command
            }
        }
    }

    /// shop buy|sell ROW [shift]: click the trade button of a row in the open shop; shop bag: click the
    /// title of the party's list (the trading passes to the next of the party near the merchant)
    fn shop_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        let Some(p) = (if arg(1) == "bag" { game.shop_bag_pos() } else { game.shop_button_pos(arg(1), secs(2) as usize) }) else {
            say!("[autoplay] shop: no {} row {}", arg(1), arg(2));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// filter ID [sell]: click a filter tab (all, weapons, armor, tools, gear, magic) of the
    /// open shop's merchant list (the player's with `sell`) or of the creator's store
    fn filter_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.shop_tab_pos(arg(1), arg(2) == "sell").or_else(|| game.creator_tab_pos(arg(1))) else {
            say!("[autoplay] filter: no tab {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// increase ABILITY: click the background's increase beside an ability (str, dex …) on
    /// the creator's background page
    fn increase_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.creator_increase_pos(arg(1)) else {
            say!("[autoplay] increase: no increase beside {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// builder pick NAME|K / remove NAME|K / create / begin / back: click a control of the step
    /// *Your party* after the character creator (a card by the character's name, definition id or number
    /// from 1; a member made by its name); a card scrolled out of view is scrolled to first, as the wheel would
    fn builder_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.party_builder_pos(arg(1), arg(2)) else {
            if arg(1) == "pick" && !std::mem::replace(&mut self.builder_shown, true) {
                // Scrolled out of view, perhaps: scroll to it, then the same command again.
                self.builder_show = Some(arg(2).to_string());
                self.cmds.push_front(cmd.to_vec());
                return Next::Frame;
            }
            self.builder_shown = false;
            say!("[autoplay] builder: no {} {}", arg(1), arg(2));
            return Next::Command;
        };
        self.builder_shown = false;
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// minigame bite: press E when a fish bites; waits up to 8 s (the lockpicking game
    /// of 0.27 and older became a DEX check)
    fn minigame_word(&mut self, _game: &Game, _cmd: &[String]) -> Next {
        self.until = Some(("bite", 8.0));
        Next::Frame
    }

    /// waitturn [SECS]: waits (at most SECS, default 30) until the hero's turn in a fight,
    /// ready to act (no walk on screen)
    fn waitturn_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        self.until = Some(("myturn", if arg(1).is_empty() { 30.0 } else { secs(1) }));
        Next::Frame
    }

    /// waitparty [SECS]: waits (at most SECS, default 30) until a turn the player plays in a fight, the
    /// hero's or a party member's (`status` combat= says whose), ready to act
    fn waitparty_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        self.until = Some(("partyturn", if arg(1).is_empty() { 30.0 } else { secs(1) }));
        Next::Frame
    }

    /// waitpeace [SECS]: waits (at most SECS, default 30) until no fight is on (it ended) or the game is over
    fn waitpeace_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        self.until = Some(("peace", if arg(1).is_empty() { 30.0 } else { secs(1) }));
        Next::Frame
    }

    /// waitmap NAME [SECS]: waits (at most SECS, default 30) until the hero is on the map NAME and
    /// the screen has faded in (after a load or a map change)
    fn waitmap_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        self.until_map = Some((arg(1).to_string(), if arg(2).is_empty() { 30.0 } else { arg(2).parse().unwrap_or(30.0) }));
        Next::Frame
    }

    /// craft K: click the Make button of recipe row K in the crafting window
    fn craft_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        let Some(p) = game.crafting_button_pos(secs(1) as usize) else {
            say!("[autoplay] craft: no recipe row {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// mapbtn close|zoomin|zoomout|center: click a button of the open map screen
    fn mapbtn_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let Some(p) = game.world_map_button_pos(arg(1)) else {
            say!("[autoplay] mapbtn: map screen not open");
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// travelclick PLACE|travel|close|way:ID: click a place of the open travel screen (a
    /// world map), its Travel button, its close button or a way to travel (way:foot,
    /// way:own:boat, way:passage:ship)
    fn travelclick_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let p = match arg(1) {
            b @ ("travel" | "close") => game.travel_button_pos(b),
            w if w.starts_with("way:") => game.travel_button_pos(w),
            place => game.travel_place_pos(place),
        };
        let Some(p) = p else {
            say!("[autoplay] travelclick: no travel screen, or no known place {}", arg(1));
            return Next::Command;
        };
        click(&mut self.mouse_frames, p, MouseButton::Left);
        Next::Frame
    }

    /// drag X1 Y1 X2 Y2: left-button drag in screen pixels
    fn drag_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        let (a, b) = (px(secs(1), secs(2)), px(secs(3), secs(4)));
        let l = MouseButton::Left;
        self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
        for k in 1..=8 {
            self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
        }
        self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
        self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
        Next::Frame
    }

    /// wheel DY: one mouse wheel step (positive = up) at the current mouse position
    fn wheel_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        let pos = self.mouse.unwrap_or(vec2(screen_width() / 2.0, screen_height() / 2.0));
        self.mouse_frames.push_back(MouseInject { pos, wheel: secs(1), ..Default::default() });
        self.mouse_frames.push_back(MouseInject { pos, ..Default::default() });
        Next::Frame
    }

    /// desc wheel DY [NAME] | desc drag FRAC [NAME]: a window's text that scrolls in its box (NAME as `desc_scroll=`
    /// names it; without: the first with a bar): the pointer over its box and a wheel step there, or its bar's thumb
    /// dragged to FRAC of the way (0 = the top, 1 = the end)
    fn desc_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        if arg(1) == "drag" {
            let Some((a, b)) = game.desc_thumb_drag(arg(3), secs(2)) else {
                say!("[autoplay] desc: no scroll bar");
                return Next::Command;
            };
            let l = MouseButton::Left;
            self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
            for k in 1..=8 {
                self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
            }
            self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
            self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
            return Next::Frame;
        }
        let Some(pos) = game.desc_panel_pos(arg(3)) else {
            say!("[autoplay] desc: no details panel open");
            return Next::Command;
        };
        self.mouse_frames.push_back(MouseInject { pos, ..Default::default() });
        self.mouse_frames.push_back(MouseInject { pos, wheel: arg(2).parse().unwrap_or(-1.0), ..Default::default() });
        self.mouse_frames.push_back(MouseInject { pos, ..Default::default() });
        Next::Frame
    }

    /// slotdrag player|chest IDX player|chest IDX
    fn slotdrag_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let secs = secs(cmd);
        // "slotdrag player 3 out" drags the stack out of the window (drops it).
        let to = if arg(3) == "out" { Some(vec2(8.0, screen_height() / 2.0)) } else { game.slot_screen_pos(arg(3), secs(4) as usize) };
        let (Some(a), Some(b)) = (game.slot_screen_pos(arg(1), secs(2) as usize), to) else { return Next::Command };
        let l = MouseButton::Left;
        self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
        for k in 1..=8 {
            self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
        }
        self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
        self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
        Next::Frame
    }

    /// type TEXT: typed characters (rest of the command, spaces kept)
    fn type_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        rustpg_engine::runtime::input::inject_text(&cmd[1..].join(" "));
        Next::Command
    }

    fn wait_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let secs = secs(cmd);
        self.timer = secs(1);
        Next::Frame
    }

    fn shot_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        self.shot = Some(arg(1).to_string());
        Next::Frame
    }

    fn status_word(&mut self, game: &Game, _cmd: &[String]) -> Next {
        say!("[autoplay] {} order={}", game.status(), game.order_debug());
        Next::Command
    }

    /// said [KIND]: prints the messages the game kept, the newest last (`[said] 12.3 s  village, Mira  [events] …`; KIND, e.g.
    /// `events`: only those); said clear: forgets them
    fn said_word(&mut self, game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        let kind = rustpg_engine::say::Kind::named(arg(1));
        match arg(1) {
            "clear" => game.clear_said(),
            word if !word.is_empty() && kind.is_none() => say!("[autoplay] said: no kind '{word}'"),
            word => {
                let lines: Vec<_> = game.said().into_iter().filter(|l| kind.is_none_or(|k| l.kind == k)).collect();
                lines.iter().for_each(|l| say!("[said] {}", l.whole()));
                if lines.is_empty() {
                    say!("[said] nothing{}{word}", if word.is_empty() { "" } else { " of " });
                }
            }
        }
        Next::Command
    }

    /// turn …: plays the current turn of a fight (`turn move X Y`, `turn attack NAME`,
    /// `turn action dash`, `turn end`, `turn fast`, …; see Game::turn_command)
    fn turn_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.turns.push(cmd[1..].join(" "));
        Next::Frame
    }

    /// mastery [choose KIND | drop KIND | open | tactical push|sap|slow|off]: the hero's Weapon Mastery
    fn mastery_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.skill_cmds.push(("mastery".into(), cmd[1..].join(" ")));
        Next::Command
    }

    /// chasm push NAME DX DY [TILES] [dc N] | climb [NAME] | fall NAME X Y | at X Y | lift NAME: chasms
    /// in play (a creature moved against its will, a climb out); prints what happened and `chasm=`
    fn chasm_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.skill_cmds.push(("chasm".into(), cmd[1..].join(" ")));
        Next::Frame
    }

    /// alignment [WORDS | none] / god [ID | none]: the hero's alignment and god (0.42)
    fn faith_words(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.skill_cmds.push((cmd[0].clone(), cmd[1..].join(" ")));
        Next::Command
    }

    /// levelup [FEATURE VALUE[,VALUE] …]: the pending level-up's picks (`levelup subclass
    /// champion`); alone = the first options. Prints what was applied.
    fn levelup_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.levelups.push(cmd[1..].join(" "));
        Next::Frame
    }

    /// console LINE: runs a developer console line (needs --dev), like typing it after F4
    fn console_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        self.console.push(cmd[1..].join(" "));
        // Runs before the next command (e.g. a status right after it).
        Next::Frame
    }

    fn spawners_word(&mut self, game: &Game, _cmd: &[String]) -> Next {
        say!("[autoplay] spawners: {}", game.spawner_status());
        Next::Command
    }

    /// window W H: asks for a window of W x H pixels (the view follows its size)
    fn window_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        request_new_screen_size(arg(1).parse().unwrap_or(1280.0), arg(2).parse().unwrap_or(720.0));
        Next::Command
    }

    /// reflections on|off|auto: the water's reflections switched (auto: the device's default)
    fn reflections_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        rustpg_engine::render::scene3d::set_reflections(match arg(1) {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        });
        Next::Command
    }

    /// detail auto|full|half|quarter: the player's texture detail (Options › Graphics, not saved)
    fn detail_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        match rustpg_engine::settings::TextureDetail::parse(arg(1)) {
            Some(o) => self.detail = Some(o),
            None => eprintln!("[autoplay] detail auto|full|half|quarter, not {}", arg(1)), // (Printed: an answer of the autoplay, no message.)
        }
        Next::Command
    }

    /// settime H: the hour · settime +H: H hours later (days pass, props regrow)
    fn settime_word(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        match arg(1).strip_prefix('+') {
            Some(h) => self.advance = h.parse().ok(),
            None => self.hour = arg(1).parse().ok(),
        }
        Next::Command
    }

    /// seed N: the SRD dice roll the same from here on · cast ID: cast a spell · learn ID: learn a spell
    /// call FN: runs a script function (its queued actions too)
    /// crit always|never|chance: the player's critical hits forced on / off, or by chance
    /// attune ITEM / unattune ITEM: the hero attunes to a magic item / ends it
    /// use ITEM: uses an item from the bag (a potion, a wand: its spell; equips gear)
    /// equip ITEM: puts an item from the bag on (a ring into a free ring slot)
    fn skill_words(&mut self, _game: &Game, cmd: &[String]) -> Next {
        let arg = args(cmd);
        self.skill_cmds.push((arg(0).to_string(), arg(1).to_string()));
        Next::Command
    }

    fn quit_word(&mut self, _game: &Game, _cmd: &[String]) -> Next {
        Next::Quit
    }

    /// close: as if the window's close button was clicked
    fn close_word(&mut self, _game: &Game, _cmd: &[String]) -> Next {
        self.close = true;
        Next::Frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_table_is_in_order() {
        for pair in WORDS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "words.rs: {:?} before {:?}: the table is in alphabetical order, each command once", pair[0].0, pair[1].0);
        }
    }
}
