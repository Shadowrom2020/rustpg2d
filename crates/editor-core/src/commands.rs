//! The commands of the editor: everything that can be done by name. The menus, the command
//! palette, shortcuts, the editor script and tests all run commands from this one list
//! ([`COMMANDS`]) through [`Workspace::run`], so a thing behaves the same wherever it is asked
//! for. What a command changes becomes one entry of the history under the command's title.
//!
//! (Agent tools are a list of their own, `mcp/tools.rs`: they describe themselves to a model
//! and take structured parameters. They change the project through the same workspace.)

use rustpg2d_engine::refactor::RefKind;

use crate::workspace::Workspace;

/// One command.
pub struct Command {
    /// `group.name`, typed in scripts and shown in the palette.
    pub id: &'static str,
    /// What the menus and the history call it.
    pub title: &'static str,
    /// The default shortcut ("Ctrl+S"; "" = none).
    pub keys: &'static str,
    /// The words it takes, by name (a trailing `…` takes the rest of the line).
    pub params: &'static [&'static str],
    /// One sentence on what it does.
    pub help: &'static str,
    /// Does it change the project (and so get a history entry of its own title)?
    pub changes: bool,
    run: fn(&mut Workspace, &[String]) -> Result<String, String>,
}

fn kind_named(name: &str) -> Result<RefKind, String> {
    let n = name.trim().to_lowercase();
    RefKind::ALL.iter().copied().find(|k| k.name() == n || k.name().replace(' ', "_") == n).ok_or_else(|| format!("\"{name}\" is not a kind (item, prop, character, map…)"))
}

fn arg<'a>(args: &'a [String], k: usize, what: &str) -> Result<&'a str, String> {
    args.get(k).map(String::as_str).filter(|a| !a.is_empty()).ok_or_else(|| format!("which {what}?"))
}

/// The definition or map the first two words name.
fn asset(ws: &Workspace, a: &[String]) -> Result<(RefKind, String), String> {
    need_project(ws)?;
    let kind = kind_named(arg(a, 0, "kind")?)?;
    let id = arg(a, 1, "id")?;
    let there = if kind == RefKind::Map { ws.maps.iter().any(|m| m == id) } else { ws.project.db.has(kind, id) };
    if there {
        Ok((kind, id.to_string()))
    } else {
        Err(format!("there is no {} \"{id}\"", kind.name()))
    }
}

/// `keep` (the default), `replace` or `copy`: what happens to assets of the same id.
fn same_id(word: Option<&String>) -> Result<crate::packs::SameId, String> {
    match word.map(String::as_str) {
        None | Some("") | Some("keep") => Ok(crate::packs::SameId::Keep),
        Some("replace") => Ok(crate::packs::SameId::Replace),
        Some("copy") => Ok(crate::packs::SameId::Copy),
        Some(other) => Err(format!("{other}: keep, replace or copy")),
    }
}

fn need_project(ws: &Workspace) -> Result<(), String> {
    if ws.project_open {
        Ok(())
    } else {
        Err("no project is open".into())
    }
}

/// What a command the window does says without one.
const WINDOW_ONLY: &str = "only the editor's window does this";

