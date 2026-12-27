//! Pack and source tools on the main thread: the installed packs and the sources with what
//! they offer, a pack looked at and installed into the asset library, assets of the project
//! shared as a pack, sources added and removed, an installed pack's assets taken into the
//! project. Over `packs.rs`, as the Library tab's packs and the `packs.*` commands.

use rustpg_content::library::AssetRef;
use rustpg_content::packs::PackManifest;

use crate::packs::{self, Preview, SameId};
use crate::workspace::Workspace;

use super::exec::{text, Reply};
use super::exec_maps::parse_ref_kind;
use super::tools::*;

/// A list of assets in words: `prop chest, item potion`.
fn assets_text(list: &[AssetRef]) -> String {
    if list.is_empty() {
        return "none".into();
    }
    list.iter().map(|(k, id)| format!("{} {id}", k.name())).collect::<Vec<_>>().join(", ")
}

/// What `pack_look` says of a pack: its manifest, what it holds and runs, what installing it does.
fn preview_text(p: &Preview) -> String {
    let m = &p.manifest;
    let mut out = vec![format!("Pack \"{}\" (id {}), version {}", m.title, m.id, m.version)];
    for (label, value) in [("Author", &m.author), ("Licence", &m.licence), ("Credit line", &m.attribution), ("Description", &m.description), ("Needs R(ust)PG", &m.engine)] {
        if !value.is_empty() {
            out.push(format!("{label}: {value}"));
        }
    }
    if !m.tags.is_empty() {
        out.push(format!("Tags: {}", m.tags.join(", ")));
    }
    if !m.needs.is_empty() {
        out.push(format!("Needs the packs: {}", m.needs.iter().map(|n| if n.version.is_empty() { n.id.clone() } else { format!("{} {} or newer", n.id, n.version) }).collect::<Vec<_>>().join(", ")));
    }
    if !p.missing.is_empty() {
        out.push(format!("Missing in the library (install them first): {}", p.missing.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join(", ")));
    }
    out.push(format!("Holds: {}", if p.holds.is_empty() { "nothing".to_string() } else { p.holds.join(", ") }));
    out.push(format!("Runs: {}", if p.code.is_empty() { "nothing (pictures and data only)".to_string() } else { p.code.join(", ") }));
    out.push(format!("New to the library ({}): {}", p.new.len(), assets_text(&p.new)));
    out.push(format!("The same as the library's ({}): {}", p.same.len(), assets_text(&p.same)));
    out.push(format!("Differing from the library's under the same id ({}): {}", p.differing.len(), assets_text(&p.differing)));
    if let Some(v) = &p.installed {
        out.push(format!("Installed already: version {v}"));
    }
    if let Some(u) = &p.update {
        out.push(format!(
            "As an update: adds {} [{}]; updates {} [{}]; changed in the library since ({}, kept unless same = replace) [{}]; no longer in the pack ({}, kept) [{}]",
            u.added.len(),
            assets_text(&u.added),
            u.updated.len(),
            assets_text(&u.updated),
            u.edited.len(),
            assets_text(&u.edited),
            u.retired.len(),
            u.retired.iter().map(|r| format!("{} {}", r.asset.0.name(), r.asset.1)).collect::<Vec<_>>().join(", ")
        ));
    }
    out.join("\n")
}

fn same_of(word: Option<&str>) -> Result<SameId, String> {
    match word.unwrap_or("keep") {
        "keep" | "" => Ok(SameId::Keep),
        "replace" => Ok(SameId::Replace),
        "copy" => Ok(SameId::Copy),
        other => Err(format!("same \"{other}\": keep, replace or copy")),
    }
}

