//! Pack and source tools on the main thread: the installed packs and the sources with what
//! they offer, a pack looked at and installed into the asset library, assets of the project
//! shared as a pack, sources added and removed, an installed pack's assets taken into the
//! project. Over `packs.rs`, as the Library tab's packs and the `packs.*` commands.

use rustpg2d_engine::library::AssetRef;
use rustpg2d_engine::packs::PackManifest;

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
    for (label, value) in [("Author", &m.author), ("Licence", &m.licence), ("Credit line", &m.attribution), ("Description", &m.description), ("Needs R(ust)PG2D", &m.engine)] {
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
    if m.legacy {
        out.push("A file of 0.35, read as a pack (its manifest is made up from what the file says).".into());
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
        text(format!("Shared {} {} (id {}) as {} ({size} bytes), listed in {}. Add the folder as a source (pack_source_add) to install from it.", manifest.title, manifest.version, manifest.id, file.display(), folder.join(rustpg2d_engine::packs::INDEX_FILE).display()))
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
        let holds: Vec<AssetRef> = pack.assets.iter().filter_map(|(k, id)| Some((rustpg2d_engine::refactor::RefKind::parse(k)?, id.clone()))).collect();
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