/// Every command, in the order menus show their groups.
pub const COMMANDS: &[Command] = &[
    Command {
        id: "file.save_all",
        title: "Save all",
        keys: "Ctrl+S",
        params: &[],
        help: "Writes every changed map, the definitions and the project settings.",
        changes: false,
        run: |ws, _| {
            need_project(ws)?;
            let was = ws.is_dirty();
            ws.save_all();
            Ok(if ws.is_dirty() { ws.status.0.clone() } else if was { "Saved".into() } else { "Nothing to save".into() })
        },
    },
    Command {
        id: "file.close_project",
        title: "Close project",
        keys: "",
        params: &[],
        help: "Writes the project file and goes back to the start.",
        changes: false,
        run: |ws, _| {
            need_project(ws)?;
            if ws.is_dirty() {
                return Err("there are unsaved changes: save first (file.save_all)".into());
            }
            ws.close_project();
            Ok("Closed the project".into())
        },
    },
    Command {
        id: "edit.undo",
        title: "Undo",
        keys: "Ctrl+Z",
        params: &[],
        help: "Takes back the latest change, wherever it was made.",
        changes: false,
        run: |ws, _| ws.undo().ok_or_else(|| "nothing to undo".into()),
    },
    Command {
        id: "edit.redo",
        title: "Redo",
        keys: "Ctrl+Y",
        params: &[],
        help: "Makes the latest undone change again.",
        changes: false,
        run: |ws, _| ws.redo().ok_or_else(|| "nothing to redo".into()),
    },
    Command {
        id: "edit.rename",
        title: "Rename",
        keys: "",
        params: &["kind", "old id", "new id"],
        help: "Renames a definition or a map, with every reference in definitions, maps and scripts following.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            ws.try_rename_id(kind, arg(a, 1, "id")?, arg(a, 2, "new id")?)
        },
    },
    Command {
        id: "edit.preferences",
        title: "Preferences",
        keys: "Ctrl+Comma",
        params: &[],
        help: "The editor's own settings: the theme, the size of everything, the shortcuts, the layout.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    // (What only the window can do: listed here for its menus, the palette and its shortcuts,
    // done by the window, `Shell::run`. Without a window they say so.)
    Command {
        id: "view.back",
        title: "Back",
        keys: "Alt+Left",
        params: &[],
        help: "Goes back to the document looked at before, as a browser does (the mouse's back button too).",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.forward",
        title: "Forward",
        keys: "Alt+Right",
        params: &[],
        help: "Goes forward again to the document left by going back.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.reset_layout",
        title: "Reset layout",
        keys: "",
        params: &[],
        help: "Puts the Project browser, the documents and the Problems and History panel back where they were at first (the open documents stay).",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.commands",
        title: "Command palette",
        keys: "Ctrl+Shift+P",
        params: &[],
        help: "Do anything by its name: type a few letters of a command.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.zoom_in",
        title: "Larger",
        keys: "Ctrl+Plus",
        params: &[],
        help: "Draws everything in the editor a step larger (kept in the editor's settings).",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.zoom_out",
        title: "Smaller",
        keys: "Ctrl+Minus",
        params: &[],
        help: "Draws everything in the editor a step smaller.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "view.zoom_reset",
        title: "Normal size",
        keys: "Ctrl+0",
        params: &[],
        help: "Draws everything in the editor at its normal size (100 %).",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "defs.new",
        title: "New definition",
        keys: "Ctrl+N",
        params: &["kind", "id"],
        help: "Adds a definition of a kind with the values a new one starts with.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            let id = arg(a, 1, "id")?;
            ws.new_def(kind, id)?;
            Ok(format!("New {} \"{id}\"", kind.name()))
        },
    },
    Command {
        id: "defs.make",
        title: "New from a name",
        keys: "",
        params: &["kind", "name"],
        help: "Makes a new definition from its name (the id is made from it). A first word from:ID after the kind starts it as a copy of that definition, library:ID as that asset of the library (with what it needs; without a name the asset is added as it is), file:PATH from a file (a .glb or .png as a prop, a .png as a sheet, an .ogg or .wav as a sound; the path without spaces).",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            let from = a.get(1).and_then(|w| w.strip_prefix("from:"));
            let library = a.get(1).and_then(|w| w.strip_prefix("library:"));
            let file = a.get(1).and_then(|w| w.strip_prefix("file:"));
            let name = a[(1 + (from.is_some() || library.is_some() || file.is_some()) as usize).min(a.len())..].join(" ");
            let id = match (library, file) {
                (Some(asset), _) => ws.make_from_library(kind, asset, &name)?,
                (_, Some(file)) => ws.make_from_file(kind, std::path::Path::new(file), &name)?,
                _ => ws.make_def(kind, &name, from)?,
            };
            Ok(format!("Made {} \"{id}\"", kind.name()))
        },
    },
    Command {
        id: "packs.share",
        title: "Share as a pack",
        keys: "",
        params: &["folder", "title", "version", "kind:id…"],
        help: "Writes assets of the project (each with what it needs) as a pack file into the folder and lists it in the index.ron there: the folder is a source others can add. The title in one word (use _ for spaces); further words author:NAME licence:NAME plugin:ID.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let out = std::path::PathBuf::from(arg(a, 0, "folder")?);
            let mut manifest = rustpg2d_engine::packs::PackManifest::new(&arg(a, 1, "title")?.replace('_', " "));
            manifest.version = arg(a, 2, "version")?.to_string();
            let (mut assets, mut plugins) = (Vec::new(), Vec::new());
            for w in &a[3.min(a.len())..] {
                match w.split_once(':') {
                    Some(("author", v)) => manifest.author = v.replace('_', " "),
                    Some(("licence", v)) => manifest.licence = v.replace('_', " "),
                    Some(("plugin", v)) => plugins.push(v.to_string()),
                    Some((kind, id)) => assets.push((kind_named(kind)?, id.to_string())),
                    None => return Err(format!("{w}: kind:id, author:NAME, licence:NAME or plugin:ID")),
                }
            }
            let file = ws.share_pack(&manifest, &assets, &plugins, Vec::new(), &out)?;
            Ok(format!("Shared as {}", file.display()))
        },
    },
    Command {
        id: "packs.look",
        title: "Look at a pack file",
        keys: "",
        params: &["file"],
        help: "Says what a pack file (or an asset package, plugin or starter library file of 0.35) is and what installing it would do: what is new, the same or different in the asset library, what in it runs, what it needs.",
        changes: false,
        run: |ws, a| {
            let file = arg(a, 0, "file")?;
            let bytes = std::fs::read(file).map_err(|e| format!("reading {file}: {e}"))?;
            Ok(ws.pack_preview(&bytes)?.line())
        },
    },
    Command {
        id: "packs.install",
        title: "Install a pack file",
        keys: "",
        params: &["file", "keep|replace|copy"],
        help: "Installs a pack file into the asset library. What the library has under the same id with other content is kept (the default), replaced, or the pack's comes in as a copy under a new id.",
        changes: false,
        run: |ws, a| {
            let file = arg(a, 0, "file")?;
            let bytes = std::fs::read(file).map_err(|e| format!("reading {file}: {e}"))?;
            ws.install_pack(&bytes, same_id(a.get(1))?, "")
        },
    },
    Command {
        id: "packs.source",
        title: "Look at a source of packs",
        keys: "",
        params: &["address"],
        help: "Lists what a source offers: a web address of an index.ron, or a folder with one. The newest version of each pack this editor can use, and whether it is installed.",
        changes: false,
        run: |ws, a| {
            let address = arg(a, 0, "address")?;
            let index = crate::packs::read_index(address)?;
            let installed = ws.installed_packs();
            let lines: Vec<String> = index
                .newest()
                .iter()
                .map(|e| {
                    let have = installed.iter().find(|p| p.manifest.id == e.manifest.id).map(|p| p.manifest.version.clone());
                    let state = match have {
                        Some(v) if v == e.manifest.version => "installed".to_string(),
                        Some(v) => format!("installed: {v}"),
                        None => "not installed".to_string(),
                    };
                    format!("{} {} ({}): {} · {} bytes · {state}", e.manifest.title, e.manifest.version, e.manifest.id, e.holds.join(", "), e.size)
                })
                .collect();
            Ok(format!("{}: {}\n{}", index.title, crate::words::count_of(lines.len(), "pack"), lines.join("\n")))
        },
    },
    Command {
        id: "packs.get",
        title: "Install a pack from a source",
        keys: "",
        params: &["address", "pack id", "keep|replace|copy"],
        help: "Downloads the newest version of a pack from a source, checks it against the size and SHA-256 the source's index names (anything else is refused) and installs it into the asset library.",
        changes: false,
        run: |ws, a| {
            let (address, id) = (arg(a, 0, "address")?, arg(a, 1, "pack id")?);
            let index = crate::packs::read_index(address)?;
            let newest = index.newest();
            let entry = newest.iter().find(|e| e.manifest.id == id).ok_or_else(|| format!("{} offers no pack \"{id}\" this editor can use", index.title))?;
            let bytes = crate::packs::download(entry, address)?;
            ws.install_pack(&bytes, same_id(a.get(2))?, address)
        },
    },
    Command {
        id: "packs.list",
        title: "List the installed packs",
        keys: "",
        params: &[],
        help: "The packs installed in the asset library, with their versions and where they came from.",
        changes: false,
        run: |ws, _| {
            let list = ws.installed_packs();
            if list.is_empty() {
                return Ok("No packs are installed".into());
            }
            Ok(list.iter().map(|p| format!("{} {} ({}): {}{}{}", p.manifest.title, p.manifest.version, p.manifest.id, crate::words::count_of(p.assets.len(), "asset"), if p.plugins.is_empty() { String::new() } else { format!(", plugins {}", p.plugins.join(" ")) }, if p.source.is_empty() { String::new() } else { format!(" · from {}", p.source) })).collect::<Vec<_>>().join("\n"))
        },
    },
    Command {
        id: "defs.duplicate",
        title: "Duplicate definition",
        keys: "",
        params: &["kind", "id", "new id"],
        help: "Adds a copy of a definition under a new id.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            let (id, new) = (arg(a, 1, "id")?, arg(a, 2, "new id")?);
            ws.duplicate_def(kind, id, new)?;
            Ok(format!("Copied {} \"{id}\" as \"{new}\"", kind.name()))
        },
    },
    Command {
        id: "defs.delete",
        title: "Delete definition",
        keys: "",
        params: &["kind", "id", "force"],
        help: "Removes a definition; one that is still used only with the word force.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            let id = arg(a, 1, "id")?;
            ws.delete_def(kind, id, a.get(2).is_some_and(|f| f == "force"))?;
            Ok(format!("Deleted {} \"{id}\"", kind.name()))
        },
    },
    Command {
        id: "meta.tag",
        title: "Tag",
        keys: "",
        params: &["kind", "id", "tag"],
        help: "Gives a definition or map a tag of your own (a tag it has already: nothing changes).",
        changes: true,
        run: |ws, a| {
            let (kind, id) = asset(ws, a)?;
            let tag = crate::meta::tidy_tag(&a[2.min(a.len())..].join(" "));
            if tag.is_empty() {
                return Err("which tag?".into());
            }
            ws.meta_edit(kind, &id, |m| m.tags.push(tag.clone()));
            Ok(format!("{} \"{id}\" has the tag \"{tag}\"", kind.name()))
        },
    },
    Command {
        id: "meta.untag",
        title: "Remove tag",
        keys: "",
        params: &["kind", "id", "tag"],
        help: "Takes a tag from a definition or map.",
        changes: true,
        run: |ws, a| {
            let (kind, id) = asset(ws, a)?;
            let tag = crate::meta::tidy_tag(&a[2.min(a.len())..].join(" "));
            if !ws.meta_edit(kind, &id, |m| m.tags.retain(|t| !t.eq_ignore_ascii_case(&tag))) {
                return Err(format!("{} \"{id}\" has no tag \"{tag}\"", kind.name()));
            }
            Ok(format!("{} \"{id}\" lost the tag \"{tag}\"", kind.name()))
        },
    },
    Command {
        id: "meta.folder",
        title: "Move to folder",
        keys: "",
        params: &["kind", "id", "folder"],
        help: "Puts a definition or map into a folder of your own (Village/People); no folder: out of its folder.",
        changes: true,
        run: |ws, a| {
            let (kind, id) = asset(ws, a)?;
            let folder = crate::meta::tidy_folder(&a[2.min(a.len())..].join(" "));
            ws.meta_edit(kind, &id, |m| m.folder = folder.clone());
            Ok(if folder.is_empty() { format!("{} \"{id}\" is in no folder", kind.name()) } else { format!("{} \"{id}\" is in {folder}", kind.name()) })
        },
    },
    Command {
        id: "meta.favorite",
        title: "Favourite",
        keys: "",
        params: &["kind", "id", "on|off"],
        help: "Marks a definition or map as a favourite (the browser lists them first), or not (off).",
        changes: true,
        run: |ws, a| {
            let (kind, id) = asset(ws, a)?;
            let on = a.get(2).is_none_or(|w| w != "off");
            ws.meta_edit(kind, &id, |m| m.favorite = on);
            Ok(format!("{} \"{id}\" is {} favourite", kind.name(), if on { "a" } else { "no" }))
        },
    },
    Command {
        id: "meta.notes",
        title: "Notes",
        keys: "",
        params: &["kind", "id", "text"],
        help: "Your notes on a definition or map (no text: none).",
        changes: true,
        run: |ws, a| {
            let (kind, id) = asset(ws, a)?;
            let notes = a[2.min(a.len())..].join(" ");
            ws.meta_edit(kind, &id, |m| m.notes = notes.clone());
            Ok(format!("Notes of {} \"{id}\": {}", kind.name(), if notes.is_empty() { "none" } else { &notes }))
        },
    },
    Command {
        id: "map.open",
        title: "Open map",
        keys: "",
        params: &["map"],
        help: "Makes a map the one being worked on; the others stay open with their changes.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let name = arg(a, 0, "map")?;
            if !ws.maps.iter().any(|m| m == name) {
                return Err(format!("\"{name}\" is not a map"));
            }
            ws.open_map(name);
            match &ws.doc {
                Some(d) if d.map.name == name => Ok(format!("Opened {name}")),
                _ => Err(ws.status.0.clone()),
            }
        },
    },
    Command {
        id: "map.new",
        title: "New map",
        keys: "",
        params: &["name", "width", "height", "ground"],
        help: "Makes a map (40 x 30 tiles unless a size is given), its ground filled with a material when one is named, and opens it.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let name = arg(a, 0, "name")?;
            let size = |k: usize, usual: u32| a.get(k).map_or(Ok(usual), |t| t.parse::<u32>().map_err(|_| format!("{t} isn't a number of tiles")));
            ws.create_map(name, size(1, 40)?, size(2, 30)?, a.get(3).map(String::as_str))
        },
    },
    Command {
        id: "map.resize",
        title: "Resize the map",
        keys: "",
        params: &["width", "height"],
        help: "Makes the map being worked on that many tiles wide and high: its top left stays, what lies beyond the new edges goes.",
        changes: true,
        run: |ws, a| {
            let size = |k: usize, what: &str| arg(a, k, what)?.parse::<u32>().map_err(|_| format!("{} isn't a number of tiles", a[k]));
            ws.resize_map(size(0, "width")?, size(1, "height")?)
        },
    },
    Command {
        id: "map.graph",
        title: "Events graph",
        keys: "",
        params: &[],
        help: "The map's events as a graph: who has events, the script functions they run, the events they raise, the flags and variables they set, the maps they lead to (in the window: a tab).",
        changes: false,
        run: |ws, _| {
            let map = ws.doc.as_ref().map(|d| d.map.name.clone()).ok_or("no map is open")?;
            let g = ws.events_graph(&map, false, None)?;
            Ok(g.dump().join("\n"))
        },
    },
    Command {
        id: "map.close",
        title: "Close map",
        keys: "",
        params: &["map"],
        help: "Closes an open map (its unsaved changes are refused: save first).",
        changes: false,
        run: |ws, a| {
            let name = arg(a, 0, "map")?.to_string();
            if ws.open_maps().iter().any(|d| d.map.name == name && d.is_dirty()) {
                return Err(format!("{name} has unsaved changes: save first (file.save_all)"));
            }
            if ws.close_map(&name) {
                Ok(format!("Closed {name}"))
            } else {
                Err(format!("{name} is not open"))
            }
        },
    },
    Command {
        id: "find.search",
        title: "Go to anything",
        keys: "Ctrl+P",
        params: &["text…"],
        help: "Finds maps, definitions, script functions, characters, zones and dialog lines.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let hits = ws.search(&a.join(" "));
            let mut out = crate::words::count_of(hits.len(), "hit");
            for h in hits.iter().take(12) {
                out += &format!("\n{} {} ({})", h.what.name(), h.label, h.detail);
            }
            Ok(out)
        },
    },
    Command {
        id: "settings.find",
        title: "Find a setting",
        keys: "",
        params: &["text…"],
        help: "Finds the game's settings, on every page, by their name, their help or the group they are in.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let hits = ws.find_setting(&a.join(" "));
            let mut out = crate::words::count_of(hits.len(), "setting");
            for h in hits.iter().take(12) {
                out += &format!("\n{} ({}) {}", h.label, h.place(), h.pointer);
            }
            Ok(out)
        },
    },
    Command {
        id: "find.usages",
        title: "Find usages",
        keys: "",
        params: &["kind", "id"],
        help: "Lists every place an id is used: placed things, triggers, other definitions, scripts.",
        changes: false,
        run: |ws, a| {
            need_project(ws)?;
            let kind = kind_named(arg(a, 0, "kind")?)?;
            let id = arg(a, 1, "id")?;
            let list = ws.find_usages(kind, id);
            let mut out = format!("{} of {} \"{id}\"", crate::words::count_of(list.len(), "usage"), kind.name());
            for u in list.iter().take(20) {
                out += &format!("\n{}: {}", u.target.describe(), u.label);
            }
            ws.usages.of = Some((kind, id.to_string()));
            ws.usages.list = list;
            Ok(out)
        },
    },
    Command {
        id: "check.problems",
        title: "Check the project",
        keys: "",
        params: &[],
        help: "Looks for everything broken: unknown ids, missing files, script errors, missing translations.",
        changes: false,
        run: |ws, _| {
            need_project(ws)?;
            ws.refresh_problems();
            let (e, w) = ws.problems.counts();
            let mut out = format!("{}, {}", crate::words::count_of(e, "error"), crate::words::count_of(w, "warning"));
            for p in ws.problems.list.iter().take(20) {
                out += &format!("\n{}", p.line());
            }
            Ok(out)
        },
    },
    Command {
        id: "assets.reload",
        title: "Reload art and scripts",
        keys: "",
        params: &[],
        help: "Reads the project's pictures, models and scripts again from its files.",
        changes: false,
        run: |ws, _| {
            need_project(ws)?;
            ws.reload_assets();
            ws.refresh_refs();
            Ok("Reloaded".into())
        },
    },
    Command {
        id: "assets.cleanup",
        title: "Clean up unused files",
        keys: "",
        params: &[],
        help: "Lists the pictures, models, sounds, ground and fonts nothing in the game names, and files no definition names (in the window: to tick and delete, with a copy kept).",
        changes: false,
        run: |ws, _| {
            let c = ws.cleanup_find()?;
            let entries = c.entries();
            if entries.is_empty() {
                return Ok("Nothing is unused".into());
            }
            let bytes: u64 = entries.iter().map(|e| e.bytes).sum();
            Ok(format!("{} unused ({}): {}", entries.len(), crate::cleanup::size(bytes), entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>().join(", ")))
        },
    },
    Command {
        id: "agent.start",
        title: "Start the agent server",
        keys: "",
        params: &["port"],
        help: "Lets AI agents read and build this project through the Model Context Protocol.",
        changes: false,
        run: |ws, a| {
            let port = a.first().and_then(|p| p.parse().ok()).unwrap_or(ws.mcp.port);
            ws.mcp.start(port).map(|addr| format!("The agent server listens on http://{addr}/mcp"))
        },
    },
    Command {
        id: "agent.stop",
        title: "Stop the agent server",
        keys: "",
        params: &[],
        help: "Closes the agent server's port.",
        changes: false,
        run: |ws, _| {
            ws.mcp.stop();
            Ok("The agent server is off".into())
        },
    },
    Command {
        id: "play.title",
        title: "Play from the title screen",
        keys: "F5",
        params: &[],
        help: "The game as players get it, in the Play tab (everything is saved first).",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "play.here",
        title: "Play on this map",
        keys: "F6",
        params: &[],
        help: "The game on the map in front, where its view looks; without a map in front, on the start map.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
    Command {
        id: "help.topic",
        title: "Help for what is in front",
        keys: "F1",
        params: &[],
        help: "The manual at the part about the tab in front; with the pointer on a field's label, about that field.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
    },
];

