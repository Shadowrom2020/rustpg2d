//! The Balance page (0.47): every fight of the game against the party it is meant for, and two tables to compare what
//! the project has, its creatures and its items. Read only: a click goes to the place on its map, or to the
//! definition, where things are changed. What it shows is reckoned by `editor_core::balance`.

use eframe::egui;
use editor_core::balance::{Creature, Fight, ItemRow, Survey, ESTIMATE};
use editor_core::search::Target;
use editor_core::Workspace;
use rustpg_engine::srd::encounter::Rating;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    #[default]
    Fights,
    Creatures,
    Items,
}

impl View {
    const ALL: [View; 3] = [View::Fights, View::Creatures, View::Items];

    fn id(self) -> &'static str {
        ["fights", "creatures", "items"][self as usize]
    }

    fn label(self) -> &'static str {
        ["Fights", "Creatures", "Items"][self as usize]
    }

    /// Its columns: the head, how wide, what it says when pointed at.
    fn columns(self) -> &'static [(&'static str, f32, &'static str)] {
        match self {
            View::Fights => &[
                ("Map", 105.0, "In the order of the maps; a click on another head sorts by that column"),
                ("Place", 235.0, "The encounter or spawner zone (several that overlap), or the placed foes, with who stands within 6 tiles; a click goes there"),
                ("Mark", 70.0, "Too hard: above the difficulty chosen as acceptable"),
                ("Level", 50.0, "The level the party is measured at: the zone's or the map's Meant for level; in brackets when neither says one"),
                ("XP", 55.0, "The XP of the foes this party meets"),
                ("Difficulty", 80.0, "By the SRD 5.2.1's XP budget for the party: Low, Moderate, High, past High Deadly"),
                ("Rounds", 140.0, ESTIMATE),
                ("Lone hero", 80.0, "The same fight for a hero alone at that level (a zone with a difficulty picks a smaller group for one)"),
                ("Foes", 330.0, "Who is in it, for this party"),
            ],
            View::Creatures => &[
                ("Name", 200.0, "A click opens its definition"),
                ("Challenge", 95.0, "Its challenge rating"),
                ("XP", 60.0, "What it counts in a fight's difficulty: its stat block's XP, and its class's"),
                ("Hit points", 95.0, "The average of its hit dice, as fights use it"),
                ("AC", 50.0, "Its armour class"),
                ("Damage", 80.0, "In a round when everything hits: its Multiattack or its best attack; a breath that recharges in one round of three"),
                ("Spells", 60.0, "It casts spells, which the damage doesn't count"),
                ("Where", 330.0, "The maps it stands on, placed or brought by a zone; a click goes to the first"),
            ],
            View::Items => &[
                ("Name", 220.0, "A click opens its definition"),
                ("Price", 110.0, "Its cost, or its value in the shop's currency"),
                ("Weight", 80.0, "In pounds"),
                ("Damage", 90.0, "A weapon's dice, sorted by their average"),
                ("AC", 170.0, "The armour class armour gives, or what a shield adds"),
                ("Rarity", 110.0, "Of a magic item"),
            ],
        }
    }
}

/// A cell of a table.
#[derive(Clone, Default)]
struct Cell {
    text: String,
    /// What it is sorted by: the number first, then the text. An empty cell stands last either way.
    num: f64,
    hover: String,
    /// Where a click on it goes.
    link: Option<Target>,
    tint: Tint,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tint {
    #[default]
    Plain,
    Weak,
    Warn,
    Error,
}

fn words(text: impl Into<String>) -> Cell {
    Cell { text: text.into(), ..Default::default() }
}

fn number(n: f64, text: String) -> Cell {
    Cell { text, num: n, ..Default::default() }
}

#[derive(Clone, Default)]
struct Row {
    cells: Vec<Cell>,
    marked: bool,
}

pub struct BalancePage {
    view: View,
    /// The party asked about: its size (none: the game's party size) and level (none: what each place says).
    size: Option<u32>,
    level: Option<u32>,
    /// The hardest a fight may be before it is marked.
    accept: Rating,
    /// Only the marked fights.
    only_marked: bool,
    filter: String,
    /// The column each table is sorted by, and whether the greatest comes first.
    sorts: [Option<(usize, bool)>; 3],
    /// What the maps held when they were last read, and what of: read again when it changes.
    key: String,
    survey: Survey,
    fights: Vec<Fight>,
    creatures: Vec<Creature>,
    items: Vec<ItemRow>,
    /// The party `fights` was reckoned for.
    party: (u32, Option<u32>),
}

impl Default for BalancePage {
    fn default() -> Self {
        BalancePage {
            view: View::Fights,
            size: None,
            level: None,
            accept: Rating::High,
            only_marked: false,
            filter: String::new(),
            sorts: [None; 3],
            key: String::new(),
            survey: Survey::default(),
            fights: Vec::new(),
            creatures: Vec::new(),
            items: Vec::new(),
            party: (0, None),
        }
    }
}

impl BalancePage {
    fn size(&self, ws: &Workspace) -> u32 {
        self.size.unwrap_or(ws.project.config.party_size).clamp(1, 8)
    }

