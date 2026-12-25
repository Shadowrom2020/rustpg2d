//! The asset library as the workspace uses it: opened when first needed, assets copied from it
//! into the project and from the project into it.

use anyhow::{Context, Result};
use rustpg_content::library::{self, AssetRef, Bundle};
use rustpg_engine::project::Project;
use rustpg_engine::refactor::RefKind;

use crate::workspace::Workspace;

/// The asset library, opened on first use.
#[derive(Default)]
pub struct LibState {
    pub lib: Option<Project>,
    pub error: Option<String>,
    /// The library changed: whoever shows its pictures loads them again.
    pub tex_dirty: bool,
    /// Said once, then taken by the window: the editor has a newer starter library than the
    /// library has installed (`crate::starter::news`).
    pub news: Option<String>,
    /// [`LibState::check_news`] looked already.
    news_checked: bool,
}

impl LibState {
    pub fn ensure_loaded(&mut self) {
        if self.lib.is_some() || self.error.is_some() {
            return;
        }
        let dir = library::library_dir();
        match crate::starter::open_library(&dir) {
            Ok(p) => {
                if self.news.is_none() {
                    self.news = crate::starter::news(&p.root);
                }
                self.news_checked = true;
                self.lib = Some(p);
                self.tex_dirty = true;
            }
            Err(e) => self.error = Some(format!("Cannot open the asset library at {}: {e:#}", library::library_dir().display())),
        }
    }

    /// Once a session, without opening the library: whether the editor has a newer starter
    /// library than the one the library has installed ([`LibState::news`] then says so).
    pub fn check_news(&mut self) {
        if !std::mem::replace(&mut self.news_checked, true) && self.news.is_none() {
            let dir = library::library_dir();
            if dir.join(crate::packs::RECORD).is_file() {
                self.news = crate::starter::news(&dir);
            }
        }
    }
}

/// What the home screen's *A new game* asks (what the 0.35 wizard asked): made into a project by
/// [`Workspace::set_up_new_game`]. The defaults make what a new game was before these were asked.
#[derive(Clone, Debug, PartialEq)]
pub struct NewGame {
    /// What the game is called ("" = like its file).
    pub name: String,
    /// It starts with the basics from the asset library ([`BASICS`]); else empty.
    pub basics: bool,
    /// The hero's sex: chosen by the player in the creator (male without it), or always one.
    pub sex: rustpg_engine::project::SexChoice,
    /// Players make their own character when they start a new game (the character creator).
    pub creator: bool,
    /// The first map's size in tiles.
    pub map: (u32, u32),
}

impl Default for NewGame {
    fn default() -> Self {
        NewGame { name: String::new(), basics: true, sex: rustpg_engine::project::SexChoice::Both, creator: false, map: NewGame::MAP }
    }
}

impl NewGame {
    /// The first map's size unless another is asked for (as `create_project` makes it).
    pub const MAP: (u32, u32) = (40, 30);
    /// The smallest first map.
    pub const MAP_MIN: u32 = 8;

    /// Takes the script's words for it: `sex:male|female|ask`, `creator:on|off`, `map:WxH`,
    /// `basics:on|off`. Returns the words that are none of these (the path, say), in order.
    pub fn take_words<'a>(&mut self, words: &[&'a str]) -> Result<Vec<&'a str>, String> {
        use rustpg_engine::project::SexChoice;
        let mut rest = Vec::new();
        for w in words {
            match w.split_once(':') {
                Some(("sex", v)) => {
                    self.sex = match v {
                        "male" => SexChoice::Male,
                        "female" => SexChoice::Female,
                        "ask" | "both" => SexChoice::Both,
                        _ => return Err(format!("sex:{v}: male, female or ask")),
                    }
                }
                Some(("creator", v)) | Some(("basics", v)) => {
                    let on = match v {
                        "on" | "yes" => true,
                        "off" | "no" => false,
                        _ => return Err(format!("{w}: on or off")),
                    };
                    if w.starts_with("creator") {
                        self.creator = on;
                    } else {
                        self.basics = on;
                    }
                }
                Some(("map", v)) => {
                    let size = v.split_once(['x', 'X']).and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)));
                    self.map = size.ok_or_else(|| format!("map:{v}: the size as WxH, e.g. map:60x40"))?;
                }
                _ => rest.push(*w),
            }
        }
        Ok(rest)
    }
}

/// The class a new game's hero has: the plainest to play, and the one whose choices of level 1
/// are made below ([`classed`]), so a new game starts without asking for any.
pub const HERO_CLASS: &str = "fighter";

/// Makes `hero` a level 1 hero of [`HERO_CLASS`] with a stat block, where it has none: without
/// them a game without the character creator starts with a plain hero, which the project check says.
fn classed(hero: &mut rustpg_engine::defs::CharacterDef, class: &rustpg_engine::classes::ClassDef) {
    use rustpg_engine::srd::Ability;
    if hero.class.is_none() {
        let picks = [("fighter-fighting-style".to_string(), vec!["feat:defense".to_string()])].into_iter().collect();
        hero.class = Some(rustpg_engine::classes::HeroClass { class: class.id.clone(), picks, ..Default::default() });
        hero.level = 1;
    }
    if hero.stats.is_none() {
        let abilities = class.standard_array();
        let bonus = |a: Ability| abilities.modifier(a);
        hero.stats = Some(rustpg_engine::srd::StatBlock {
            ac: 10 + bonus(Ability::Dex),
            hp: class.hit_die as i32 + bonus(Ability::Con),
            hit_dice: format!("1d{}+{}", class.hit_die, bonus(Ability::Con)),
            speed_ft: 30,
            proficiencies: vec!["athletics".into(), "perception".into()],
            languages: "Common".into(),
            cr: "1/8".into(),
            xp: 25,
            creature_type: "humanoid".into(),
            abilities,
            ..Default::default()
        });
    }
}

/// What a new game starts with, from the asset library (those it has): ground materials,
/// scatter sets, walls, the hero with his class and the heroine's figure, a few items and props.
pub const BASICS: [(rustpg_engine::refactor::RefKind, &str); 31] = {
    use rustpg_engine::refactor::RefKind::*;
    [
        (Material, "grass"),
        (Material, "meadow"),
        (Material, "dirt"),
        (Material, "sand"),
        (Material, "water"),
        (Material, "cobblestone"),
        (Material, "flagstones"),
        (Material, "wood_floor"),
        (Scatter, "forest"),
        (Scatter, "rocks"),
        (Prop, "stone_wall"),
        (Prop, "wood_fence"),
        (Character, "hero"),
        (Class, HERO_CLASS),
        // (What that class chooses from as it goes up.)
        (Feat, "archery"),
        (Feat, "defense"),
        (Feat, "great-weapon-fighting"),
        (Feat, "two-weapon-fighting"),
        (Feat, "ability-score-improvement"),
        (Model, "hero"),
        (Model, "heroine"),
        (Item, "coin"),
        (Item, "apple"),
        (Item, "potion"),
        (Item, "sword"),
        (Item, "key"),
        (Prop, "chest"),
        (Prop, "sign"),
        (Prop, "barrel"),
        (Prop, "well"),
        (Prop, "boulder"),
    ]
};