/// The command with this id.
pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

impl Workspace {
    /// Runs a command by its id. Its answer (or what kept it from running) is also the status
    /// line; what it changed is one history entry under its title.
    pub fn run(&mut self, id: &str, args: &[String]) -> Result<String, String> {
        let Some(cmd) = find(id) else { return Err(format!("there is no command \"{id}\"")) };
        self.history_frame(None);
        if cmd.changes {
            self.begin(cmd.title);
        }
        let result = (cmd.run)(self, args);
        self.history_frame(None);
        match &result {
            Ok(msg) => self.status = (crate::project_file::creator_words(msg.lines().next().unwrap_or_default()), crate::now()),
            Err(e) => self.status = (crate::project_file::creator_words(&format!("{}: {e}", cmd.title)), crate::now()),
        }
        result
    }

    /// Runs a line as scripts and the palette write it: the command's id, then its words.
    pub fn run_line(&mut self, line: &str) -> Result<String, String> {
        let mut words = line.split_whitespace().map(str::to_string);
        let Some(id) = words.next() else { return Err("an empty line".into()) };
        let args: Vec<String> = words.collect();
        self.run(&id, &args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_well_formed() {
        let mut seen = std::collections::BTreeSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.id), "{} twice", c.id);
            assert!(c.id.split_once('.').is_some_and(|(g, n)| !g.is_empty() && !n.is_empty()) && c.id.chars().all(|ch| ch.is_ascii_lowercase() || ch == '.' || ch == '_'), "{}", c.id);
            assert!(!c.title.is_empty() && c.help.ends_with('.'), "{}", c.id);
        }
        let keys: Vec<&str> = COMMANDS.iter().map(|c| c.keys).filter(|k| !k.is_empty()).collect();
        assert_eq!(keys.len(), keys.iter().collect::<std::collections::BTreeSet<_>>().len(), "a shortcut is taken twice");
    }

    #[test]
    fn kinds_parse_by_name() {
        assert_eq!(kind_named("item").unwrap(), RefKind::Item);
        assert_eq!(kind_named("Map").unwrap(), RefKind::Map);
        assert!(kind_named("thing").is_err());
    }
}