/// The bytes of the pack a tool names (a file, or a source's pack downloaded and checked), and
/// the source it came from ("" = a file).
fn pack_bytes(file: &Option<String>, source: &Option<String>, pack: &Option<String>) -> Result<(Vec<u8>, String), String> {
    match (file.as_deref().filter(|f| !f.trim().is_empty()), source.as_deref().filter(|s| !s.trim().is_empty()), pack.as_deref().filter(|p| !p.trim().is_empty())) {
        (Some(f), None, _) => Ok((std::fs::read(f).map_err(|e| format!("reading {f}: {e}"))?, String::new())),
        (None, Some(source), Some(id)) => {
            let index = packs::read_index(source)?;
            let newest = index.newest();
            let entry = newest.iter().find(|e| e.manifest.id == id).ok_or_else(|| format!("{} offers no pack \"{id}\" this editor can use (pack_list shows what it offers)", index.title))?;
            Ok((packs::download(entry, source)?, source.to_string()))
        }
        (None, Some(_), None) => Err("give the id of a pack the source offers too (pack_list shows them)".into()),
        _ => Err("give either file (a pack file) or source and pack (a pack a source offers)".into()),
    }
}

fn asset_refs(list: &[AssetId]) -> Result<Vec<AssetRef>, String> {
    list.iter().map(|a| Ok((parse_ref_kind(&a.kind)?, a.id.clone()))).collect()
}

impl Workspace {
    pub(crate) fn mcp_pack_list(&mut self, p: PackListParams) -> Result<Reply, String> {
        let installed = self.installed_packs();
        let mut out = Vec::new();
        out.push(format!("Installed in the asset library: {}", installed.len()));
        for i in &installed {
            let m = &i.manifest;
            out.push(format!(
                "- {} (id {}) {}{}: {} assets{}{}",
                m.title,
                m.id,
                m.version,
                if m.author.is_empty() { String::new() } else { format!(" by {}", m.author) },
                i.assets.len(),
                if i.plugins.is_empty() { String::new() } else { format!(", plugins {}", i.plugins.join(" ")) },
                if i.source.is_empty() { " · from a file".to_string() } else { format!(" · from {}", i.source) }
            ));
        }
        let sources = packs::sources();
        let official = packs::official_source();
        out.push(format!("Sources: {}", sources.len()));
        for s in &sources {
            out.push(format!("- {s}{}", if *s == official { " (the official source)" } else { "" }));
            if p.read_sources == Some(false) {
                continue;
            }
            match packs::read_index(s) {
                Err(e) => out.push(format!("  can't be read: {e}")),
                Ok(index) => {
                    let offered = index.newest();
                    out.push(format!("  \"{}\": {} pack(s) this editor can use", index.title, offered.len()));
                    for e in offered {
                        let have = installed.iter().find(|i| i.manifest.id == e.manifest.id).map(|i| i.manifest.version.clone());
                        let state = match have {
                            Some(v) if v == e.manifest.version => "installed".to_string(),
                            Some(v) => format!("installed: {v}, this is newer"),
                            None => "not installed".to_string(),
                        };
                        out.push(format!("  - {} (id {}) {}: {} · {} bytes · {state}", e.manifest.title, e.manifest.id, e.manifest.version, if e.holds.is_empty() { "?".to_string() } else { e.holds.join(", ") }, e.size));
                    }
                }
            }
        }
        text(out.join("\n"))
    }

    pub(crate) fn mcp_pack_look(&mut self, p: PackParams) -> Result<Reply, String> {
        let (bytes, _) = pack_bytes(&p.file, &p.source, &p.pack)?;
        let preview = self.pack_preview(&bytes)?;
        text(preview_text(&preview))
    }

    pub(crate) fn mcp_pack_install(&mut self, p: PackInstallParams) -> Result<Reply, String> {
        let same = same_of(p.same.as_deref())?;
        let (bytes, source) = pack_bytes(&p.file, &p.source, &p.pack)?;
        let said = self.install_pack(&bytes, same, &source)?;
        self.stale = true;
        text(said)
    }