/// One asset of the library as the Library tab lists and filters it.
#[derive(Clone, Debug, PartialEq)]
pub struct LibAsset {
    pub kind: RefKind,
    pub id: String,
    pub name: String,
    /// The pack whose work it is (id and title); `None`: the creator's own (sent from a project).
    pub pack: Option<(String, String)>,
    /// Its pack's licence ("" = none said, or the creator's own).
    pub licence: String,
    /// Its pack's tags and the creator's own, in the alphabet's order.
    pub tags: Vec<String>,
    /// Its values for each filter of its kind ([`crate::libfilter::FILTERS`]), by the filter's
    /// word: read with the list, so filtering reads no file.
    pub facets: crate::libfilter::Facets,
}

impl LibAsset {
    /// Its look is a stand-in, replaced in a later release: it has the tag
    /// [`rustpg_content::packs::PLACEHOLDER_TAG`] (the starter's marks, or the creator's own).
    pub fn placeholder(&self) -> bool {
        self.tags.iter().any(|t| t.eq_ignore_ascii_case(rustpg_content::packs::PLACEHOLDER_TAG))
    }
}

/// An asset of the library looked at closely: where it is from, under which licence, what
/// comes along when it is added.
#[derive(Clone, Debug, PartialEq)]
pub struct LibDetail {
    pub asset: LibAsset,
    /// Its pack's manifest (`None`: the creator's own).
    pub pack: Option<rustpg_content::packs::PackManifest>,
    /// The creator's own tags (the others are the pack's).
    pub own_tags: Vec<String>,
    /// What comes into a project with it (pictures, sounds, models, what it uses).
    pub needs: Vec<AssetRef>,
    /// The script functions that come along.
    pub functions: Vec<String>,
    /// The project has it (under the same id).
    pub in_project: bool,
}

/// What many assets are called in a step's name: their kind's when they are all of one
/// ("spell": *Add 21 spells from the library*), else "asset".
fn new_noun(assets: &[AssetRef]) -> String {
    match assets.first() {
        Some((kind, _)) if assets.iter().all(|a| a.0 == *kind) => kind.label().to_lowercase(),
        _ => "asset".into(),
    }
}

/// The kinds whose assets can stand on a map (dragged from the Library tab onto one).
pub fn placeable(kind: RefKind) -> bool {
    matches!(kind, RefKind::Character | RefKind::Prop | RefKind::Item | RefKind::Structure)
}

impl Workspace {
    /// Everything the library holds, by kind (in [`library::KINDS`]' order) and name, with the
    /// pack each is the work of, its licence and tags (the packs' and the creator's own).
    pub fn library_assets(&mut self) -> Vec<LibAsset> {
        self.lib.ensure_loaded();
        let Some(lib) = self.lib.lib.as_ref() else { return Vec::new() };
        let installed = crate::packs::installed_at(&lib.root);
        let meta = crate::meta::Meta::load(&lib.root);
        // (Which packs brought each id: most were brought by one.)
        let mut claims: std::collections::HashMap<(&str, &str), Vec<usize>> = std::collections::HashMap::new();
        for (k, p) in installed.iter().enumerate() {
            for (kind, id) in &p.assets {
                claims.entry((kind.as_str(), id.as_str())).or_default().push(k);
            }
        }
        let mut out = Vec::new();
        for kind in library::KINDS {
            // (Each definition as its file holds it, once: its name and its filters' values.)
            let rows: Vec<(String, String, crate::libfilter::Facets)> = {
                use rustpg_engine::defs::Def;
                rustpg_engine::with_def_kind!(kind, |T| T::list(&lib.db)
                    .iter()
                    .map(|d| {
                        let v = serde_json::to_value(d).unwrap_or_default();
                        let name = ["name", "title"].iter().find_map(|f| v.get(*f).and_then(|n| n.as_str()).filter(|n| !n.is_empty()).map(str::to_string)).unwrap_or_else(|| d.id().to_string());
                        (d.id().to_string(), name, crate::libfilter::facets_of(kind, d.id(), &v))
                    })
                    .collect(), else => Vec::new())
            };
            for (id, name, facets) in rows {
                let pack = match claims.get(&(kind.name(), id.as_str())).map(Vec::as_slice) {
                    None | Some([]) => None,
                    Some([one]) => installed.get(*one),
                    Some(_) => crate::packs::owner_of(&installed, &lib.db, &lib.root, &(kind, id.clone())),
                };
                let mut tags: Vec<String> = pack.map(|p| p.manifest.tags.clone()).unwrap_or_default();
                tags.extend(pack.and_then(|p| p.manifest.asset_tags.get(&crate::meta::Meta::key(kind, &id))).cloned().unwrap_or_default());
                tags.extend(meta.of(kind, &id).map(|m| m.tags.clone()).unwrap_or_default());
                tags.sort_by_key(|t| t.to_lowercase());
                tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
                out.push(LibAsset { kind, name, pack: pack.map(|p| (p.manifest.id.clone(), p.manifest.title.clone())), licence: pack.map(|p| p.manifest.licence.clone()).unwrap_or_default(), tags, id, facets });
            }
        }
        out
    }

    /// One asset of the library looked at closely (`None`: the library has none such).
    pub fn library_detail(&mut self, kind: RefKind, id: &str) -> Option<LibDetail> {
        let asset = self.library_assets().into_iter().find(|a| a.kind == kind && a.id == id)?;
        let lib = self.lib.lib.as_ref()?;
        let pack = asset.pack.as_ref().and_then(|(pid, _)| crate::packs::installed_at(&lib.root).into_iter().find(|p| p.manifest.id == *pid)).map(|p| p.manifest);
        let own_tags = crate::meta::Meta::load(&lib.root).of(kind, id).map(|m| m.tags.clone()).unwrap_or_default();
        let bundle = Bundle::collect_with_needed_scripts(&lib.db, &lib.root, rustpg_engine::project::TILE_SIZE, "", &[(kind, id.to_string())]).ok();
        let needs = bundle.as_ref().map(|b| library::all_assets(&b.db).into_iter().filter(|a| !(a.0 == kind && a.1 == id)).collect()).unwrap_or_default();
        let functions = bundle.map(|b| b.scripts.keys().cloned().collect()).unwrap_or_default();
        Some(LibDetail { in_project: self.project.db.has(kind, id), asset, pack, own_tags, needs, functions })
    }

    /// The creator's own tag `tag` put on (`on`) or taken off `assets` of the library (kept in
    /// the library's `editor/meta.ron`; the packs' own tags come with them and stay).
    pub fn library_tag(&mut self, assets: &[AssetRef], tag: &str, on: bool) -> Result<(), String> {
        let tag = tag.trim();
        if tag.is_empty() {
            return Err("a tag needs a word".into());
        }
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().ok_or("the asset library isn't available")?;
        let mut meta = crate::meta::Meta::load(&lib.root);
        for (kind, id) in assets {
            let m = meta.assets.entry(crate::meta::Meta::key(*kind, id)).or_default();
            m.tags.retain(|t| !t.eq_ignore_ascii_case(tag));
            if on {
                m.tags.push(tag.to_string());
            }
        }
        let db = &lib.db;
        meta.save(&lib.root, |key| key.split_once(':').and_then(|(k, id)| Some((RefKind::parse(k)?, id))).is_some_and(|(k, id)| db.has(k, id))).map_err(|e| format!("{e:#}"))?;
        self.lib.tex_dirty = true;
        Ok(())
    }

