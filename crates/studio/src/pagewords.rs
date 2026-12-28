//! What the script's words of the pages and workshops do in the window (`words.rs` has the table): which tab is meant, then
//! the page's own `word` and `status`. A new page keeps its `script_word` in its own file instead.

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use crate::shell::{material_key, selected_owner, PlayFrom, Shell, Tab};

impl Shell {
    /// The script's `watch` word: `watch` = `clean|changed:FILES` (files another program, or
    /// the editor elsewhere, changed under unsaved changes: the definitions, maps, and scripts
    /// open in tabs); `watch reload|keep` answers every bar that asks.
    pub fn watch_word(&mut self, args: &[String]) -> String {
        let answer = match args.first().map(String::as_str) {
            Some("reload") => Some(true),
            Some("keep") => Some(false),
            _ => None,
        };
        if let Some(take) = answer {
            if !self.ws.watch.changed.is_empty() {
                self.ws.watch_answer(take);
            }
            for tab in self.scripts.values_mut() {
                tab.answer_disk(take, 0.0);
            }
        }
        let mut changed = self.ws.watch.changed.clone();
        let mut scripts: Vec<String> = self.scripts.values().filter(|t| t.changed_on_disk()).map(|t| format!("scripts/{}", t.name())).collect();
        scripts.sort();
        changed.extend(scripts);
        if changed.is_empty() {
            "clean".into()
        } else {
            format!("changed:{}", changed.join(","))
        }
    }

    /// `graph …` with an events graph's tab in front (`GraphView::word`); prints its lines.
    pub fn graph_word(&mut self, args: &[String]) -> Vec<String> {
        let Some(Tab::Graph(map)) = self.in_front() else { return vec!["failed: no events graph is in front (map.graph)".into()] };
        // (`graph focus entity 12`: selected on the map, then shown alone.)
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        if arg(0) == "focus" {
            let sel = match (arg(1), arg(2).parse::<u32>()) {
                ("entity", Ok(uid)) => Some(editor_core::workspace::Selection::Entity(uid)),
                ("zone", Ok(uid)) => Some(editor_core::workspace::Selection::Zone(uid)),
                _ => None,
            };
            if let Some(sel) = sel {
                self.maps.entry(map.clone()).or_default().select(sel);
            }
        }
        let selected = selected_owner(&self.maps, &map);
        let (lines, go) = self.graphs.entry(map.clone()).or_default().word(&self.ws, &map, selected, args);
        if let Some(t) = go {
            self.go_to(&t);
        }
        lines
    }