    pub(crate) fn mcp_pack_share(&mut self, p: PackShareParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let assets = asset_refs(&p.assets)?;
        let plugins = p.plugins.clone().unwrap_or_default();
        if assets.is_empty() && plugins.is_empty() {
            return Err("give at least one asset (or plugin) to share".into());
        }
        let mut manifest = PackManifest::new(&p.title);
        if let Some(v) = p.version.as_deref().filter(|v| !v.trim().is_empty()) {
            manifest.version = v.trim().to_string();
        }
        if let Some(id) = p.id.as_deref().filter(|v| !v.trim().is_empty()) {
            manifest.id = id.trim().to_string();
        }
        manifest.author = p.author.clone().unwrap_or_default();
        manifest.licence = p.licence.clone().unwrap_or_default();
        manifest.attribution = p.attribution.clone().unwrap_or_default();
        manifest.description = p.description.clone().unwrap_or_default();
        if let Some(problem) = manifest.problem() {
            return Err(problem);
        }
        let folder = std::path::PathBuf::from(&p.folder);
        let file = self.share_pack(&manifest, &assets, &plugins, Vec::new(), &folder)?;
        let size = std::fs::metadata(&file).map_or(0, |m| m.len());
        text(format!("Shared {} {} (id {}) as {} ({size} bytes), listed in {}. Add the folder as a source (pack_source_add) to install from it.", manifest.title, manifest.version, manifest.id, file.display(), folder.join(rustpg_content::packs::INDEX_FILE).display()))
    }

    pub(crate) fn mcp_pack_source_add(&mut self, p: PackSourceParams) -> Result<Reply, String> {
        let address = p.address.trim().to_string();
        // (Read first: a source that can't be read isn't added.)
        let index = packs::read_index(&address)?;
        let added = packs::add_source(&address)?;
        let offered: Vec<String> = index.newest().iter().map(|e| format!("{} (id {}) {}", e.manifest.title, e.manifest.id, e.manifest.version)).collect();
        text(format!("{} \"{}\" ({address}): offers {}", if added { "Added the source" } else { "The source is on the list already:" }, index.title, if offered.is_empty() { "nothing this editor can use".to_string() } else { offered.join(", ") }))
    }

    pub(crate) fn mcp_pack_source_remove(&mut self, p: PackSourceParams) -> Result<Reply, String> {
        if packs::remove_source(&p.address) {
            text(format!("Took {} off the list of sources (what was installed from it stays)", p.address.trim()))
        } else {
            Err(format!("{} isn't on the list of sources (pack_list shows them)", p.address.trim()))
        }
    }