    /// Reads the maps again when the project changed, reckons the fights again when the party did.
    fn refresh(&mut self, ws: &Workspace) {
        let key = format!("{}|{}|{}|{}", ws.project.root.display(), ws.timeline.status(), ws.is_dirty(), ws.maps.len());
        let fresh = key != self.key;
        if fresh {
            self.key = key;
            self.survey = ws.balance_survey();
            self.creatures = ws.creatures(&self.survey);
            self.items = ws.item_rows();
        }
        let party = (self.size(ws), self.level);
        if fresh || party != self.party {
            self.party = party;
            self.fights = ws.fights(&self.survey, party.0, party.1);
        }
    }

    fn above(&self, f: &Fight) -> bool {
        f.party.rating > self.accept
    }

    fn marked(&self) -> usize {
        self.fights.iter().filter(|f| self.above(f)).count()
    }

    fn fight_row(&self, f: &Fight) -> Row {
        let tint = |r: Rating| match r {
            Rating::Deadly => Tint::Error,
            Rating::High => Tint::Warn,
            _ => Tint::Plain,
        };
        let marked = self.above(f);
        let lasts = |m: &editor_core::balance::Measure| m.lasts.map_or("they deal no damage".to_string(), |l| format!("the party would last {l}"));
        let hidden = if f.hidden { " (by an event)" } else { "" };
        let cells = vec![
            Cell { link: Some(Target::Map(f.map.clone())), ..words(&f.map) },
            Cell {
                hover: format!("Go there{}", if f.hidden { ". These aren't active when the map is first entered: an event brings them, so they are counted apart" } else { "" }),
                link: Some(f.target.clone()),
                ..words(format!("{}{hidden}", f.place))
            },
            Cell { num: if marked { 0.0 } else { 1.0 }, tint: Tint::Error, ..words(if marked { "Too hard" } else { "" }) },
            Cell {
                hover: if f.level_said || self.level.is_some() { String::new() } else { "Neither the zone nor the map says a level (Meant for level, in the map's settings): level 1".into() },
                tint: if f.level_said || self.level.is_some() { Tint::Plain } else { Tint::Weak },
                ..number(f.level as f64, if f.level_said || self.level.is_some() { f.level.to_string() } else { format!("({})", f.level) })
            },
            number(f.party.xp as f64, f.party.xp.to_string()),
            Cell { tint: tint(f.party.rating), ..number(f.party.rating as u8 as f64, f.party.rating.label().into()) },
            Cell { hover: format!("{} rounds until the foes are down; {}", f.party.rounds, lasts(&f.party)), tint: if f.party.lost() { Tint::Error } else { Tint::Plain }, ..number(f.party.rounds as f64, f.party.rounds_words()) },
            Cell {
                hover: format!("{} XP: {}. Rounds: {}", f.alone.xp, f.alone.foes_words(), f.alone.rounds_words()),
                tint: tint(f.alone.rating),
                ..number(f.alone.rating as u8 as f64, f.alone.rating.label().into())
            },
            Cell { hover: f.party.foes_words(), ..words(f.party.foes_words()) },
        ];
        Row { cells, marked }
    }