    /// An asset dragged from the library onto the project (a map, the Project browser): the
    /// project's own when it has one under that id, else brought in with what it needs (as
    /// *Add to the project* does). `step` names the step it is part of. Returns whether it was
    /// brought in.
    pub fn bring_from_library(&mut self, kind: RefKind, id: &str, step: &str) -> Result<bool, String> {
        if self.project.db.has(kind, id) {
            return Ok(false);
        }
        self.lib.ensure_loaded();
        if !self.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, id)) {
            return Err(format!("the asset library has no {} \"{id}\"", kind.label().to_lowercase()));
        }
        self.begin(step);
        self.library_to_project(&[(kind, id.to_string())]).map_err(|e| format!("{e:#}"))?;
        self.refresh_refs();
        self.stale = true;
        Ok(true)
    }

    /// *Add N to the project*: library assets (many at once: all the level 3 spells) into the
    /// project with what they need, as ONE step of the history. What the project has under the
    /// same id already stays as it is and is left out (adding it again would make a copy beside
    /// it). Returns what was done in a sentence, or why nothing was.
    pub fn library_add_many(&mut self, assets: &[AssetRef]) -> Result<String, String> {
        self.lib.ensure_loaded();
        let Some(lib) = self.lib.lib.as_ref() else { return Err(self.lib.error.clone().unwrap_or_else(|| "the asset library isn't available".into())) };
        if let Some((kind, id)) = assets.iter().find(|a| !library::exists(&lib.db, a)) {
            return Err(format!("the asset library has no {} \"{id}\"", kind.label().to_lowercase()));
        }
        let (had, new): (Vec<AssetRef>, Vec<AssetRef>) = assets.iter().cloned().partition(|a| self.project.db.has(a.0, &a.1));
        if new.is_empty() {
            return Err(if had.is_empty() { "nothing is ticked".into() } else { format!("the project has {} already", if had.len() == 1 { format!("\"{}\"", had[0].1) } else { format!("all {}", had.len()) }) });
        }
        let started = std::time::Instant::now();
        self.begin(&if new.len() == 1 { format!("Add {} from the library", new[0].1) } else { format!("Add {} from the library", crate::words::count_of(new.len(), &new_noun(&new))) });
        let said = self.library_to_project(&new).map_err(|e| format!("{e:#}"))?;
        self.refresh_refs();
        self.stale = true;
        if std::env::var_os("RUSTPG_PERF").is_some() {
            eprintln!("[perf] library: {} added in {} ms", new.len(), started.elapsed().as_millis()); // (Printed: an answer of RUSTPG_PERF, no message.)
        }
        Ok(if had.is_empty() { said } else { format!("{} (the project had {} already: left as {} {})", said.trim_end_matches(" Save the definitions to keep them."), had.len(), if had.len() == 1 { "it" } else { "they" }, if had.len() == 1 { "is" } else { "are" }) })
    }

    /// The whole library as a workspace of its own to draw pictures of its assets from: nothing
    /// is loaded at first; the sheets and ground materials are read when one is first shown
    /// ([`Workspace::picture_ready`]). Nothing is written.
    pub fn library_pictures(&mut self) -> Option<Workspace> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref()?;
        let project = Project { root: lib.root.clone(), config: lib.config.clone(), db: lib.db.clone() };
        Some(Workspace::with_project(project, false, self.gpu))
    }

    /// Reads what the picture of `kind` `id` is drawn from when it isn't loaded yet (a sheet, a
    /// ground material's texture): for [`Workspace::library_pictures`]. False when its picture
    /// needs more (a figure's model, a structure: [`Workspace::library_look`]).
    pub fn picture_ready(&mut self, kind: RefKind, id: &str) -> bool {
        let db = &self.project.db;
        let sheet = match kind {
            // (Icons are picture files: the window reads them itself.)
            RefKind::Item | RefKind::Spell | RefKind::Achievement => return true,
            // (A prop's picture is a file the window reads; drawn as a model without one, its model
            // is shown: a look of its own.)
            RefKind::Prop => match db.prop(id) {
                Some(p) if !p.picture.is_empty() => return true,
                Some(p) if p.texture.is_empty() && !p.model_at(0).is_empty() => return false,
                p => p.map(|p| p.texture.texture.clone()),
            },
            RefKind::Texture => Some(id.to_string()),
            RefKind::Material => {
                // (Read here rather than with `Assets::load_material`, which counts as the art
                // loaded anew: every picture shown would be made again.)
                if let Some(def) = db.material(id).filter(|d| !d.texture.is_empty() && !self.assets.materials.contains_key(id)) {
                    let image = std::fs::read(self.project.path(&def.texture)).ok().and_then(|b| gfx::texture::Image::from_file_with_format(&b, None).ok());
                    if let Some(image) = image {
                        self.assets.material_frames.insert(id.to_string(), def.frames.max(1) as u32);
                        self.assets.materials.insert(id.to_string(), std::sync::Arc::new(image));
                    }
                }
                return true;
            }
            _ => return false,
        };
        if let Some(def) = sheet.filter(|s| !s.is_empty() && !self.assets.sheets.contains_key(s)).and_then(|s| self.project.db.texture(&s).cloned()) {
            self.assets.load_sheet(&self.project, &def);
        }
        true
    }
}

impl Workspace {
    /// Adds library assets (with their dependencies) to the project.
    pub fn library_to_project(&mut self, assets: &[AssetRef]) -> Result<String> {
        let report = self.library_merge(assets)?;
        Ok(format!("Added to the project: {}. Save the definitions to keep them.", report.summary()))
    }