    pub(crate) fn mcp_pack_to_project(&mut self, p: PackToProjectParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let installed = self.installed_packs();
        let pack = installed.iter().find(|i| i.manifest.id == p.pack).ok_or_else(|| format!("no pack \"{}\" is installed (pack_list shows them)", p.pack))?;
        let holds: Vec<AssetRef> = pack.assets.iter().filter_map(|(k, id)| Some((rustpg_engine::refactor::RefKind::parse(k)?, id.clone()))).collect();
        let assets = match &p.assets {
            Some(list) if !list.is_empty() => {
                let wanted = asset_refs(list)?;
                if let Some(a) = wanted.iter().find(|a| !holds.contains(a)) {
                    return Err(format!("{} didn't bring {} {} (it holds {})", pack.manifest.title, a.0.name(), a.1, assets_text(&holds)));
                }
                wanted
            }
            _ => holds,
        };
        if assets.is_empty() {
            return Err(format!("{} brought no assets", pack.manifest.title));
        }
        let msg = self.library_to_project(&assets).map_err(|e| format!("{e:#}"))?;
        self.mcp_after_write(msg.replace(" Save the definitions to keep them.", ""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::project::Project;
    use rustpg_engine::refactor::RefKind;
    use std::path::PathBuf;

    /// A project with a chest and an apple, an empty library and a home of the settings, all under one scratch folder; no
    /// source on the list (the official one, a web address, is taken off it).
    fn setup(tag: &str) -> (Workspace, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-packtools-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game", "config", "shared"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
        }
        crate::files::config_dir_here(Some(dir.join("config")));
        for part in ["library", "game"] {
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::Prop, "Chest", None).unwrap();
        ws.make_def(RefKind::Item, "Apple", None).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        assert!(packs::remove_source(&packs::official_source()));
        (ws, dir)
    }

    fn said(r: Result<Reply, String>) -> String {
        match r {
            Ok(Reply::Text(t)) => t,
            Ok(_) => panic!("no text"),
            Err(e) => format!("refused: {e}"),
        }
    }

    fn has(text: &str, wanted: &[&str]) {
        for w in wanted {
            assert!(text.contains(w), "\"{w}\" is not in:\n{text}");
        }
    }

    /// Shares the project's chest and apple as version `version` of the pack `t.things`.
    fn share(ws: &mut Workspace, dir: &std::path::Path, version: &str) -> String {
        let asset = |kind: &str, id: &str| AssetId { kind: kind.into(), id: id.into() };
        said(ws.mcp_pack_share(PackShareParams {
            folder: dir.join("shared").to_string_lossy().into_owned(),
            title: "Things".into(),
            id: Some("t.things".into()),
            version: Some(version.into()),
            author: Some("Anna".into()),
            licence: Some("CC0".into()),
            assets: vec![asset("prop", "chest"), asset("item", "apple")],
            ..Default::default()
        }))
    }

    fn list(ws: &mut Workspace) -> String {
        said(ws.mcp_pack_list(PackListParams::default()))
    }

    fn library_chest(ws: &Workspace) -> Option<String> {
        ws.lib.lib.as_ref().unwrap().db.prop("chest").map(|p| p.name.clone())
    }

    #[test]
    fn a_pack_goes_from_a_project_through_a_source_into_the_library() {
        let (mut ws, dir) = setup("way");
        let source = dir.join("shared").to_string_lossy().into_owned();
        assert_eq!(list(&mut ws), "Installed in the asset library: 0\nSources: 0");
        // Not a source before something is shared there; nothing is added then.
        let add = |ws: &mut Workspace| said(ws.mcp_pack_source_add(PackSourceParams { address: format!(" {source} ") }));
        has(&add(&mut ws), &["refused: "]);
        assert!(packs::sources().is_empty());
        has(&share(&mut ws, &dir, "1.0"), &["Shared Things 1.0 (id t.things) as ", ".rpgpack", "index.ron"]);
        has(&add(&mut ws), &["Added the source", "offers Things (id t.things) 1.0"]);
        has(&add(&mut ws), &["The source is on the list already:"]);
        assert_eq!(packs::sources(), std::slice::from_ref(&source));
        has(&list(&mut ws), &["Installed in the asset library: 0", "Sources: 1", "Things (id t.things) 1.0", "· not installed"]);
        // Only the addresses, when asked.
        let short = said(ws.mcp_pack_list(PackListParams { read_sources: Some(false) }));
        assert_eq!(short, format!("Installed in the asset library: 0\nSources: 1\n- {source}"));

        // Looked at: what it holds and would bring; the library is as it was.
        let which = || PackParams { source: Some(source.clone()), pack: Some("t.things".into()), ..Default::default() };
        let look = said(ws.mcp_pack_look(which()));
        has(&look, &["Pack \"Things\" (id t.things), version 1.0", "Author: Anna", "Licence: CC0", "Runs: nothing (pictures and data only)", "prop chest", "item apple", "The same as the library's (0): none"]);
        assert_eq!(library_chest(&ws), None);
        // Installed: the library has both, the list says from where; looked at again it is there.
        let install = |same: Option<&str>| PackInstallParams { source: Some(source.clone()), pack: Some("t.things".into()), same: same.map(Into::into), ..Default::default() };
        has(&said(ws.mcp_pack_install(install(None))), &["Installed Things 1.0"]);
        assert_eq!(library_chest(&ws).as_deref(), Some("Chest"));
        has(&list(&mut ws), &["- Things (id t.things) 1.0 by Anna: 2 assets", &format!("· from {source}"), "· installed"]);
        has(&said(ws.mcp_pack_look(which())), &["Installed already: version 1.0", "New to the library (0): none"]);

        // The chest changes and is shared again: the newer one is offered, updates the library's and is the installed one then.
        ws.project.db.props.iter_mut().find(|p| p.id == "chest").unwrap().name = "Old chest".into();
        share(&mut ws, &dir, "1.1");
        has(&list(&mut ws), &["installed: 1.0, this is newer"]);
        has(&said(ws.mcp_pack_look(which())), &["version 1.1", "As an update: adds 0 [none]; updates 1 [prop chest]"]);
        has(&said(ws.mcp_pack_install(install(Some("replace")))), &["Things", "1.1"]);
        assert_eq!(library_chest(&ws).as_deref(), Some("Old chest"));
        has(&list(&mut ws), &["- Things (id t.things) 1.1 by Anna"]);

        // Off the list of sources; what was installed stays.
        let remove = |ws: &mut Workspace| said(ws.mcp_pack_source_remove(PackSourceParams { address: source.clone() }));
        has(&remove(&mut ws), &["off the list of sources"]);
        has(&remove(&mut ws), &["refused: ", "isn't on the list of sources"]);
        has(&list(&mut ws), &["Installed in the asset library: 1", "Sources: 0"]);
        crate::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_installed_packs_assets_come_into_the_project_and_wrong_words_are_refused() {
        let (mut ws, dir) = setup("into");
        share(&mut ws, &dir, "1.0");
        let file = std::fs::read_dir(dir.join("shared")).unwrap().flatten().map(|f| f.path()).find(|f| f.extension().is_some_and(|e| e == "rpgpack")).unwrap();
        let file = Some(file.to_string_lossy().into_owned());
        // From its file. An unknown word for the same ids is refused before anything is written.
        has(&said(ws.mcp_pack_install(PackInstallParams { file: file.clone(), same: Some("merge".into()), ..Default::default() })), &["refused: same \"merge\": keep, replace or copy"]);
        assert_eq!(library_chest(&ws), None);
        said(ws.mcp_pack_install(PackInstallParams { file: file.clone(), ..Default::default() }));
        has(&list(&mut ws), &["· from a file"]);
        // The project loses both and takes one back, then the rest.
        ws.project.db.props.retain(|p| p.id != "chest");
        ws.project.db.items.retain(|i| i.id != "apple");
        let take = |ws: &mut Workspace, pack: &str, assets: Option<(&str, &str)>| said(ws.mcp_pack_to_project(PackToProjectParams { pack: pack.into(), assets: assets.map(|(k, id)| vec![AssetId { kind: k.into(), id: id.into() }]) }));
        let have = |ws: &Workspace| (ws.project.db.prop("chest").is_some(), ws.project.db.item("apple").is_some());
        has(&take(&mut ws, "t.nothing", None), &["refused: no pack \"t.nothing\" is installed"]);
        has(&take(&mut ws, "t.things", Some(("item", "pear"))), &["refused: Things didn't bring item pear", "prop chest"]);
        assert_eq!(have(&ws), (false, false));
        has(&take(&mut ws, "t.things", Some(("item", "apple"))), &["apple"]);
        assert_eq!(have(&ws), (false, true));
        take(&mut ws, "t.things", None);
        assert_eq!(have(&ws), (true, true));

        // What names no pack, or two, or one that isn't offered; nothing to share; an id that is none.
        for (p, why) in [
            (PackParams::default(), "give either file (a pack file) or source and pack"),
            (PackParams { file: file.clone(), source: Some("x".into()), pack: None }, "give either file"),
            (PackParams { source: Some(dir.join("shared").to_string_lossy().into_owned()), ..Default::default() }, "give the id of a pack the source offers too"),
            (PackParams { source: Some(dir.join("shared").to_string_lossy().into_owned()), pack: Some("t.none".into()), ..Default::default() }, "offers no pack \"t.none\""),
            (PackParams { file: Some(dir.join("none.rpgpack").to_string_lossy().into_owned()), ..Default::default() }, "reading "),
        ] {
            has(&said(ws.mcp_pack_look(p)), &["refused: ", why]);
        }
        let empty = PackShareParams { folder: dir.join("shared").to_string_lossy().into_owned(), title: "None".into(), ..Default::default() };
        has(&said(ws.mcp_pack_share(empty)), &["refused: give at least one asset"]);
        crate::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