    fn creature_row(c: &Creature) -> Row {
        let at: Vec<String> = c.standing.iter().map(|s| if s.count > 1 { format!("{} ({})", s.map, s.count) } else { s.map.clone() }).collect();
        let f = &c.foe;
        let cells = vec![
            Cell { link: Some(c.target()), hover: f.character.clone(), ..words(&f.name) },
            number(c.challenge as f64, if c.cr.is_empty() { "-".into() } else { c.cr.clone() }),
            number(f.xp as f64, f.xp.to_string()),
            number(f.hp as f64, f.hp.to_string()),
            number(f.ac as f64, f.ac.to_string()),
            number(f.damage() as f64, format!("{:.1}", f.damage())),
            Cell { num: if c.casts { 0.0 } else { 1.0 }, ..words(if c.casts { "casts" } else { "" }) },
            Cell { hover: at.join(", "), link: c.standing.first().map(|s| s.target.clone()), num: -(c.standing.iter().map(|s| s.count).sum::<u32>() as f64), ..words(at.join(", ")) },
        ];
        Row { cells, marked: false }
    }

    fn item_row(i: &ItemRow) -> Row {
        let worth = if i.price_cp > 0 { i.price_cp } else { i.value };
        let cells = vec![
            Cell { link: Some(i.target()), hover: i.id.clone(), ..words(&i.name) },
            number(worth as f64, i.price()),
            number(i.weight as f64, format!("{}", i.weight)),
            i.damage.as_ref().map_or_else(Cell::default, |(d, n)| number(*n as f64, d.clone())),
            i.ac.as_ref().map_or_else(Cell::default, |(a, n)| number(*n as f64, a.clone())),
            i.rarity.map_or_else(Cell::default, |r| number(r as u8 as f64, r.label().to_string())),
        ];
        Row { cells, marked: false }
    }

    /// The rows of the table in view: filtered, sorted.
    fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = match self.view {
            View::Fights => self.fights.iter().map(|f| self.fight_row(f)).filter(|r| r.marked || !self.only_marked).collect(),
            View::Creatures => self.creatures.iter().map(Self::creature_row).collect(),
            View::Items => self.items.iter().map(Self::item_row).collect(),
        };
        let f = self.filter.trim().to_lowercase();
        rows.retain(|r| f.is_empty() || r.cells.iter().any(|c| c.text.to_lowercase().contains(&f) || (c.link.is_some() && c.hover.to_lowercase().contains(&f))));
        if let Some((column, down)) = self.sorts[self.view as usize] {
            rows.sort_by(|a, b| {
                let (a, b) = (&a.cells[column], &b.cells[column]);
                a.text.is_empty().cmp(&b.text.is_empty()).then_with(|| {
                    let o = a.num.total_cmp(&b.num).then_with(|| a.text.to_lowercase().cmp(&b.text.to_lowercase()));
                    if down { o.reverse() } else { o }
                })
            });
        }
        rows
    }