    /// The timeline of the cut-scene tab in front: `time SECS`, `cue TRACK CUE` (picks one),
    /// `add TRACK ACTION…` (a cue at the playhead, the action by its name), `play`. Returns
    /// its `status` line ("" when no cut-scene's tab is in front).
    pub fn timeline_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Cutscene, id)) = self.in_front() else { return String::new() };
        let Some(pos) = self.ws.project.db.cutscenes.iter().position(|d| d.id == id) else { return String::new() };
        let tl = self.pages.timelines.entry(id.clone()).or_default();
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        match arg(0) {
            "time" => tl.time = arg(1).parse().unwrap_or(0.0),
            "cue" => tl.sel = Some((arg(1).parse().unwrap_or(0), arg(2).parse().unwrap_or(0))),
            "add" => {
                let mut def = self.ws.project.db.cutscenes[pos].clone();
                if tl.add_cue(&mut def, arg(1).parse().unwrap_or(0), &args[2.min(args.len())..].join(" ")) {
                    self.ws.begin(&format!("Change the cut-scene {id}"));
                    self.ws.project.db.cutscenes[pos] = def;
                } else {
                    let offers: Vec<&str> = def.tracks.get(arg(1).parse().unwrap_or(0)).map_or(Vec::new(), |t| editor_core::cutscene::offered(t.kind, &t.target).iter().map(|a| a.label()).collect());
                    return format!("{id}: that track offers no such action (it offers: {})", offers.join(", "));
                }
            }
            "map" => {
                if let Some(map) = self.ws.cutscene_map(&id) {
                    self.show_above(Tab::Map(map), &Tab::Def(RefKind::Cutscene, id.clone()));
                    // (The cut-scene's tab keeps the keyboard and the script's words.)
                    if let Some(path) = self.dock.find_tab(&Tab::Def(RefKind::Cutscene, id.clone())) {
                        let _ = self.dock.set_active_tab(path);
                        self.dock.set_focused_node_and_surface(path.node_path());
                    }
                }
                return format!("{id}: its map above");
            }
            "play" => {
                let at = tl.time;
                self.play_from(PlayFrom::Cutscene(id.clone(), at));
                return format!("{id} playing from {at:.1} s");
            }
            _ => {}
        }
        let tl = &self.pages.timelines[&id];
        let preview = self.ws.cutscene_preview(&id, tl.time);
        let actors: Vec<String> = preview.as_ref().map_or(Vec::new(), |p| p.actors.iter().map(|(n, v, w)| format!("{n}@{:.1},{:.1}{}", v.x, v.y, if *w { "~" } else { "" })).collect());
        let cam = preview.and_then(|p| p.camera).map_or("-".into(), |(c, z)| format!("{:.1},{:.1}x{z:.1}", c.x, c.y));
        format!("{id}{} [{}] cam={cam}", tl.status(&self.ws.project.db.cutscenes[pos]), actors.join(" "))
    }

    /// The canvas of the visual script's tab in front: the words of `NodesView::word`; alone,
    /// its `status` line ("" when no visual script's tab is in front).
    pub fn nodes_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::VisualScript, id)) = self.in_front() else { return String::new() };
        let view = self.pages.nodes.entry(id.clone()).or_default();
        if args.is_empty() {
            view.status(&self.ws, &id)
        } else {
            view.word(&mut self.ws, &id, args)
        }
    }

    /// The document of the world map's tab in front: the words of `WorldDoc::word`; alone, its
    /// `status` line (`None` when no world map's tab is in front).
    pub fn world_doc_word(&mut self, args: &[String]) -> Option<String> {
        let Some(Tab::Def(RefKind::WorldMap, id)) = self.in_front() else { return None };
        Some(self.pages.world_docs.entry(id.clone()).or_default().word(&mut self.ws, &id, args))
    }

    /// The document of the world map's tab in front, with its id (the script's `worldclick`).
    pub fn world_doc(&mut self) -> Option<(&mut crate::worlddoc::WorldDoc, String)> {
        let Some(Tab::Def(RefKind::WorldMap, id)) = self.in_front() else { return None };
        Some((self.pages.world_docs.entry(id.clone()).or_default(), id))
    }

    /// The workshop of the prop's tab in front: `state NAME`, `turn`, `dark on|off`; returns
    /// its `status` line ("" when no prop's tab is in front).
    pub fn prop_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Prop, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.stages.entry(id.clone()).or_default();
        stage.word(&mut self.ws, &id, args);
        stage.status(&self.ws, &id)
    }

    /// The workshop of the item's tab in front: the words of `ItemStage::word`; returns its
    /// `status` line ("" when no item's tab is in front).
    pub fn item_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Item, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.item_stages.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The designer of the quest's tab in front: `questshop::word`; "" when no quest's tab is in front.
    pub fn quest_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Quest, id)) = self.in_front() else { return String::new() };
        crate::questshop::word(&mut self.ws, &id, args)
    }

    /// `testsetup …` (`setupwin::word`; `open` / `close` the window): the setup's summary.
    pub fn testsetup_word(&mut self, args: &[String]) -> String {
        match args.first().map(String::as_str) {
            Some("open") => self.setup = Some(crate::setupwin::SetupWindow::open(&self.ws)),
            Some("close") => self.setup = None,
            _ => {
                if let Err(e) = crate::setupwin::word(&mut self.ws, args) {
                    return format!("failed: {e}");
                }
            }
        }
        // (An open window shows what the word changed.)
        if let Some(w) = &mut self.setup {
            w.setup = self.ws.test_setup();
        }
        let s = self.ws.test_setup();
        format!("{}{}", if s == Default::default() { "none".to_string() } else { s.summary() }, if self.setup.is_some() { " window=open" } else { "" })
    }

    /// The animation's tab in front: the words of `AnimStage::word`; returns its `status` line
    /// ("" when no animation's tab is in front).
    pub fn anim_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Animation, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.anim_stages.entry(id.clone()).or_default();
        match stage.word(&self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The workshop of the character's tab in front: the words of `CharStage::word`; returns
    /// its `status` line ("" when no character's tab is in front).
    pub fn char_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Character, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.figures.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The Generate art page: the words of `ArtPage::word`; returns its `status` lines.
    pub fn art_word(&mut self, args: &[String]) -> String {
        match self.pages.art.word(&mut self.ws, args) {
            Ok(()) => self.pages.art.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The Help tab: the words of `HelpView::word`, and `topic` (as F1); returns its `status` line.
    pub fn help_word(&mut self, args: &[String]) -> String {
        if args.first().map(String::as_str) == Some("topic") {
            self.open_help();
            return self.help.status();
        }
        // (*What's new* as its button opens it: in front, and the news count as seen.)
        if args.first().map(String::as_str) == Some("news") && args.len() == 1 {
            self.open_news();
            return self.help.status();
        }
        match self.help.word(args) {
            Ok(()) => {
                // (A chapter opened is one to look at: its tab comes in front.)
                if args.first().map(String::as_str) == Some("open") {
                    self.show_tab(Tab::Help);
                }
                self.help.status()
            }
            Err(e) => format!("failed: {e}"),
        }
    }

    /// Translations on the Languages page: the words of `LangPage::word`; returns its `status` line.
    pub fn lang_word(&mut self, args: &[String]) -> String {
        match self.pages.langs.word(&mut self.ws, args) {
            Ok(want) => {
                if let Some(crate::langpage::Want::PlayIn(code, now)) = want {
                    self.play_in(code, now);
                }
                format!("{} play={}", self.pages.langs.status(&self.ws), self.play_lang.as_deref().unwrap_or("-"))
            }
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *Clean up unused files…*: `open`, `pick KEY on|off`, `delete`, `keep`, `cancel`; returns
    /// `closed` or `TICKED/ALL` with a line an entry.
    pub fn cleanup_word(&mut self, args: &[String]) -> String {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        match arg(0) {
            "open" => {
                if let Err(e) = self.run("assets.cleanup") {
                    return format!("failed: {e}");
                }
                // (A script reads the list at once: it waits for the look through the project.)
                if let Some(mut w) = self.cleanup.take() {
                    if w.take_scan(&mut self.ws, true) {
                        self.cleanup = Some(w);
                    } else {
                        return format!("failed: {}", self.ws.status.0);
                    }
                }
            }
            "pick" => {
                if let Some(w) = self.cleanup.as_mut().filter(|w| w.cleanup.picks.contains_key(arg(1))) {
                    w.cleanup.picks.insert(arg(1).to_string(), arg(2) == "on");
                } else {
                    return format!("failed: nothing unused is called {}", arg(1));
                }
            }
            "delete" | "keep" => {
                let Some(mut w) = self.cleanup.take() else { return "failed: the clean-up isn't open".into() };
                match self.ws.cleanup_apply(&w.cleanup, arg(0) == "delete") {
                    Ok(said) => self.ws.set_status(said),
                    Err(e) => {
                        w.failed = true;
                        self.ws.set_status(format!("Cleaning up failed: {e}"));
                    }
                }
                let failed = w.failed.then(|| self.ws.status.0.clone());
                self.cleanup_closed(w);
                if let Some(e) = failed {
                    return format!("failed: {e}");
                }
            }
            // (The window's close button: on leaving, that goes on too.)
            "cancel" => {
                if let Some(w) = self.cleanup.take() {
                    self.cleanup_closed(w);
                }
            }
            _ => {}
        }
        match &self.cleanup {
            Some(w) => std::iter::once(w.status()).chain(w.listing()).collect::<Vec<_>>().join("\n[cleanup] "),
            None => "closed".into(),
        }
    }

    /// Plugins on the Scripts & plugins page: the words of `PluginsPage::word`; returns its `status` line.
    pub fn plugins_word(&mut self, args: &[String]) -> String {
        match self.pages.plugins.word(&mut self.ws, args) {
            Ok(()) => self.pages.plugins.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The AI agents page: the words of `AgentsPage::word`; returns its `status` line.
    pub fn agents_word(&mut self, ctx: &egui::Context, args: &[String]) -> String {
        match self.agents.word(ctx, &mut self.ws, args) {
            Ok(()) => self.agents.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The tour that is followed: the words of `TourPanel::word`; returns its `status` line.
    pub fn tour_word(&mut self, ctx: &egui::Context, args: &[String]) -> String {
        match self.pages.tour.word(&self.ws, args) {
            Ok(()) => self.pages.tour.status(ctx, &self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The packs of the Library tab: the words of `PacksPage::word`; returns its `status` line.
    pub fn packs_word(&mut self, args: &[String]) -> String {
        // `packs share …`: the *Share as a pack* window (opened as the menu opens it).
        if args.first().is_some_and(|a| a == "share") {
            if self.share.is_none() {
                if let Err(e) = self.open_share() {
                    return format!("failed: {e}");
                }
            }
            let w = self.share.as_mut().expect("opened above");
            return match w.word(&mut self.ws, &args[1..]) {
                Ok(true) => w.status(),
                Ok(false) => {
                    self.share = None;
                    "closed".into()
                }
                Err(e) => format!("failed: {e} | {}", w.status()),
            };
        }
        self.pages.library.on_packs = true;
        match self.pages.library.packs.word(&mut self.ws, args) {
            Ok(()) => self.pages.library.packs.status(&mut self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The pixel editor of the texture's or ground material's tab in front: the words of
    /// `PixelEdit::word`; returns its `status` line ("" when neither's tab is in front).
    pub fn pixels_word(&mut self, args: &[String]) -> String {
        let (id, material) = match self.in_front() {
            Some(Tab::Def(RefKind::Texture, id)) => (id, false),
            Some(Tab::Def(RefKind::Material, id)) => (id, true),
            _ => return String::new(),
        };
        let edit = if material { self.pages.pixels.entry(material_key(&id)).or_insert_with(crate::pixeledit::PixelEdit::of_material) } else { self.pages.pixels.entry(id.clone()).or_default() };
        // (The frame a sheet is painted in is the one picked in its picture.)
        if let (false, Some("frame"), Some(k)) = (material, args.first().map(String::as_str), args.get(1).and_then(|k| k.parse().ok())) {
            self.pages.textures.entry(id.clone()).or_default().frame = Some(k);
        }
        match edit.word(&mut self.ws, &id, args) {
            Ok(()) => edit.status(&id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The workshop of the 3D model's tab in front: the words of `ModelStage::word`; returns
    /// its `status` line ("" when no model's tab is in front).
    pub fn model_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Model, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.model_stages.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The sound's tab in front: `play`, `loop`, `stop`; returns its `status` line ("" when no
    /// sound's tab is in front).
    pub fn sound_word(&mut self, args: &[String], now: f64) -> String {
        let Some(Tab::Def(RefKind::Sound, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.sounds.entry(id.clone()).or_default();
        match args.first().map(String::as_str) {
            Some("play") => stage.play(&self.ws, &id, false, now),
            Some("loop") => stage.play(&self.ws, &id, true, now),
            Some("stop") => stage.stop(),
            Some(_) => {
                if let Err(e) = stage.word(&mut self.ws, &id, args) {
                    return format!("{id}: {e}");
                }
            }
            None => {}
        }
        stage.status(&self.ws, &id)
    }

    /// The spell's tab in front: `aim DX DY`, `aim -`; returns its `status` line ("" when no
    /// spell's tab is in front).
    pub fn spell_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Spell, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.spells.entry(id.clone()).or_default();
        if let Err(e) = stage.word(&mut self.ws, &id, args) {
            return format!("{id}: {e}");
        }
        stage.status(&self.ws, &id)
    }

    /// The texture's tab in front: `cut ACROSS DOWN`, `frame K`; returns its `status`
    /// line ("" when no sheet's tab is in front).
    pub fn texture_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Texture, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.textures.entry(id.clone()).or_default();
        let num = |k: usize| args.get(k).and_then(|a| a.parse::<u32>().ok());
        match args.first().map(String::as_str) {
            Some("cut") => {
                stage.cut(&mut self.ws, &id, num(1).unwrap_or(1), num(2).unwrap_or(1));
            }
            Some("frame") => stage.frame = num(1),
            _ => {}
        }
        stage.status(&self.ws, &id)
    }

    /// The find bar of the script tab in front: `ScriptTab::find_word`; returns the tab's line
    /// ("" when no script's tab is in front).
    pub fn find_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Script(f)) = self.in_front() else { return String::new() };
        let Some(tab) = self.scripts.get_mut(&f) else { return String::new() };
        match tab.find_word(&self.ws, args) {
            Ok(Some(crate::scriptedit::Ask::Found(path, at, query))) => {
                let n = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.scripts.entry(n.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path)).find_at(&query, at);
                self.show_tab(Tab::Script(n));
            }
            Ok(_) => {}
            Err(e) => return e,
        }
        self.script_status()
    }

    /// `script=…` of the script tab in front ("" when none is).
    pub fn script_status(&mut self) -> String {
        match self.in_front() {
            Some(Tab::Script(f)) => self.scripts.get(&f).map_or_else(String::new, |t| t.status()),
            _ => String::new(),
        }
    }
}