    /// [`Workspace::library_to_project`] with what was merged: what came, what was there, what
    /// came under another id.
    pub fn library_merge(&mut self, assets: &[AssetRef]) -> Result<library::MergeReport> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().context("library not available")?;
        let b = Bundle::collect_with_needed_scripts(&lib.db, &lib.root, rustpg_engine::project::TILE_SIZE, "library", assets)?;
        let root = self.project.root.clone();
        let lib_root = lib.root.clone();
        let script = self.project.scripts_dir().join(library::LIBRARY_SCRIPT);
        let script_was = std::fs::read(&script).ok();
        // (The translation files it may add to.)
        let lang_was: Vec<(std::path::PathBuf, Option<Vec<u8>>)> = b.lang.keys().map(|code| root.join("lang").join(format!("{code}.ron"))).map(|p| (p.clone(), std::fs::read(&p).ok())).collect();
        let report = b.merge_into(&mut self.project.db, &root)?;
        // Undone, the files it copied go again (and the script file and the translations are as
        // they were): the step's definitions aren't saved, so nothing else names them.
        let mut copied: Vec<(std::path::PathBuf, Option<Vec<u8>>)> = report.files.iter().map(|f| (root.join(f), None)).collect();
        if std::fs::read(&script).ok() != script_was {
            copied.push((script, script_was));
        }
        copied.extend(lang_was.into_iter().filter(|(p, was)| std::fs::read(p).ok() != *was));
        if !copied.is_empty() {
            self.db_hist.record(crate::history::Extra::Copied(Box::new(crate::history::Written { files: copied, docs: Vec::new() })));
        }
        // What came from a pack is remembered as that pack's: whose work it is (the game's
        // credits), and which version it came as (updates).
        let installed = crate::packs::installed_at(&lib_root);
        let mut noted = false;
        for (kind, id) in &report.added {
            let lib_id = report.renamed.iter().find(|(k, _, new)| k == kind && new == id).map_or(id, |(_, old, _)| old);
            let Some(p) = crate::packs::owner_of(&installed, &self.lib.lib.as_ref().expect("checked above").db, &lib_root, &(*kind, lib_id.clone())) else { continue };
            let m = &p.manifest;
            self.meta.assets.entry(crate::meta::Meta::key(*kind, id)).or_default().origin = Some(crate::meta::Origin { pack: m.id.clone(), version: m.version.clone() });
            self.meta.packs.insert(m.id.clone(), crate::meta::PackCredit { title: m.title.clone(), author: m.author.clone(), licence: m.licence.clone(), attribution: m.attribution.clone() });
            noted = true;
        }
        if noted {
            self.save_meta();
        }
        self.defs_dirty = true;
        self.after_scripts_merged();
        self.reload_assets();
        Ok(report)
    }

    /// Character `id` takes the look of the library's character `lib_id`: its model, pieces and
    /// colours, and what it wears and holds; the models, pieces and items they need come into
    /// the project (under other ids when the project has different ones of theirs). One step.
    pub fn look_from_library(&mut self, id: &str, lib_id: &str) -> Result<String, String> {
        use rustpg_engine::refactor::RefKind;
        let pos = self.project.db.characters.iter().position(|c| c.id == id).ok_or_else(|| format!("there is no character \"{id}\""))?;
        self.lib.ensure_loaded();
        let Some(theirs) = self.lib.lib.as_ref().and_then(|l| l.db.character(lib_id)).cloned() else {
            return Err(match &self.lib.error {
                Some(e) => format!("the asset library can't be read: {e}"),
                None => format!("the asset library has no character \"{lib_id}\""),
            });
        };
        let mut a = theirs.appearance.clone();
        let mut eq = theirs.equipment.clone();
        let mut need: Vec<AssetRef> = Vec::new();
        if !a.model.is_empty() {
            need.push((RefKind::Model, a.model.clone()));
        }
        need.extend(a.parts.values().filter(|p| *p != rustpg_engine::defs::NO_PART && !p.is_empty()).map(|p| (RefKind::Model, p.clone())));
        need.extend(rustpg_engine::defs::EquipSlot::ALL.iter().filter_map(|s| eq.item(*s)).map(|i| (RefKind::Item, i.to_string())));
        let lib_db = &self.lib.lib.as_ref().expect("read above").db;
        need.retain(|n| library::exists(lib_db, n));
        let report = self.library_merge(&need).map_err(|e| format!("{e:#}"))?;
        let renamed = |kind: RefKind, old: &str| report.renamed.iter().find(|(k, o, _)| *k == kind && o == old).map(|r| r.2.clone());
        if let Some(m) = renamed(RefKind::Model, &a.model) {
            a.model = m;
        }
        for p in a.parts.values_mut() {
            if let Some(m) = renamed(RefKind::Model, p) {
                *p = m;
            }
        }
        for slot in rustpg_engine::defs::EquipSlot::ALL {
            if let Some(new) = eq.item(slot).and_then(|i| renamed(RefKind::Item, i)) {
                crate::looks::wear(&mut eq, slot, Some(&new));
            }
        }
        let c = &self.project.db.characters[pos];
        let name = if c.name.is_empty() { c.id.clone() } else { c.name.clone() };
        let other = if theirs.name.is_empty() { lib_id.to_string() } else { theirs.name.clone() };
        let c = &mut self.project.db.characters[pos];
        (c.appearance, c.equipment) = (a, eq);
        self.begin(&format!("Change the look of {name}"));
        self.refresh_refs();
        self.stale = true;
        Ok(format!("{name} looks like the library's {other} now ({} came into the project)", crate::words::count_of(report.added.len(), "thing")))
    }

    /// Gives a project that was just made what a game starts with, from the asset library
    /// (what of [`BASICS`] the library has): ground to paint with, a hero who is the player's
    /// character, a few props and items; its first map gets grass. `name`: what the game is
    /// called. Everything is saved. Returns what was done, in words.
    pub fn start_with_basics(&mut self, name: &str) -> Result<String, String> {
        if !name.trim().is_empty() {
            self.project.config.name = name.trim().to_string();
            self.defs_dirty = true;
        }
        self.lib.ensure_loaded();
        let mut said = Vec::new();
        let want: Vec<AssetRef> = match &self.lib.lib {
            Some(lib) => BASICS.iter().map(|(k, id)| (*k, id.to_string())).filter(|a| rustpg_content::library::exists(&lib.db, a)).collect(),
            None => Vec::new(),
        };
        if want.is_empty() {
            said.push("the asset library has none of the basics: the project starts empty".to_string());
        } else {
            let before: std::collections::BTreeSet<AssetRef> = library::all_assets(&self.project.db).into_iter().collect();
            self.library_to_project(&want).map_err(|e| format!("{e:#}"))?;
            // What came is the new game's own: noted, so the clean-up never offers it on leaving.
            for (kind, id) in library::all_assets(&self.project.db).into_iter().filter(|a| !before.contains(a)) {
                self.meta.assets.entry(crate::meta::Meta::key(kind, &id)).or_default().basics = true;
            }
            self.save_meta();
            said.push(format!("{} from the asset library", crate::words::count_of(want.len(), "thing")));
            let db = &self.project.db;
            let has = |id: &str| db.model(id).is_some();
            let (male, female) = (if has("hero") { "hero" } else { "" }, if has("heroine") { "heroine" } else { "" });
            let hero = db.character("hero").is_some();
            let class = db.class(HERO_CLASS).cloned();
            if let (Some(class), Some(hero)) = (class, self.project.db.characters.iter_mut().find(|c| c.id == "hero")) {
                classed(hero, &class);
            }
            let db = &self.project.db;
            let c = &mut self.project.config;
            c.srd = !rustpg_engine::srd::rules::srd_content(db).is_empty();
            if hero {
                c.player = "hero".into();
                said.push("the hero is the player's character".into());
            }
            c.creation.body_male = male.into();
            c.creation.body_female = female.into();
            // Its first map: grass, when that came along and nothing is painted yet.
            let start = self.project.config.start_map.clone();
            if self.project.db.material("grass").is_some() && self.maps.contains(&start) {
                self.open_map(&start);
                if let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == start && d.map.materials.is_empty()) {
                    if let Some(v) = doc.map.material_value("grass") {
                        doc.map.ground.fill(v);
                        doc.mark_changed();
                        said.push(format!("grass on the map {start}"));
                    }
                }
            }
        }
        self.defs_dirty = true;
        self.save_all()?;
        Ok(said.join(", "))
    }

    /// Gives a project that was just made ([`crate::files::create_project`]) what the home
    /// screen's *A new game* asked for: its name, the basics ([`Workspace::start_with_basics`]),
    /// its first map's size, whether players make their own character and the hero's sex (a
    /// female hero is the heroine's figure, as the 0.35 wizard made her). Everything is saved.
    /// Returns what was done, in words.
    pub fn set_up_new_game(&mut self, game: &NewGame) -> Result<String, String> {
        use rustpg_engine::project::SexChoice;
        let (w, h) = game.map;
        if !(NewGame::MAP_MIN..=rustpg_engine::map::MAX_MAP_SIZE).contains(&w) || !(NewGame::MAP_MIN..=rustpg_engine::map::MAX_MAP_SIZE).contains(&h) {
            return Err(format!("the first map is {}..{} tiles each way", NewGame::MAP_MIN, rustpg_engine::map::MAX_MAP_SIZE));
        }
        let mut said = Vec::new();
        // The first map's size before the basics paint it: the spawn point stays in its middle.
        let start = self.project.config.start_map.clone();
        if self.maps.contains(&start) {
            self.open_map(&start);
            let spawn = self.project.config.start_spawn.clone();
            if let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == start && (d.map.width, d.map.height) != (w, h)) {
                doc.map.resize(w, h);
                for z in doc.map.zones.iter_mut().filter(|z| z.kind == rustpg_engine::map::ZoneKind::Spawn && (z.name == spawn || spawn.is_empty())) {
                    (z.x, z.y) = (w / 2, h / 2);
                }
                doc.mark_changed();
                said.push(format!("the map {start} {w} x {h} tiles"));
            }
        }
        if game.basics {
            let basics = self.start_with_basics(&game.name)?;
            said.insert(0, basics);
        } else if !game.name.trim().is_empty() {
            self.project.config.name = game.name.trim().to_string();
        }
        let c = &mut self.project.config;
        c.creation.enabled = game.creator;
        c.creation.sex = game.sex;
        if game.creator {
            said.push("players make their own character".into());
        }
        match game.sex {
            SexChoice::Both if game.creator => said.push("they choose the hero's sex".into()),
            SexChoice::Both => {}
            SexChoice::Male => said.push("the hero is always male".into()),
            SexChoice::Female => {
                said.push("the hero is always female".into());
                // (The player's character looks it: the heroine's figure, when the project has it.)
                let player = c.player.clone();
                let heroine = c.creation.body_female.clone();
                if !heroine.is_empty() && self.project.db.model(&heroine).is_some() {
                    if let Some(hero) = self.project.db.characters.iter_mut().find(|d| d.id == player) {
                        hero.appearance.model = heroine;
                        hero.appearance.colors.clear();
                        hero.appearance.parts.clear();
                        if hero.name == "Hero" {
                            hero.name = "Heroine".into();
                        }
                    }
                }
            }
        }
        self.defs_dirty = true;
        self.save_all()?;
        Ok(said.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
    }

    /// A new definition that starts as an asset of the library: the asset comes into the project
    /// with what it needs (pictures, sounds, models, the script functions its events call) and
    /// the new one is it under the name given: its id is made from the name. With no name the
    /// asset is added as it is. A library asset the project has already stays, and the new one
    /// is a copy of the project's. One step of the history. Returns the new one's id.
    pub fn make_from_library(&mut self, kind: rustpg_engine::refactor::RefKind, lib_id: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        self.lib.ensure_loaded();
        if !self.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, lib_id)) {
            return Err(match &self.lib.error {
                Some(e) => format!("the asset library can't be read: {e}"),
                None => format!("the asset library has no {} \"{lib_id}\"", kind.label().to_lowercase()),
            });
        }
        let had = self.project.db.has(kind, lib_id);
        if had && name.is_empty() {
            return Err(format!("the project has \"{lib_id}\" already: give the new one a name to make a copy of it"));
        }
        self.library_to_project(&[(kind, lib_id.to_string())]).map_err(|e| format!("{e:#}"))?;
        let id = if name.is_empty() {
            lib_id.to_string()
        } else if !had && crate::defs::id_from_name(name) == lib_id {
            // (Called what the library's own is filed under: that one, under the name typed.)
            if let Some(mut value) = self.def_value(kind, lib_id) {
                if let Some(field) = ["name", "title"].into_iter().find(|f| value.get(*f).is_some_and(|v| v.is_string())) {
                    value[field] = serde_json::Value::String(name.to_string());
                    self.set_def_value(kind, lib_id, value)?;
                }
            }
            lib_id.to_string()
        } else {
            let id = self.make_def(kind, name, Some(lib_id))?;
            if !had {
                // (Only the new one was asked for: what it was made from goes again, what it needs stays.)
                self.delete_def(kind, lib_id, true)?;
            }
            id
        };
        self.begin(&format!("New {} from the library: {}", kind.label().to_lowercase(), if name.is_empty() { lib_id } else { name }));
        self.refresh_refs();
        self.stale = true;
        Ok(id)
    }

    /// One asset of the library with what it needs, as a small workspace of its own to look
    /// at: its pictures and its figure are drawn from it as from a project (what *New…* shows
    /// of the library asset picked). Nothing is written. None when the library has no such
    /// asset.
    pub fn library_look(&mut self, kind: rustpg_engine::refactor::RefKind, id: &str) -> Option<Workspace> {
        self.lib.ensure_loaded();
        self.library_look_of(kind, id)
    }

    /// [`Workspace::library_look`] of a library already read (None while it isn't: a list's
    /// pictures wait for it).
    pub fn library_look_of(&self, kind: rustpg_engine::refactor::RefKind, id: &str) -> Option<Workspace> {
        let lib = self.lib.lib.as_ref().filter(|l| l.db.has(kind, id))?;
        let bundle = Bundle::collect(&lib.db, &lib.root, rustpg_engine::project::TILE_SIZE, "", &[(kind, id.to_string())]).ok()?;
        // (Its files are read where they are: the library's folder.)
        let project = Project { root: lib.root.clone(), config: lib.config.clone(), db: bundle.db };
        Some(Workspace::with_project(project, true, self.gpu))
    }

    /// The bundle *Send to library* of `assets` sends: them with what they need and the script
    /// functions those need; without `replace_dependencies`, what they need that the library has
    /// already is left out (the library keeps its own: only the assets named go over the
    /// library's), the second value. Reads the library first.
    fn library_bundle(&mut self, assets: &[AssetRef], drop_script_triggers: bool, replace_dependencies: bool) -> Result<(Bundle, Vec<AssetRef>)> {
        let mut b = Bundle::collect_for_library(&self.project.db, &self.project.root, rustpg_engine::project::TILE_SIZE, &self.project.config.name, assets, drop_script_triggers)?;
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().with_context(|| self.lib.error.clone().unwrap_or_else(|| "library not available".into()))?;
        let kept = if replace_dependencies { Vec::new() } else { b.leave_theirs(&lib.db, assets) };
        Ok((b, kept))
    }

    /// Sends project assets (with their dependencies and the script functions they need) to the
    /// asset library without asking: the AI agent server's `library_send`. `replace` overwrites
    /// the library's version of the assets named it already has (updating a library from the
    /// project its assets come from, e.g. the starter library from the example project) instead
    /// of adding them under new ids; what they need that the library has stays the library's,
    /// unless `replace_dependencies` (then it is replaced, or copied, as they are);
    /// `drop_script_triggers` leaves triggers that run the project's script functions behind.
    pub fn project_to_library(&mut self, assets: &[AssetRef], replace: bool, drop_script_triggers: bool, replace_dependencies: bool) -> Result<String> {
        let (mut b, kept) = self.library_bundle(assets, drop_script_triggers, replace_dependencies)?;
        let lib = self.lib.lib.as_mut().with_context(|| self.lib.error.clone().unwrap_or_else(|| "library not available".into()))?;
        let mut report = if replace {
            let root = lib.root.clone();
            // (A library keeps every language the assets' texts are translated into.)
            b.every_language = true;
            let r = b.replace_into(&mut lib.db, &root)?;
            lib.save_defs()?;
            r
        } else {
            library::add_to_library(lib, b)?
        };
        report.kept_theirs = kept;
        self.lib.tex_dirty = true;
        Ok(format!("Library ({}): {}", lib.root.display(), report.summary()))
    }

    /// What *Send to library* of `assets` meets before anything is sent: of them (what they need
    /// and the library has stays the library's), the assets the library has under the same id
    /// with other content (its definition, or a picture, sound or model it shows). Identical ones
    /// are skipped by any send; these are asked about: replaced by the project's, or added beside
    /// as copies under new ids.
    pub fn library_differing(&mut self, assets: &[AssetRef]) -> Result<Vec<AssetRef>> {
        let (b, _) = self.library_bundle(assets, false, false)?;
        let lib = self.lib.lib.as_ref().with_context(|| self.lib.error.clone().unwrap_or_else(|| "library not available".into()))?;
        Ok(crate::packs::compare(&lib.db, &lib.root, &b).2)
    }

    /// *Send to library* as the window answers it: `replace` puts the project's versions in place
    /// of the library's (what is overwritten is copied beside the library first, as a pack's
    /// install does; not when the library is the repository's starter library, which git keeps),
    /// else what differs comes in as copies under new ids. Returns what was done.
    pub fn send_to_library(&mut self, assets: &[AssetRef], replace: bool) -> Result<String> {
        let mut backup = None;
        if replace && !self.library_differing(assets)?.is_empty() {
            let root = self.lib.lib.as_ref().context("library not available")?.root.clone();
            if !crate::repo_mode::is_starter_source(&root) {
                let (b, _) = self.library_bundle(assets, false, false)?;
                let files = crate::packs::files_differing(&root, &b);
                let names: Vec<&str> = assets.iter().map(|a| a.1.as_str()).collect();
                backup = Some(crate::packs::backup_touched(&root, &files, &[], &format!("sending {} to the library", names.join(", "))).map_err(anyhow::Error::msg)?);
            }
        }
        // (The engine's report says renames with an arrow, which the editor's font lacks.)
        let said = self.project_to_library(assets, replace, false, false)?.replace(" → ", " as ");
        Ok(match backup {
            Some(b) => format!("{said}. Backup of what was replaced: {}", b.display()),
            None => said,
        })
    }

    /// A merge may have appended functions to the project's scripts/library.rhai: an unchanged
    /// open copy of it in the script editor is reloaded.
    pub(crate) fn after_scripts_merged(&mut self) {
        let path = self.project.scripts_dir().join(library::LIBRARY_SCRIPT);
        if self.db.script_file.as_deref() == Some(path.as_path()) && !self.db.script_dirty {
            self.db.script_text = std::fs::read_to_string(&path).unwrap_or_default();
            self.db.script_saved = self.db.script_text.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An asset of the library put on a map (dragged from the Library tab): brought into the
    /// project with what it needs and placed, one step; undone, both are gone. One the project
    /// has is placed as the project's. Its listing says whose it is and its tags.
    #[test]
    fn a_library_asset_dropped_on_a_map_comes_in_and_stands_there_as_one_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-library-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        {
            let mut lib = Workspace::new(dir.join("library"), crate::Gpu::No).unwrap();
            lib.make_def(RefKind::Prop, "Lantern", None).unwrap();
            lib.save_defs().unwrap();
        }
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        ws.history_frame(None);
        let map = ws.project.config.start_map.clone();
        ws.open_map(&map);
        let listed = ws.library_assets();
        assert!(listed.iter().any(|a| a.kind == RefKind::Prop && a.id == "lantern" && a.pack.is_none()), "{listed:?}");
        assert!(placeable(RefKind::Prop) && !placeable(RefKind::Sound));
        let done = ws.timeline.done.len();
        assert!(ws.bring_from_library(RefKind::Prop, "lantern", "Place lantern from the library").unwrap());
        let uid = ws.place_entity(rustpg_engine::entity::EntityKind::Prop, "lantern", gfx::math::vec2(80.0, 80.0)).unwrap();
        ws.history_frame(None);
        let on_map = |ws: &Workspace| ws.doc.as_ref().unwrap().map.entities.iter().any(|e| e.uid == uid);
        assert!(ws.project.db.prop("lantern").is_some() && on_map(&ws));
        let steps = &ws.timeline.done[done..];
        assert_eq!(steps.len(), 2, "{steps:?}");
        assert!(steps[0].label == "Place lantern from the library" && steps[1].joined, "{steps:?}");
        // Undone: the lantern is neither on the map nor in the project.
        ws.undo().unwrap();
        assert!(ws.project.db.prop("lantern").is_none() && !on_map(&ws));
        // One the project has stays the project's: nothing is brought.
        ws.make_def(RefKind::Prop, "Lantern", None).unwrap();
        assert!(!ws.bring_from_library(RefKind::Prop, "lantern", "x").unwrap());
        assert!(ws.bring_from_library(RefKind::Prop, "no_such", "x").is_err());
        // Tags of the creator's own on the library's assets: listed with them.
        ws.library_tag(&[(RefKind::Prop, "lantern".into())], "light", true).unwrap();
        assert!(ws.library_assets().iter().any(|a| a.id == "lantern" && a.tags == ["light"]));
        let d = ws.library_detail(RefKind::Prop, "lantern").unwrap();
        assert!(d.pack.is_none() && d.own_tags == ["light"] && d.in_project);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A small library: spells of levels 1 to 3 (one with an icon on a sheet of its own) for
    /// the filters and *Add N* (the Library tab's test makes the same).
    fn spell_library(dir: &std::path::Path) {
        crate::files::create_project(dir).unwrap();
        let mut lib = Workspace::new(dir.to_path_buf(), crate::Gpu::No).unwrap();
        std::fs::create_dir_all(dir.join("textures")).unwrap();
        std::fs::write(dir.join("textures/runes.png"), rustpg_engine::imageio::Rgba::new(32, 32).encode().unwrap()).unwrap();
        lib.make_def(RefKind::Texture, "Runes", None).unwrap();
        let mut sheet = lib.def_value(RefKind::Texture, "runes").unwrap();
        (sheet["image"], sheet["frame_w"], sheet["frame_h"]) = ("textures/runes.png".into(), 32.into(), 32.into());
        lib.set_def_value(RefKind::Texture, "runes", sheet).unwrap();
        for (name, level, school) in [("Spark", 1, "evocation"), ("Mist", 2, "conjuration"), ("Blaze", 3, "evocation"), ("Ward", 3, "abjuration"), ("Storm", 3, "evocation")] {
            let id = lib.make_def(RefKind::Spell, name, None).unwrap();
            let mut v = lib.def_value(RefKind::Spell, &id).unwrap();
            (v["level"], v["school"]) = (level.into(), school.into());
            if name == "Storm" {
                std::fs::create_dir_all(dir.join("icons/spells")).unwrap();
                std::fs::write(dir.join("icons/spells/storm.png"), rustpg_engine::imageio::Rgba::new(32, 32).encode().unwrap()).unwrap();
                v["icon"] = "icons/spells/storm.png".into();
            }
            lib.set_def_value(RefKind::Spell, &id, v).unwrap();
        }
        lib.save_defs().unwrap();
    }

    /// Spells of level 3 picked by the filter and added as ONE step: the project has exactly
    /// the level 3 spells it lacked (with Storm's icon file); its own Ward stays as it
    /// was; undone in one step.
    #[test]
    fn many_library_assets_are_added_as_one_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-library-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        spell_library(&dir.join("library"));
        crate::files::create_project(&dir.join("game")).unwrap();
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        // The project's own Ward (another one than the library's).
        ws.make_def(RefKind::Spell, "Ward", None).unwrap();
        ws.history_frame(None);
        let before = ws.project.db.clone();
        let list = ws.library_assets();
        let mut q = crate::libfilter::LibQuery::default();
        q.set_kind(Some(RefKind::Spell));
        q.set_facet(&list, "level", "3").unwrap();
        let picked: Vec<AssetRef> = q.rows(&list, &ws.project.db).iter().map(|a| (a.kind, a.id.clone())).collect();
        assert_eq!(picked.len(), 3);
        let done = ws.timeline.done.len();
        let said = ws.library_add_many(&picked).unwrap();
        ws.history_frame(None);
        assert!(said.contains("the project had 1 already"), "{said}");
        let spells: Vec<&str> = ws.project.db.spells.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(spells, ["ward", "blaze", "storm"]);
        assert_eq!(ws.project.db.spell("ward"), before.spell("ward"), "the project's Ward stays as it was");
        assert!(dir.join("game/icons/spells/storm.png").is_file(), "what Storm needs came along: its icon");
        assert_eq!(ws.timeline.done.len(), done + 1);
        assert_eq!(ws.timeline.done.last().unwrap().label, "Add 2 spells from the library");
        // Nothing new: refused, nothing done.
        assert!(ws.library_add_many(&[(RefKind::Spell, "ward".into())]).is_err());
        assert!(ws.library_add_many(&[(RefKind::Spell, "nobody".into())]).is_err());
        // One undo: as before, the icon it copied gone too; redone, back.
        let storm = dir.join("game/icons/spells/storm.png");
        ws.undo().unwrap();
        assert!(ws.project.db == before);
        assert!(!storm.exists(), "the picture the add copied is gone with it");
        ws.redo().unwrap();
        assert!(ws.project.db.spell("storm").is_some() && storm.is_file(), "redone, the picture is back");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Sending an asset sends what it needs along, but over the library's own versions only what
    /// was named: the library's coin stays as it was (not the project's with its story trigger
    /// and script function), a dependency the library lacks still arrives. With
    /// `replace_dependencies` the project's coin replaces the library's too.
    #[test]
    fn a_send_replaces_only_what_was_named() {
        use rustpg_engine::events::{Action, Trigger, TriggerOn};
        let dir = std::env::temp_dir().join(format!("rustpg-library-send-named-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        {
            let mut lib = Workspace::new(dir.join("library"), crate::Gpu::No).unwrap();
            lib.make_def(RefKind::Item, "Coin", None).unwrap();
            lib.save_defs().unwrap();
        }
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        let library_coin = ws.lib.lib.as_ref().unwrap().db.item("coin").unwrap().clone();
        // The project's coin counts coins with a script of the game's; a purse is made of coins.
        ws.make_def(RefKind::Item, "Coin", None).unwrap();
        ws.make_def(RefKind::Item, "Purse", None).unwrap();
        ws.make_def(RefKind::Recipe, "Purse", None).unwrap();
        ws.project.db.items.iter_mut().find(|d| d.id == "coin").unwrap().on_use =
            vec![Trigger { actions: vec![Action::RunScript { function: "count_coins".into() }], ..Trigger::new(TriggerOn::Interact) }];
        let recipe = ws.project.db.recipes.iter_mut().find(|d| d.id == "purse").unwrap();
        (recipe.result, recipe.ingredients) = ("purse".into(), vec![rustpg_engine::inventory::ItemStack { item: "coin".into(), count: 3, spent: 0 }]);
        ws.project.db.reindex();
        std::fs::write(dir.join("game/scripts/main.rhai"), "fn count_coins() { say(\"many\"); }\n").unwrap();
        ws.save_defs().unwrap();
        let recipe: AssetRef = (RefKind::Recipe, "purse".into());
        // The window asks about nothing: the library has the coin, but that one stays its own.
        assert!(ws.library_differing(std::slice::from_ref(&recipe)).unwrap().is_empty());
        let said = ws.project_to_library(std::slice::from_ref(&recipe), true, false, false).unwrap();
        assert!(said.contains("kept as it was there: coin"), "{said}");
        let lib = ws.lib.lib.as_ref().unwrap();
        assert_eq!(lib.db.item("coin"), Some(&library_coin), "the library's coin is untouched");
        assert!(lib.db.item("purse").is_some() && lib.db.recipes.iter().any(|r| r.id == "purse"), "what it lacked arrived");
        let script = std::fs::read_to_string(dir.join("library/scripts").join(library::LIBRARY_SCRIPT)).unwrap_or_default();
        assert!(!script.contains("count_coins"), "{script}");
        // Named itself, or with replace_dependencies, the coin is the project's.
        ws.project_to_library(std::slice::from_ref(&recipe), true, false, true).unwrap();
        let lib = ws.lib.lib.as_ref().unwrap();
        assert_eq!(lib.db.item("coin"), ws.project.db.item("coin"));
        assert!(std::fs::read_to_string(dir.join("library/scripts").join(library::LIBRARY_SCRIPT)).unwrap().contains("fn count_coins"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A library asset brings the translations of its texts into the languages the project has
    /// (one step with it: undone, the translation file is as it was); sent back, the project's
    /// translations go into the library.
    #[test]
    fn translations_come_and_go_with_library_assets() {
        let dir = std::env::temp_dir().join(format!("rustpg-library-lang-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        let file = |pairs: &[(&str, &str)]| rustpg_engine::lang::LangFile { name: "Deutsch".into(), texts: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
        let de = |part: &str| rustpg_engine::lang::load_file(&dir.join(part), "de").map(|f| f.texts).unwrap_or_default();
        {
            let mut lib = Workspace::new(dir.join("library"), crate::Gpu::No).unwrap();
            lib.make_def(RefKind::Prop, "Lantern", None).unwrap();
            lib.save_defs().unwrap();
            rustpg_engine::project::write_ron(&dir.join("library/lang/de.ron"), &file(&[("Lantern", "Laterne"), ("Barrel", "Fass")])).unwrap();
        }
        // The game is in German too, and has a text of its own translated.
        rustpg_engine::project::write_ron(&dir.join("game/lang/de.ron"), &file(&[("Hello", "Hallo")])).unwrap();
        let was = std::fs::read(dir.join("game/lang/de.ron")).unwrap();
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        ws.history_frame(None);
        let said = ws.library_add_many(&[(RefKind::Prop, "lantern".into())]).unwrap();
        ws.history_frame(None);
        assert!(said.contains("translations into de"), "{said}");
        assert_eq!(de("game").get("Lantern").map(String::as_str), Some("Laterne"));
        assert!(!de("game").contains_key("Barrel"), "only the texts of what came");
        ws.undo().unwrap();
        assert_eq!(std::fs::read(dir.join("game/lang/de.ron")).unwrap(), was, "undone, as it was");
        ws.redo().unwrap();
        assert_eq!(de("game").get("Lantern").map(String::as_str), Some("Laterne"));
        // The game's own lantern translation, sent back.
        ws.make_def(RefKind::Prop, "Torch", None).unwrap();
        ws.save_defs().unwrap();
        rustpg_engine::project::write_ron(&dir.join("game/lang/de.ron"), &file(&[("Lantern", "Leuchte"), ("Torch", "Fackel")])).unwrap();
        ws.project_to_library(&[(RefKind::Prop, "lantern".into()), (RefKind::Prop, "torch".into())], true, false, false).unwrap();
        let lib = de("library");
        assert_eq!((lib["Lantern"].as_str(), lib["Torch"].as_str(), lib["Barrel"].as_str()), ("Leuchte", "Fackel", "Fass"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }

    #[test]
    fn a_character_takes_the_look_of_a_library_character_with_what_it_needs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-look-from-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(Project::load(&root.join("assets/starter_library")).unwrap());
        let theirs = ws.lib.lib.as_ref().unwrap().db.character("owlbear").expect("the library has an owlbear").appearance.clone();
        assert!(!ws.project.db.has(RefKind::Model, &theirs.model), "the example hasn't its model");
        let before = ws.project.db.character("guard").unwrap().clone();
        let said = ws.look_from_library("guard", "owlbear").unwrap();
        ws.history_frame(None);
        assert!(said.starts_with("Town Guard looks like the library's Owlbear now"), "{said}");
        let now = ws.project.db.character("guard").unwrap().clone();
        assert_eq!(now.appearance.model, theirs.model);
        assert!(ws.project.db.has(RefKind::Model, &theirs.model));
        assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Change the look of Town Guard"));
        assert!(ws.look_from_library("guard", "nobody_at_all").is_err());
        ws.undo().unwrap();
        assert_eq!(ws.project.db.character("guard").unwrap(), &before);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *A new game* as the home screen asks it: the defaults make what a new game was before
    /// (40 x 30 tiles, no creator, the player choosing the sex); a female hero without the
    /// creator is the heroine's figure on a map of the size asked, its spawn point in the
    /// middle, all read again from its files. The script's words for it.
    #[test]
    fn a_new_game_is_made_as_asked() {
        use rustpg_engine::project::SexChoice;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let starter = Project::load(&root.join("assets/starter_library")).unwrap();
        let base = std::env::temp_dir().join(format!("rustpg-new-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let make = |name: &str, game: &NewGame| {
            let dir = base.join(name);
            crate::files::create_project(&dir).unwrap();
            let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
            ws.lib.lib = Some(Project { root: starter.root.clone(), config: starter.config.clone(), db: starter.db.clone() });
            let said = ws.set_up_new_game(game).unwrap();
            assert!(!ws.is_dirty(), "everything is saved");
            let made = Project::load(&dir).unwrap();
            let map = rustpg_engine::map::io::load(&made.map_path(&made.config.start_map)).unwrap();
            (said, made, map)
        };
        // As before: the defaults.
        let (said, made, map) = make("plain", &NewGame { name: "Plain".into(), ..Default::default() });
        assert_eq!((made.config.name.as_str(), map.width, map.height), ("Plain", 40, 30));
        assert!(!made.config.creation.enabled && made.config.creation.sex == SexChoice::Both, "{said}");
        assert_eq!(made.db.character("hero").unwrap().appearance.model, "hero");
        // The hero is somebody without the creator too: a class, whose choices of level 1 are made.
        let hero = made.db.character("hero").unwrap();
        let class = made.db.class(HERO_CLASS).expect("the class came along");
        let (his, block) = (hero.class.clone().unwrap(), hero.stats.clone().unwrap());
        assert_eq!((his.class.as_str(), hero.level, block.hp, block.ac, block.hit_dice.as_str()), (HERO_CLASS, 1, 11, 12, "1d10+1"));
        for f in class.features.iter().filter(|f| f.level == 1 && f.choice.is_some() && !f.id.contains("mastery")) {
            assert!(his.picks.contains_key(&f.id), "the choice {} of level 1 is open", f.id);
        }
        for feat in his.picks.values().flatten().filter_map(|p| p.strip_prefix("feat:")) {
            assert!(made.db.has(RefKind::Feat, feat), "{feat}");
        }
        assert!(!said.contains("tiles"), "the map kept its size: {said}");
        // Asked otherwise.
        let game = NewGame { name: "Hers".into(), sex: SexChoice::Female, creator: false, map: (64, 48), ..Default::default() };
        let (said, made, map) = make("hers", &game);
        assert!(said.contains("the map start 64 x 48 tiles") && said.contains("always female"), "{said}");
        assert_eq!((map.width, map.height), (64, 48));
        let spawn = map.zones.iter().find(|z| z.name == made.config.start_spawn).expect("the spawn point");
        assert_eq!((spawn.x, spawn.y), (32, 24));
        let grass = map.materials.iter().position(|m| m == "grass").expect("grass") as u8 + 1;
        assert_eq!(map.ground.get(63 * 4, 47 * 4), grass, "grass to the new edge");
        assert_eq!((made.config.creation.enabled, made.config.creation.sex), (false, SexChoice::Female));
        let hero = made.db.character(&made.config.player).unwrap();
        assert_eq!((hero.appearance.model.as_str(), hero.name.as_str()), ("heroine", "Heroine"));
        // The creator on, an empty project: no basics, only the choices.
        let game = NewGame { name: "Own".into(), basics: false, creator: true, map: (20, 20), ..Default::default() };
        let (said, made, map) = make("own", &game);
        assert!(said.contains("players make their own character") && said.contains("choose the hero's sex"), "{said}");
        assert!(made.config.creation.enabled && made.db.characters.is_empty());
        assert_eq!((made.config.name.as_str(), map.width, map.height), ("Own", 20, 20));
        // Too small a map is refused before anything is done.
        let dir = base.join("tiny");
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir, crate::Gpu::No).unwrap();
        assert!(ws.set_up_new_game(&NewGame { map: (4, 40), basics: false, ..Default::default() }).is_err());
        // The script's words.
        let mut g = NewGame::default();
        assert_eq!(g.take_words(&["/tmp/my", "game", "sex:female", "creator:on", "map:60x40"]).unwrap(), ["/tmp/my", "game"]);
        assert_eq!((g.sex, g.creator, g.map, g.basics), (SexChoice::Female, true, (60, 40), true));
        assert_eq!(g.take_words(&["C:/games/x", "basics:off", "sex:ask"]).unwrap(), ["C:/games/x"]);
        assert_eq!((g.sex, g.basics), (SexChoice::Both, false));
        assert!(g.take_words(&["map:big"]).is_err() && g.take_words(&["sex:other"]).is_err() && g.take_words(&["creator:maybe"]).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