    /// The page. Returns where a click asked to go.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &Workspace) -> Option<Target> {
        self.refresh(ws);
        ui.horizontal_wrapped(|ui| {
            for v in View::ALL {
                let n = [self.fights.len(), self.creatures.len(), self.items.len()][v as usize];
                if ui.selectable_label(self.view == v, format!("{} ({n})", v.label())).clicked() {
                    self.view = v;
                }
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search").desired_width(160.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the table"));
        });
        if self.view == View::Fights {
            self.party_bar(ui, ws);
            // (A changed number is reckoned at once.)
            self.refresh(ws);
        } else {
            ui.weak(if self.view == View::Creatures { "Every character that takes part in fights, by its definition." } else { "Every item, by its definition." });
        }
        if !self.survey.unread.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Not read: {}", self.survey.unread.join(", ")));
        }
        ui.separator();
        self.table(ui)
    }

    fn party_bar(&mut self, ui: &mut egui::Ui, ws: &Workspace) {
        ui.horizontal_wrapped(|ui| {
            let l = ui.label("Party of");
            let mut size = self.size(ws);
            if ui.add(egui::DragValue::new(&mut size).range(1..=8)).labelled_by(l.id).on_hover_text("How many characters fight (to start with the game's party size: Settings, Hero & party)").changed() {
                self.size = Some(size);
            }
            let mut own = self.level.is_none();
            let r = ui.checkbox(&mut own, "at each place's level").on_hover_text("The zone's Meant for level, else its map's (in the map's settings), else 1. Off: one level for every fight");
            if r.changed() {
                self.level = if own { None } else { Some(1) };
            }
            if let Some(level) = &mut self.level {
                let l = ui.label("at level");
                ui.add(egui::DragValue::new(level).range(1..=20)).labelled_by(l.id);
            }
            ui.separator();
            let l = ui.label("Acceptable up to");
            egui::ComboBox::from_id_salt("balance accept")
                .selected_text(self.accept.label())
                .show_ui(ui, |ui| {
                    for r in [Rating::Low, Rating::Moderate, Rating::High] {
                        ui.selectable_value(&mut self.accept, r, r.label());
                    }
                })
                .response
                .labelled_by(l.id)
                .on_hover_text("A fight harder than this for the party is marked Too hard");
            let marked = self.marked();
            ui.toggle_value(&mut self.only_marked, format!("Too hard ({marked})")).on_hover_text("Only the fights above what is acceptable");
        });
        ui.weak("Foes within 6 tiles of each other or of an encounter zone, and zones that overlap, count as one fight. Not listed: encounters on journeys, and characters only an event turns hostile.");
        ui.collapsing("How rounds are counted", |ui| ui.label(ESTIMATE));
    }

    fn table(&mut self, ui: &mut egui::Ui) -> Option<Target> {
        let columns = self.view.columns();
        let rows = self.rows();
        let mut go = None;
        let cell = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(egui::vec2(width, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(width);
                ui.set_max_width(width);
                add(ui)
            });
        };
        let wide = columns.iter().map(|c| c.1).sum::<f32>() + ui.spacing().item_spacing.x * columns.len() as f32;
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_width(wide);
            let sort = &mut self.sorts[self.view as usize];
            ui.horizontal(|ui| {
                for (k, (head, width, help)) in columns.iter().enumerate() {
                    cell(ui, *width, &mut |ui| {
                        let by = sort.filter(|s| s.0 == k);
                        let mark = by.map_or("", |s| if s.1 { "  v" } else { "  ^" });
                        if ui.selectable_label(by.is_some(), format!("{head}{mark}")).on_hover_text(*help).clicked() {
                            *sort = match by {
                                None => Some((k, false)),
                                Some((_, false)) => Some((k, true)),
                                Some((_, true)) => None,
                            };
                        }
                    });
                }
            });
            if rows.is_empty() {
                let none = match self.view {
                    View::Fights if self.fights.is_empty() => "No fights yet: place a hostile character on a map, or draw an encounter zone.",
                    View::Fights if self.only_marked && self.filter.is_empty() => "No fight is harder than what is acceptable.",
                    _ => "Nothing fits.",
                };
                ui.weak(none);
                return;
            }
            let height = ui.spacing().interact_size.y;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, height, rows.len(), |ui, seen| {
                for r in &rows[seen] {
                    ui.horizontal(|ui| {
                        for (c, (_, width, _)) in r.cells.iter().zip(columns) {
                            cell(ui, *width, &mut |ui| {
                                if c.text.is_empty() {
                                    return;
                                }
                                let v = ui.visuals();
                                let color = match c.tint {
                                    Tint::Plain => None,
                                    Tint::Weak => Some(v.weak_text_color()),
                                    Tint::Warn => Some(v.warn_fg_color),
                                    Tint::Error => Some(v.error_fg_color),
                                };
                                let mut text = egui::RichText::new(&c.text);
                                if let Some(color) = color {
                                    text = text.color(color);
                                }
                                if r.marked && c.tint == Tint::Error {
                                    text = text.strong().color(v.error_fg_color);
                                }
                                let resp = match &c.link {
                                    Some(t) => {
                                        let resp = ui.add(egui::Label::new(text.color(v.hyperlink_color)).truncate().sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if resp.clicked() {
                                            go = Some(t.clone());
                                        }
                                        resp
                                    }
                                    None => ui.add(egui::Label::new(text).truncate()),
                                };
                                if !c.hover.is_empty() {
                                    resp.on_hover_text(&c.hover);
                                }
                            });
                        }
                    });
                }
            });
        });
        go
    }

    /// One line for scripts: the table in view, the party asked about, how many fights and how many are marked.
    pub fn status(&self) -> String {
        let sort = self.sorts[self.view as usize].map_or("-".to_string(), |(k, down)| format!("{}{}", self.view.columns()[k].0.to_lowercase().replace(' ', "-"), if down { ":down" } else { "" }));
        format!(
            "balance view={} size={} level={} accept={} fights={} marked={} creatures={} items={} rows={} sort={sort}",
            self.view.id(),
            self.party.0,
            self.level.map_or("own".to_string(), |l| l.to_string()),
            self.accept.id(),
            self.fights.len(),
            self.marked(),
            self.creatures.len(),
            self.items.len(),
            self.rows().len()
        )
    }

    /// The rows shown, a line each: their number and their cells.
    fn list(&self) -> String {
        self.rows().iter().enumerate().map(|(k, r)| format!("{}: {}", k + 1, r.cells.iter().map(|c| if c.text.is_empty() { "-" } else { c.text.as_str() }).collect::<Vec<_>>().join(" | "))).collect::<Vec<_>>().join("\n")
    }

    /// The script's words (`balance …`): `view`, `size`, `level`, `accept`, `marked`, `find`, `sort`, `list`, `go K`. What it
    /// answers beside the status, and where `go` leads.
    fn word(&mut self, ws: &Workspace, args: &[String]) -> Result<(String, Option<Target>), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let number = |hi: u32| arg(1).parse::<u32>().ok().filter(|n| (1..=hi).contains(n)).ok_or(format!("{} own, or a number from 1 to {hi}", arg(0)));
        self.refresh(ws);
        match arg(0) {
            "" => {}
            "view" => self.view = View::ALL.into_iter().find(|v| v.id() == arg(1)).ok_or("view fights, creatures or items")?,
            "size" => self.size = if arg(1) == "own" { None } else { Some(number(8)?) },
            "level" => self.level = if arg(1) == "own" { None } else { Some(number(20)?) },
            "accept" => self.accept = Rating::ALL.into_iter().find(|r| r.id() == arg(1) && *r != Rating::Deadly).ok_or("accept low, moderate or high")?,
            "marked" => self.only_marked = arg(1) == "on",
            "find" => self.filter = if arg(1) == "-" { String::new() } else { args[1..].join(" ") },
            "sort" => {
                let k = self.view.columns().iter().position(|c| c.0.to_lowercase().replace(' ', "-") == arg(1).to_lowercase());
                self.sorts[self.view as usize] = if arg(1) == "-" { None } else { Some((k.ok_or(format!("the {} have no column \"{}\"", self.view.id(), arg(1)))?, arg(2) == "down")) };
            }
            "list" => return Ok((self.list(), None)),
            "go" => {
                let rows = self.rows();
                let row = arg(1).parse::<usize>().ok().and_then(|k| rows.get(k.checked_sub(1)?)).ok_or(format!("there is no row {}", arg(1)))?;
                // (A fight's place on its map; a definition's row, the definition.)
                let at = usize::from(self.view == View::Fights);
                return Ok((format!("went to {}", row.cells[at].text), row.cells[at].link.clone()));
            }
            other => return Err(format!("unknown word \"{other}\": view, size, level, accept, marked, find, sort, list, go")),
        }
        self.refresh(ws);
        Ok((self.status(), None))
    }
}

pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    match shell.pages.balance.word(&shell.ws, args) {
        Ok((said, go)) => {
            if let Some(t) = go {
                shell.go_to(&t);
            }
            said.replace('\n', "\n[balance] ")
        }
        Err(e) => format!("failed: {e}"),
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::defs::CharacterDef;

    struct State {
        ws: Workspace,
        page: BalancePage,
        went: Option<Target>,
    }

    /// Map `den` with two groups: a rat (25 XP) and, far off, two ogres (450 XP each).
    fn harness(tag: &str) -> Harness<'static, State> {
        let dir = rustpg_engine::paths::test_scratch(&format!("balancepage-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir, editor_core::Gpu::No).unwrap();
        for (id, xp, hp, cr) in [("test-rat", 25, 7, "1/8"), ("test-ogre", 450, 68, "2")] {
            let mut d = CharacterDef::fresh(id);
            d.name = id.into();
            (d.hostile, d.combatant) = (true, true);
            d.stats = Some(rustpg_engine::srd::StatBlock { xp, hp, cr: cr.into(), ac: 12, ..Default::default() });
            ws.project.db.characters.push(d);
        }
        ws.create_map("den", 40, 40, None).unwrap();
        for (id, x) in [("test-rat", 3), ("test-ogre", 30), ("test-ogre", 32)] {
            ws.run_line(&format!("map.place character {id} {x} 5")).unwrap();
        }
        ws.history_frame(None);
        let state = State { ws, page: BalancePage::default(), went: None };
        Harness::builder().with_size(egui::vec2(1250.0, 500.0)).build_ui_state(
            |ui, s: &mut State| {
                if let Some(t) = s.page.show(ui, &s.ws) {
                    s.went = Some(t);
                }
            },
            state,
        )
    }

    fn say(h: &mut Harness<'static, State>, words: &str) -> Result<String, String> {
        let args: Vec<String> = words.split(' ').map(String::from).collect();
        let s = h.state_mut();
        s.page.word(&s.ws, &args).map(|r| r.0)
    }

    #[test]
    fn a_fight_too_hard_is_marked_and_a_click_goes_there() {
        let mut h = harness("marked");
        h.run();
        // Two ogres (900 XP) are past High (400) for four of level 1.
        assert!(h.state().page.status().contains("size=4 level=own accept=high fights=2 marked=1"), "{}", h.state().page.status());
        h.get_by_label("Too hard");
        h.get_by_label("2 test-ogre (450 XP each)");
        h.get_by_label("Too hard (1)").click();
        h.run_steps(2);
        assert!(h.query_by_label("test-rat at 3, 5").is_none());
        h.get_by_label("test-ogre at 30, 5").click();
        h.run_steps(2);
        assert!(matches!(&h.state().went, Some(Target::Entity(m, _)) if m == "den"), "{:?}", h.state().went);
        // At level 5 they are Low, and nothing is marked.
        h.get_by_label("at each place's level").click();
        h.run_steps(2);
        assert!(say(&mut h, "level 5").unwrap().contains("level=5 accept=high fights=2 marked=0"));
        h.run_steps(2);
        h.get_by_label("No fight is harder than what is acceptable.");
        // A map changed is read again.
        h.state_mut().ws.run_line("map.place character test-ogre 31 7").unwrap();
        h.state_mut().ws.history_frame(None);
        h.state_mut().page.only_marked = false;
        h.run_steps(2);
        h.get_by_label("3 test-ogre (450 XP each)");
    }

    #[test]
    fn the_tables_sort_by_a_clicked_column() {
        let mut h = harness("sort");
        h.run();
        let n = h.state().page.creatures.len();
        h.get_by_label(&format!("Creatures ({n})")).click();
        h.run_steps(2);
        let first = |h: &Harness<'static, State>| h.state().page.rows()[0].cells[0].text.clone();
        h.get_by_label("Hit points").click();
        h.run_steps(2);
        h.get_by_label("Hit points  ^").click();
        h.run_steps(2);
        assert_eq!(first(&h), "test-ogre");
        assert!(h.state().page.status().contains("view=creatures") && h.state().page.status().ends_with("sort=hit-points:down"), "{}", h.state().page.status());
        // A third click: the project's order again.
        h.get_by_label("Hit points  v").click();
        h.run_steps(2);
        assert!(h.state().page.status().ends_with("sort=-"));
        // Challenge is sorted as a number, not as written.
        say(&mut h, "sort challenge down").unwrap();
        assert_eq!(first(&h), "test-ogre");
        h.run_steps(2);
        h.get_by_label("test-ogre").click();
        h.run_steps(2);
        assert_eq!(h.state().went, Some(Target::Def(rustpg_engine::refactor::RefKind::Character, "test-ogre".into())));
    }

    #[test]
    fn the_words_refuse_what_they_dont_know() {
        let mut h = harness("words");
        assert!(say(&mut h, "view monsters").is_err() && say(&mut h, "accept deadly").is_err() && say(&mut h, "size 9").is_err() && say(&mut h, "sort colour").is_err() && say(&mut h, "go 7").is_err());
        assert_eq!(say(&mut h, "go 2").unwrap(), "went to test-ogre at 30, 5");
        say(&mut h, "find ogre").unwrap();
        let list = say(&mut h, "list").unwrap();
        assert!(list.starts_with("1: den | test-ogre at 30, 5 | Too hard | (1) | 900 | Deadly | ") && !list.contains('\n'), "{list}");
        // (An item without a rarity or an armour class stands last whichever way it is sorted.)
        say(&mut h, "view items").unwrap();
        say(&mut h, "find -").unwrap();
        assert!(say(&mut h, "sort damage down").unwrap().contains("view=items"));
    }
}
