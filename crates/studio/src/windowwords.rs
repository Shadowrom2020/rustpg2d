//! What the script's words of the window itself do (`words.rs` has the table): input, tabs, the map view, the Play tab, and the
//! words that print more than an answer. Words that want something not given say so and do nothing: no word panics on what is
//! left out (`every_script_word_survives_missing_words`).

use super::*;

/// How long `windowshot` gives ImageMagick's `import` for its picture.
const IMPORT_TIME: std::time::Duration = std::time::Duration::from_secs(5);

/// What `cmd` says when it is done, None when it isn't within `limit` (it is stopped then).
fn output_within(cmd: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<Option<std::process::Output>> {
    use std::process::Stdio;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    let end = std::time::Instant::now() + limit;
    while child.try_wait()?.is_none() {
        if std::time::Instant::now() >= end {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().map(Some)
}

/// The words of a line by number, "" for one that isn't there (0 = the script word itself).
fn args<'a>(cmd: &'a [String]) -> impl Fn(usize) -> &'a str + 'a {
    |i| cmd.get(i).map(String::as_str).unwrap_or("")
}

impl Studio {
    pub(crate) fn wait_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        self.script.wait = arg(1).parse().unwrap_or(1.0);
    }

    pub(crate) fn status_word(&mut self, ctx: &egui::Context, _cmd: &[String]) {
        let game = self.shell.play.as_mut().map(|p| p.status()).unwrap_or_else(|| "play=none".into());
        // (`sounding=N`: the playings of sounds heard now, the game's and the editor's.)
        println!("[status] fps={:.0} {} sounding={} | {}", self.fps, self.shell.status(), gfx::audio::playing(), game.chars().take(300).collect::<String>());
        // (The running game's own line in full: its clock, flags, variables…)
        if self.shell.play.is_some() {
            println!("[game] {game}");
        }
        let map = self.shell.map_status();
        if !map.is_empty() {
            println!("[mapview] {map}");
        }
        println!("[names] {}", self.shell.pages.names.status());
        println!("[dialog] {}", dialogpreview::status());
        println!("[publish] {}", self.shell.pages.publish.status());
        let script = self.shell.script_status();
        if !script.is_empty() {
            println!("[script] {script}");
        }
        let sound = self.shell.sound_word(&[], ctx.input(|i| i.time));
        if !sound.is_empty() {
            println!("[sound] {sound}");
        }
        let texture = self.shell.texture_word(&[]);
        if !texture.is_empty() {
            println!("[texture] {texture}");
        }
        let spell = self.shell.spell_word(&[]);
        if !spell.is_empty() {
            println!("[spell] {spell}");
        }
        let figure = self.shell.char_word(&[]);
        if !figure.is_empty() {
            println!("[char] {figure}");
        }
        let prop = self.shell.prop_word(&[]);
        if !prop.is_empty() {
            println!("[prop] {prop}");
        }
        let nodes = self.shell.nodes_word(&[]);
        if !nodes.is_empty() {
            println!("[nodes] {nodes}");
        }
        if let Some(doc) = self.shell.world_doc_word(&[]) {
            println!("[worldmap] {doc}");
        }
        // (What the editor last told the person.)
        println!("[said] {}", self.shell.ws.status.0);
        println!("[world] {} link={}", self.shell.world_status(), self.shell.link.as_ref().map_or("-".to_string(), |(m, z)| format!("{m}:{z}")));
    }

    /// Projects: `project new PATH [sex:…] [creator:…] [map:WxH]`, `project open PATH`, `project example`, `project close`.
    pub(crate) fn project_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let path = PathBuf::from(cmd[2.min(cmd.len())..].join(" "));
        // (`project new PATH [sex:male|female|ask] [creator:on|off] [map:WxH]`: with the
        // basics from the library, as the home screen makes one; `project empty PATH …`:
        // nothing in it but what the words ask.)
        let new = |basics: bool| {
            let mut game = editor_core::library::NewGame { basics, ..Default::default() };
            let words: Vec<&str> = cmd[2.min(cmd.len())..].iter().map(String::as_str).collect();
            game.take_words(&words).map(|rest| (PathBuf::from(rest.join(" ")), game))
        };
        let r = match arg(1) {
            "new" | "empty" => new(arg(1) == "new").and_then(|(path, game)| self.shell.new_project(&path, &game)),
            "open" => self.shell.switch_project(&path),
            "close" => self.shell.close_project(),
            // (`project example`: the home screen's *The example game*, the user's own copy of it.)
            "example" => editor_core::files::example_copy().map_err(|e| format!("{e:#}")).and_then(|copy| self.shell.switch_project(&copy)),
            other => Err(format!("project {other}: new PATH [sex:male|female|ask] [creator:on|off] [map:WxH], empty PATH [...], open PATH, example, close")),
        };
        println!("[project] {}", r.map_or_else(|e| format!("failed: {e}"), |()| if self.shell.ws.project_open { format!("{} at {}", self.shell.ws.project.config.name, self.shell.ws.project_location().display()) } else { "none".to_string() }));
    }

    /// The Library tab: `library tick KIND ID`, `library tick all` (what is shown, the project
    /// hasn't), `library untick all`, `library add` (what is ticked, into the project, one step);
    /// `library look KIND ID|-`, `library kind KIND|-`, `library filter pack|licence|tag VALUE|-`,
    /// `library filter KEY VALUE|-` (the kind's own: `filter level 3`), `library filter -`,
    /// `library search TEXT|-`, `library only on|off`, `library tag KIND ID TAG [off]` (librarypage.rs `word`).
    pub(crate) fn library_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match arg(1) {
            "tick" if arg(2) == "all" => {
                let n = self.shell.pages.library.tick_all(&mut self.shell.ws);
                println!("[library] ticked {n} more | {}", self.shell.pages.library.status(&self.shell.ws));
            }
            "tick" => match rustpg_engine::refactor::RefKind::parse(arg(2)) {
                Some(kind) if self.shell.pages.library.tick(&mut self.shell.ws, kind, arg(3)) => {}
                _ => println!("[script] the library has no {} {}", arg(2), arg(3)),
            },
            "add" => {
                self.shell.pages.library.add(&mut self.shell.ws);
                println!("[library] {}", self.shell.pages.library.status(&self.shell.ws));
            }
            // *Send to library* of a definition (`library send KIND ID`), and the answer of
            // the window it may open (`library send replace|copy|cancel`).
            "send" => {
                let shell = &mut self.shell;
                match (arg(2), rustpg_engine::refactor::RefKind::parse(arg(2))) {
                    ("replace" | "copy" | "cancel", _) => shell.pages.library.answer_send(&mut shell.ws, match arg(2) {
                        "replace" => Some(true),
                        "copy" => Some(false),
                        _ => None,
                    }),
                    (_, Some(kind)) if shell.ws.project.db.has(kind, arg(3)) => shell.pages.library.send(&mut shell.ws, vec![(kind, arg(3).to_string())]),
                    _ => println!("[script] library send KIND ID, or replace|copy|cancel: the project has no {} {}", arg(2), arg(3)),
                }
                println!("[library] {} | {}", shell.pages.library.status(&shell.ws), shell.ws.status.0);
            }
            "" | "status" => println!("[library] {}", self.shell.pages.library.status(&self.shell.ws)),
            _ => {
                let shell = &mut self.shell;
                if let Err(e) = shell.pages.library.word(&mut shell.ws, &cmd[1..]) {
                    println!("[script] {e}");
                }
                println!("[library] {}", shell.pages.library.status(&shell.ws));
            }
        }
    }

    /// A file dropped on the window: `dropfile PATH` opens *New…* with it, as a real drop does.
    pub(crate) fn dropfile_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let path = PathBuf::from(cmd[1.min(cmd.len())..].join(" "));
        self.shell.dropped(&path);
    }

    /// What the next file dialog answers (a script never opens a real one): `pickanswer PATH`.
    pub(crate) fn pickanswer_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        pick::answer_next(PathBuf::from(cmd[1.min(cmd.len())..].join(" ")));
    }

    /// A change of many, as a kind's table makes it: `bulk KIND ID,ID… FIELD set|add|percent|formula VALUE…`.
    pub(crate) fn bulk_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let ids: Vec<String> = arg(2).split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
        let r = match (rustpg_engine::refactor::RefKind::parse(arg(1)), editor_core::bulk::BulkOp::parse(arg(4))) {
            (Some(kind), Some(op)) => self.shell.ws.bulk_change(kind, &ids, arg(3), op, &cmd[5.min(cmd.len())..].join(" ")),
            _ => Err("bulk KIND ID,ID… FIELD set|add|percent|formula VALUE".into()),
        };
        println!("[bulk] {}", r.unwrap_or_else(|e| format!("failed: {e}")));
    }

    /// *Find a setting*: `findsetting TEXT…` prints the hits (`K page pointer label`), `findsetting pick K`
    /// goes to one; alone: `-` or `SITE:waiting|marked` (the setting gone to).
    pub(crate) fn findsetting_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        if cmd.len() == 1 {
            println!("[findsetting] {}", findsetting::status());
            return;
        }
        match self.shell.pages.find_setting.word(&cmd[1..]) {
            Ok((said, hit)) => {
                println!("[findsetting] {said}");
                if let Some(h) = hit {
                    self.shell.go_to(&editor_core::search::Target::Setting(h.pointer));
                }
            }
            Err(e) => println!("[findsetting] failed: {e}"),
        }
    }

    /// The Publishing page: `publish name|out VALUE`, `publish linux|windows|macos|zip|pack|appimage|flatpak on|off`,
    /// `publish check` prints the pre-flight, `publish go` exports.
    pub(crate) fn publish_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match arg(1) {
            // `publish go` starts the export on its thread (`status` says `result=running:STEP K/N`),
            // `publish wait` waits for it and prints what it wrote, `publish cancel` stops it before its next step.
            "go" => {
                self.shell.save_scripts();
                self.shell.pages.publish.export(&mut self.shell.ws);
                match &self.shell.pages.publish.result {
                    Some(Err(e)) => println!("[publish] failed: {e}"),
                    _ => println!("[publish] started"),
                }
            }
            "wait" => {
                self.shell.pages.publish.wait(&mut self.shell.ws);
                match &self.shell.pages.publish.result {
                    Some(Ok(m)) => m.lines().for_each(|l| println!("[publish] {l}")),
                    Some(Err(e)) => e.lines().for_each(|l| println!("[publish] failed: {l}")),
                    None => println!("[publish] nothing runs"),
                }
            }
            "cancel" => println!("[publish] {}", if self.shell.pages.publish.cancel() { "cancelling" } else { "nothing runs" }),
            // `publish icon PATH|-`: the game's icon from a PNG (copied in as icon.png), or the hero's again.
            "icon" => println!("[publish] {}", self.shell.pages.publish.set_icon(&mut self.shell.ws, &cmd[2..].join(" ")).unwrap_or_else(|e| format!("failed: {e}"))),
            "check" => {
                let pre = self.shell.pages.publish.preflight(&self.shell.ws).clone();
                pre.stops.iter().for_each(|s| println!("[publish] stop: {s}"));
                pre.notes.iter().for_each(|s| println!("[publish] note: {s}"));
                pre.writes.iter().for_each(|s| println!("[publish] writes: {s}"));
            }
            // (Alone: what it takes.)
            "" => println!("[publish] say what: name VALUE, out FOLDER, linux|windows|macos|zip|pack|appimage|flatpak on|off, icon PATH|-, check, go, wait, cancel"),
            what => {
                if let Err(e) = self.shell.pages.publish.set(&self.shell.ws, what, &cmd.get(2..).unwrap_or_default().join(" ")) {
                    println!("[script] {e}");
                }
            }
        }
    }

    /// The Flags and variables page: `names open KIND NAME` opens a name's row,
    /// `names rename KIND OLD NEW` renames it everywhere (KIND: flag, variable, text).
    pub(crate) fn names_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let Some(kind) = editor_core::names::NameKind::parse(arg(2)) else {
            println!("[script] names open|rename flag|variable|text NAME [NEW]");
            return;
        };
        match arg(1) {
            "rename" => println!("[names] {}", self.shell.ws.rename_name(kind, arg(3), arg(4)).unwrap_or_else(|e| format!("not renamed: {e}"))),
            _ => match self.shell.pages.names.pick(&self.shell.ws, kind, arg(3)) {
                Ok(()) => println!("[names] {}", self.shell.pages.names.status()),
                Err(e) => println!("[names] not opened: {e}"),
            },
        }
    }

    /// A picture of tiles of the map being worked on, as agents get it:
    /// `mapshot X Y W H PATH [ZOOM]`.
    pub(crate) fn mapshot_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let n = |i: usize| arg(i).parse::<u32>().unwrap_or(1);
        let spec = editor_core::mcp::exec::ShotSpec { rect: Some((n(1), n(2), n(3), n(4))), zoom: arg(6).parse().ok(), grid: None, collision: None, zones: None, text: String::new() };
        let r = mapview::MapView::shot(&mut self.shell.ws, &spec).and_then(|img| img.encode().map_err(|e| e.to_string())).and_then(|png| std::fs::write(arg(5), png).map_err(|e| e.to_string())); // (Plain: a script's picture.)
        println!("[mapshot] {}", r.map_or_else(|e| format!("failed: {e}"), |()| arg(5).to_string()));
    }

    /// The view of the map being worked on. Places are tiles (fractions allowed; a whole
    /// number is the tile's middle): `mapclick X Y [ctrl|shift|right|double]`,
    /// `mapdrag X1 Y1 X2 Y2`, `maphover X Y` use the window's pointer for real;
    /// `mapview CX CY ZOOM`, `maptool NAME`, `mapopt grid|zones|collision|light|weather|ground|scenery|things on|off`,
    /// `mapplace KIND ID|-`, `mapzone KIND`, `mapbuild MODE …` (`BuildTool::script`),
    /// `mapselect NAME…|-`, `mapact delete|duplicate|turn`.
    pub(crate) fn map_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let ts = self.shell.ws.ts();
        let num = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
        if arg(0) == "mapact" {
            self.shell.map_act(&cmd[1..].join(" "));
            return;
        }
        // The button held by `mapdrag … hold` goes up where the pointer is.
        if arg(0) == "maprelease" {
            let pos = self.script.pointer;
            self.script.input.push_back(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
            return;
        }
        if arg(0) == "mapselect" {
            let what = cmd[1..].join(" ");
            let found = self.shell.ws.find_object(&what);
            if let Some((view, _)) = self.shell.map_view() {
                match found {
                    Some(s) => view.select(s),
                    None => view.sel.clear(),
                }
            }
            if found.is_none() && what != "-" {
                println!("[script] nothing on the map is called '{what}'");
            }
            return;
        }
        let Some((view, on)) = self.shell.map_view() else {
            println!("[script] no map is open");
            return;
        };
        match arg(0) {
            "mapview" => view.look_at(gfx::math::vec2((num(1) + 0.5) * ts, (num(2) + 0.5) * ts), if arg(3).is_empty() { 1.0 } else { num(3) }),
            "maptool" => match mapview::Tool::named(arg(1)) {
                Some(t) if !mapview::Tool::offered(&on).any(|o| o == t) => println!("[script] a structure's map has no {} tool", t.label()),
                Some(t) => view.tool = t,
                None => println!("[script] no tool '{}'", arg(1)),
            },
            "mapopt" => {
                let on = arg(2) != "off";
                match arg(1) {
                    "grid" => view.opts.grid = on,
                    "zones" => view.opts.zones = on,
                    "collision" => view.opts.collision = on,
                    "light" => {
                        view.opts.lighting = on;
                        if let Ok(h) = arg(3).parse() {
                            view.opts.hour = h;
                        }
                    }
                    "weather" => view.opts.weather = on,
                    "parallax" => view.opts.parallax = on,
                    "walls" => view.opts.whole_walls = on,
                    "ground" => view.layers[0] = on,
                    "scenery" => view.layers[1] = on,
                    "things" => view.layers[2] = on,
                    other => println!("[script] no view option '{other}'"),
                }
            }
            "mapplace" => {
                let kind = rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1));
                view.place = kind.map(|k| (k, arg(2).to_string()));
                view.tool = mapview::Tool::Place;
            }
            "mapalong" => {
                if let Err(e) = view.along_word(&cmd[1..]) {
                    println!("[script] {e}");
                }
            }
            // The Terrain tool: `mapground MATERIAL|erase [brush|line|rect|circle|ellipse|smooth|fill] [WIDTH_TILES] [square] [snap] [ring]`.
            "mapground" => {
                view.tool = mapview::Tool::Terrain;
                view.material = Some(if arg(1) == "erase" { String::new() } else { arg(1).to_string() });
                if let Some(m) = mapview::GroundMode::named(arg(2)) {
                    view.ground_mode = m;
                }
                if let Ok(w) = arg(3).parse::<f32>() {
                    view.brush.size = w * ts / 2.0;
                }
                view.brush.square = cmd.iter().any(|a| a == "square");
                view.brush.snap = cmd.iter().any(|a| a == "snap");
                view.ground_ring = cmd.iter().any(|a| a == "ring");
            }
            "mapzone" => {
                // (A kind of two words needs no quotes: `mapzone Fishing spot round`.)
                let mut words = &cmd[1..];
                view.zone_round = words.len() > 1 && words.last().is_some_and(|w| w == "round");
                if view.zone_round {
                    words = &words[..words.len() - 1];
                }
                view.zone_kind = mapview::zone_kind_named(&words.join(" "));
                view.tool = mapview::Tool::Zones;
            }
            "mapbuild" => {
                view.tool = mapview::Tool::Build;
                if let Err(e) = view.build.script(&cmd[1..]) {
                    println!("[script] {e}");
                }
            }
            _ => {
                let a = view.window_pos(ts, num(1), num(2));
                // (A map whose tab isn't drawn has no place in the window: a pointer there
                // would be no number at all, which egui refuses.)
                let b = view.window_pos(ts, num(3), num(4));
                if !(view.shown() && a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
                    println!("[script] the map {on} isn't shown: show its tab first (tab map:{on}), then wait a moment");
                    return;
                }
                // (It goes there all the same, as a person's hand would: onto a panel, or nowhere.)
                if view.outside(ts, num(1), num(2)) {
                    println!("[script] {}: tile {}, {} of the map {on} is outside what the map view shows: a larger window, or `mapview X Y [ZOOM]` first", arg(0), arg(1), arg(2));
                }
                // (`mapclick X Y ctrl|shift|ctrlshift|right|double`, `mapdrag X1 Y1 X2 Y2 alt` = a region of tiles; `ctrl`, `shift`, `ctrlshift` snap a dragged thing.)
                let how = match arg(0) {
                    "mapclick" => arg(3),
                    "mapdrag" if arg(5) != "hold" => arg(5),
                    _ => "",
                };
                // (`mapdrag … hold`: the button stays down at the end, for a picture of what is dragged; `maprelease` lets go.)
                let hold = arg(0) == "mapdrag" && cmd.iter().skip(5).any(|w| w == "hold");
                let modifiers = match how {
                    "ctrl" => egui::Modifiers::COMMAND | egui::Modifiers::CTRL,
                    "shift" => egui::Modifiers::SHIFT,
                    "ctrlshift" => egui::Modifiers::COMMAND | egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                    "alt" => egui::Modifiers::ALT,
                    _ => egui::Modifiers::NONE,
                };
                let button = if how == "right" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers };
                self.script.pointer = a;
                self.script.input.push_back(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::PointerMoved(a)]);
                match arg(0) {
                    "mapclick" => {
                        for _ in 0..if how == "double" { 2 } else { 1 } {
                            self.script.input.push_back(vec![press(a, true)]);
                            self.script.input.push_back(vec![press(a, false)]);
                        }
                        self.script.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
                    }
                    "mapdrag" => {
                        let b = view.window_pos(ts, num(3), num(4));
                        self.script.input.push_back(vec![press(a, true)]);
                        for k in 1..=4 {
                            self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))]);
                        }
                        if !hold {
                            self.script.input.push_back(vec![press(b, false)]);
                            self.script.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
                        }
                        self.script.pointer = b;
                    }
                    _ => {}
                }
            }
        }
    }

    /// A world map's place on the World view, clicked for real: `worldplace WORLD PLACE [double]`
    /// (a click picks it, a double click opens the map it leads to).
    pub(crate) fn worldplace_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let Some(at) = self.shell.world.place_pos(arg(1), arg(2)).filter(|p| p.x.is_finite() && p.y.is_finite()) else {
            println!("[script] the World view shows no place {} of {} (tab world, then wait a moment)", arg(2), arg(1));
            return;
        };
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.script.pointer = at;
        self.script.input.push_back(vec![egui::Event::PointerMoved(at)]);
        for _ in 0..if arg(3) == "double" { 2 } else { 1 } {
            self.script.input.push_back(vec![press(true)]);
            self.script.input.push_back(vec![press(false)]);
        }
    }

    /// The picture of the world map's tab in front, by picture coordinates (as its places
    /// have them), with the window's pointer for real: `worldclick X Y [double|right]`,
    /// `worlddrag X1 Y1 X2 Y2`.
    pub(crate) fn world_map_pointer(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let num = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
        let Some((doc, id)) = self.shell.world_doc() else {
            println!("[script] no world map's tab is in front (tab def:world_map:ID)");
            return;
        };
        let (a, b) = (doc.window_pos(num(1), num(2)), doc.window_pos(num(3), num(4)));
        let drag = arg(0) == "worlddrag";
        if !(doc.shown() && a.x.is_finite() && a.y.is_finite() && (!drag || (b.x.is_finite() && b.y.is_finite()))) {
            println!("[script] the world map {id} isn't shown: show its tab first, then wait a moment");
            return;
        }
        let how = if drag { "" } else { arg(3) };
        let button = if how == "right" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
        let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
        self.script.pointer = a;
        self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
        if drag {
            self.script.input.push_back(vec![press(a, true)]);
            for k in 1..=4 {
                self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))]);
            }
            self.script.input.push_back(vec![press(b, false)]);
            self.script.pointer = b;
        } else {
            for _ in 0..if how == "double" { 2 } else { 1 } {
                self.script.input.push_back(vec![press(a, true)]);
                self.script.input.push_back(vec![press(a, false)]);
            }
        }
    }

    pub(crate) fn shot_word(&mut self, ctx: &egui::Context, cmd: &[String]) {
        self.shot_of(ctx, "shot", args(cmd)(1).to_string(), None);
    }

    /// Writes a picture of the window (of `part` of it, in points) to `path` and says so as `word`.
    fn shot_of(&mut self, ctx: &egui::Context, word: &'static str, path: String, part: Option<egui::Rect>) {
        let ppp = ctx.pixels_per_point();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: std::sync::Arc<egui::ColorImage>| {
            let part = part.map(|r| r.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(img.width() as f32, img.height() as f32) / ppp)));
            let png = rgba_of(&part.map_or_else(|| (*img).clone(), |r| img.region(&r, Some(ppp)))).encode();
            match png.map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) { // (Plain: a script's picture.)
                Ok(()) => println!("[{word}] {path}"),
                Err(e) => println!("[{word}] {path} failed: {e}"),
            }
        })));
        // (The picture is taken with the next frame.)
        self.script.wait = 0.2;
    }

    /// A tab by its name (`overview`, `play`, `problems`, `history`, `def:item:potion`, `map:village`).
    pub(crate) fn tab_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match self.shell.tab_named(arg(1)) {
            Some(t) => self.shell.show_tab(t),
            None => println!("[script] no tab '{}'", arg(1)),
        }
    }

    /// `panel NAME SHARE`: the group holding tab NAME (as `tab` names them: `project`,
    /// `problems`, `overview`…) gets SHARE of the split it stands in (the divider beside it
    /// moved by name, not by pixels).
    pub(crate) fn panel_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let said = match (self.shell.tab_named(arg(1)), arg(2).parse::<f32>()) {
            (Some(t), Ok(share)) => crate::layout::set_share(&mut self.shell.dock, &t, share),
            (None, _) => Err(format!("no tab '{}'", arg(1))),
            (_, Err(_)) => Err(format!("'{}' is no share (0.05 to 0.95)", arg(2))),
        };
        println!("[panel] {} {}", arg(1), said.unwrap_or_else(|e| format!("failed: {e}")));
    }

    /// The palettes: `palette TEXT…` (commands) and `goto TEXT…`; `pick N` = Enter on entry N.
    pub(crate) fn palette_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let kind = if arg(0) == "palette" { crate::palette::PaletteKind::Commands } else { crate::palette::PaletteKind::Search };
        self.shell.open_palette(kind, &cmd[1..].join(" "));
        for (k, (label, detail, _)) in self.shell.palette_entries().iter().enumerate().take(8) {
            println!("[palette] {k} {label} | {detail}");
        }
    }

    pub(crate) fn pick_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        if self.shell.palette_pick(arg(1).parse().unwrap_or(0)) {
            self.shell.palette.open = None;
        }
        if let Some(a) = &self.shell.palette.answer {
            println!("[palette] answer: {a:?}");
        }
    }

    /// A form's field: `field KIND ID /POINTER VALUE…` (the value as data: 12, "text", true).
    pub(crate) fn field_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let kind = rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1));
        let r = match kind {
            Some(k) => self.shell.set_field(k, arg(2), arg(3), &cmd[4.min(cmd.len())..].join(" ")),
            None => Err(format!("'{}' is not a kind", arg(1))),
        };
        println!("[field] {}", r.unwrap_or_else(|e| format!("failed: {e}")));
    }

    /// One of the game's settings: `setting /POINTER VALUE…`.
    pub(crate) fn setting_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        println!("[setting] {}", self.shell.set_setting(arg(1), &cmd[2.min(cmd.len())..].join(" ")).unwrap_or_else(|e| format!("failed: {e}")));
    }

    /// (The Play tab's game only: a text field of the window takes `press`.)
    pub(crate) fn key_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match (self.shell.play.as_mut(), play::key_named(arg(1))) {
            (Some(p), Some(k)) => p.tap(k),
            (None, _) => println!("[script] no game is running (a key for the window is `press {}`)", arg(1)),
            (_, None) => println!("[script] no key '{}' for the game", arg(1)),
        }
    }

    /// `keyhold NAME SECS`: a key held down for the game (walking: a tap is one frame).
    pub(crate) fn keyhold_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        if let (Some(p), Some(k)) = (self.shell.play.as_mut(), play::key_named(arg(1))) {
            p.hold(k, arg(2).parse().unwrap_or(0.3));
        }
    }

    pub(crate) fn pause_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        if let Some(p) = self.shell.play.as_mut() {
            p.bar.paused = arg(0) == "pause";
        }
    }

    /// The Play tab: `play title|start|here|again|window|MAP X Y [setup]`, `playstep` (one step
    /// while paused), `playspeed N`, `playflag NAME on|off`, `playvar NAME VALUE`,
    /// `playstate on|off` (the State panel), `playinspect on|off`.
    /// (A word with a tile after it is a map, also when the map is called `start`.)
    pub(crate) fn play_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match arg(1) {
            "title" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Title),
            "start" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Start),
            "again" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Again),
            "here" | "" => self.shell.play_here(),
            "window" if arg(2).is_empty() => self.shell.play_window(),
            map => self.shell.play_from(shell::PlayFrom::Tile(map.to_string(), (arg(2).parse().unwrap_or(0), arg(3).parse().unwrap_or(0)), arg(4) == "setup")),
        }
    }

    /// The running game's state becomes the test setup (`playkeep`; `playkeep -` forgets it).
    pub(crate) fn playkeep_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let setup = if arg(1) == "-" { Some(Default::default()) } else { self.shell.play.as_ref().map(|p| p.as_setup()) };
        match setup {
            Some(s) => {
                println!("[testsetup] {}", s.summary());
                self.shell.ws.set_test_setup(s);
            }
            None => println!("[script] no game is running"),
        }
    }

    pub(crate) fn play_bar_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match self.shell.play.as_mut() {
            Some(p) => match arg(0) {
                "playstep" => p.step(),
                "playspeed" => p.bar.speed = arg(1).parse().unwrap_or(1.0),
                "playflag" => p.set_flag(arg(1), arg(2) != "off"),
                "playvar" => p.set_var(arg(1), arg(2).parse().unwrap_or(0)),
                "playstate" => p.bar.show_state = arg(1) != "off",
                // (`playinspect place|definition`: the menu an Inspect click opened, answered.)
                _ if matches!(arg(1), "place" | "definition") => match p.answer_inspected(arg(1) == "place") {
                    Some(a) => self.shell.play_asked(a),
                    None => println!("[script] nothing was clicked with Inspect"),
                },
                _ => p.bar.inspect = arg(1) != "off",
            },
            None => println!("[script] no game is running"),
        }
    }

    /// The Play tab's Console: `playconsole` prints its last lines, `playconsole LINE…`
    /// runs a line in it (`playconsole give potion 2`), `playconsole on|off` shows it.
    /// `playerrors` prints the scripts' errors, `playerrors K` goes to the K-th (from 1).
    pub(crate) fn console_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        match self.shell.play.as_mut() {
            Some(p) if arg(0) == "playconsole" => match arg(1) {
                "" => p.console_tail(12).iter().for_each(|l| println!("[console] {l}")),
                "on" | "off" if cmd.len() == 2 => p.bar.show_console = arg(1) == "on",
                _ => p.run_line(&cmd[1..].join(" ")),
            },
            Some(p) => {
                let errors = p.script_errors();
                match arg(1).parse::<usize>() {
                    Ok(k) if k >= 1 && k <= errors.len() => self.shell.play_asked(crate::play::PlayAsk::ScriptError(errors[k - 1].clone())),
                    _ => errors.iter().enumerate().for_each(|(k, e)| println!("[scripterror] {}: {}", k + 1, e.replace('\n', " | "))),
                }
            }
            None => println!("[script] no game is running"),
        }
    }

    /// The window's own input, as a mouse and a keyboard would make it.
    /// (`click X Y ctrl|shift`: with Ctrl or Shift held; `click X Y right`: the other button, for menus.)
    pub(crate) fn pointer_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let pos = egui::pos2(arg(1).parse().unwrap_or(0.0), arg(2).parse().unwrap_or(0.0));
        self.script.pointer_at(pos, arg(0) == "click", arg(3));
    }

    /// A control by its name (its accessible name or text, as the UI tests find it):
    /// `clickon LABEL… [#K] [ctrl|right]`, `hoveron LABEL… [#K]` (the K-th of several,
    /// in reading order).
    pub(crate) fn control_words(&mut self, ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let controls = labels::on_screen(ctx);
        let (words, how) = labels::how(&controls, &cmd[1..]);
        let click = arg(0) == "clickon";
        match labels::pick(&controls, words) {
            // (Said plainly: a script that goes on as if it had been clicked fails somewhere else.)
            Ok(c) if click && c.disabled => println!("[clickon] {}", c.unusable().unwrap_or_default()),
            Ok(c) => {
                println!("[{}] {}", arg(0), c.describe());
                self.script.pointer_at(c.rect.center(), click, how);
            }
            Err(e) => println!("[{}] {e}", arg(0)),
        }
    }

    /// `where LABEL…`: every control of that name with its place; `labels [TEXT]`: the
    /// named controls on screen (those whose name or value has TEXT).
    pub(crate) fn where_word(&mut self, ctx: &egui::Context, cmd: &[String]) {
        let controls = labels::on_screen(ctx);
        let found = labels::matching(&controls, &cmd[1..].join(" "));
        if found.is_empty() {
            println!("[where] no control on screen is called \"{}\"", cmd[1..].join(" "));
        }
        for c in found {
            println!("[where] {}", c.describe());
        }
    }

    pub(crate) fn labels_word(&mut self, ctx: &egui::Context, cmd: &[String]) {
        let text = cmd[1..].join(" ").to_lowercase();
        let controls = labels::on_screen(ctx);
        let shown: Vec<&labels::Control> = controls.iter().filter(|c| text.is_empty() || c.name.to_lowercase().contains(&text) || c.value.to_lowercase().contains(&text)).collect();
        println!("[labels] {} of {} named controls on screen", shown.len(), controls.len());
        for c in shown {
            println!("[labels] {}", c.describe());
        }
    }

    /// A drag across the window: `drag X1 Y1 X2 Y2` (pressed at the first place, let go at the second).
    pub(crate) fn drag_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let n = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
        let (a, b) = (egui::pos2(n(1), n(2)), egui::pos2(n(3), n(4)));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
        self.script.input.push_back(vec![button(a, true)]);
        for k in 1..=6 {
            self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
        }
        self.script.input.push_back(vec![button(b, false)]);
        self.script.pointer = b;
    }

    /// A drag that stays held: `draghold X1 Y1 X2 Y2` (pressed at the first place, moved to
    /// the second, the button kept down: `wait`, `windowshot`, `status` meanwhile), then
    /// `dragrelease` lets go where the pointer is. A place outside the main window (in its
    /// points: `windows places` says where the others are) is over another window.
    pub(crate) fn draghold_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let n = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
        let (a, b) = (egui::pos2(n(1), n(2)), egui::pos2(n(3), n(4)));
        self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
        self.script.input.push_back(vec![egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
        for k in 1..=6 {
            self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
        }
        self.script.pointer = b;
    }

    pub(crate) fn dragrelease_word(&mut self, _ctx: &egui::Context, _cmd: &[String]) {
        let at = self.script.pointer;
        self.script.input.push_back(vec![egui::Event::PointerMoved(at)]);
        self.script.input.push_back(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    }

    pub(crate) fn wheel_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        let delta = egui::vec2(0.0, arg(1).parse().unwrap_or(0.0));
        self.script.input.push_back(vec![egui::Event::PointerMoved(self.script.pointer)]);
        self.script.input.push_back(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE }]);
    }

    pub(crate) fn type_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        self.script.input.push_back(vec![egui::Event::Text(cmd[1..].join(" "))]);
    }

    /// `press KEY` or a chord, `press ctrl+f`, `press ctrl+shift+p` (Ctrl+C / X / V as the
    /// window's copy, cut and paste).
    pub(crate) fn press_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        if !self.script.chord(arg(1)) {
            println!("[script] no key '{}'", arg(1));
        }
    }

    pub(crate) fn size_word(&mut self, ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(arg(1).parse().unwrap_or(1500.0), arg(2).parse().unwrap_or(800.0))));
    }

    pub(crate) fn allfields_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        self.shell.show_all = arg(1) != "off";
    }

    /// The *New…* gallery (Ctrl+N), with a kind picked: `new [KIND]`.
    pub(crate) fn new_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        self.shell.new_asset = Some(gallery::NewAsset::of(rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1))));
    }

    /// (A script's `quit` never asks about unsaved changes: the run would wait for an
    /// answer until its timeout.)
    pub(crate) fn quit_word(&mut self, ctx: &egui::Context, _cmd: &[String]) {
        self.shell.quit_now = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The events graph in front: `graph [dump|focus entity UID|zone UID|-|functions all|map|find TEXT|-|click NODE]`.
    pub(crate) fn graph_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        for l in self.shell.graph_word(&cmd[1..]) {
            println!("[graph] {l}");
        }
    }

    /// The window's close button: asks first when something isn't saved.
    pub(crate) fn closewindow_word(&mut self, ctx: &egui::Context, _cmd: &[String]) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The toasts that show (`toasts`), the newest's Undo pressed (`toasts undo`).
    pub(crate) fn toasts_word(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        self.shell.toasts_word(&cmd[1..]).iter().for_each(|l| println!("[toasts] {l}"));
    }

    /// Windows torn off: `tearoff TAB [X Y W H]` (as *Move to a new window*), `tearback
    /// TAB|WINDOW|all`, `windows` = the windows and the pinned tabs; `pin TAB`, `unpin TAB`,
    /// `closeothers TAB` (a tab's menu), `closetab TAB` (its cross).
    pub(crate) fn windows_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        println!("[windows] {}", self.shell.windows_word(arg(0), &cmd[1..]));
    }

    /// A picture of window K torn off: `windowshot K PATH` (through the system's X server:
    /// ImageMagick's `import`, as eframe takes no pictures of windows drawn at once; off screen, where it is
    /// drawn inside the picture, that part of it).
    pub(crate) fn windowshot_word(&mut self, ctx: &egui::Context, cmd: &[String]) {
        let arg = args(cmd);
        // (Never asked of the X server there: `import` waits for a click on a window when it finds none of that name.)
        if gfx::window::off_screen_size().is_some() {
            let window = arg(1).parse::<u64>().ok().and_then(|k| self.shell.windows.by_id(k)).map(|w| w.viewport());
            match window.and_then(|w| ctx.memory(|m| m.area_rect(egui::Id::unique(w)))) {
                Some(rect) => self.shot_of(ctx, "windowshot", arg(2).to_string(), Some(rect)),
                None => println!("[windowshot] failed: there is no window {}: {}", arg(1), self.shell.windows.status()),
            }
            return;
        }
        println!("[windowshot] {}", self.window_shot(arg(1), arg(2)));
    }

    /// Back and forward among the documents looked at (as Alt+Left / Alt+Right).
    pub(crate) fn nav_words(&mut self, _ctx: &egui::Context, cmd: &[String]) {
        println!("[nav] {}", self.shell.nav_word(&cmd[..1]));
    }

    /// `windowshot K PATH`: a picture of window K torn off, taken through the X server by its
    /// title (ImageMagick's `import`): eframe takes no pictures of windows drawn at once.
    fn window_shot(&mut self, k: &str, path: &str) -> String {
        let Some(w) = k.parse::<u64>().ok().and_then(|k| self.shell.windows.by_id(k)) else { return format!("failed: there is no window {k}: {}", self.shell.windows.status()) };
        let title = format!("{} - R(ust)PG Studio", w.front().map_or_else(|| "Window".to_string(), |t| t.title(&self.shell.ws)));
        // (`import` waits for a click when the X server knows no window of that name, one not on the screen yet or titled
        // anew this frame, and this thread, which would draw that window, waits for it.)
        match output_within(std::process::Command::new("import").args(["-window", &title, path]), IMPORT_TIME) {
            Ok(Some(out)) if out.status.success() => path.to_string(),
            Ok(Some(out)) => format!("failed: import: {}", String::from_utf8_lossy(&out.stderr).trim()),
            Ok(None) => format!("failed: import found no window titled \"{title}\" in {} seconds (is it on the screen? `wait` after `tearoff`)", IMPORT_TIME.as_secs()),
            Err(e) => format!("failed: import (ImageMagick) can't be run: {e}"),
        }
    }
}

// (Its one test starts `sleep` and `sh`: on Windows the module would hold nothing but an unused import.)
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// `windowshot` stood still for ever when `import` waited for a click: what takes too long is stopped.
    #[test]
    fn a_program_that_waits_for_ever_is_stopped() {
        use std::time::{Duration, Instant};
        let began = Instant::now();
        assert!(output_within(std::process::Command::new("sleep").arg("60"), Duration::from_millis(200)).unwrap().is_none());
        assert!(began.elapsed() < Duration::from_secs(20));
        let out = output_within(std::process::Command::new("sh").args(["-c", "echo no window >&2; exit 3"]), Duration::from_secs(20)).unwrap().expect("done in time");
        assert_eq!((out.status.code(), String::from_utf8_lossy(&out.stderr).trim()), (Some(3), "no window"));
        assert!(output_within(&mut std::process::Command::new("no-such-program-of-the-test"), Duration::from_secs(1)).is_err());
    }
}
