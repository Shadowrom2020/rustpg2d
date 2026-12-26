//! The commands of the editor: everything that can be done by name. The menus, the command
//! palette, shortcuts, the editor script and tests all run commands from this one list
//! ([`COMMANDS`]) through [`Workspace::run`], so a thing behaves the same wherever it is asked
//! for. What a command changes becomes one entry of the history under the command's title.
//!
//! (Agent tools are a list of their own, `mcp/tools.rs`: they describe themselves to a model
//! and take structured parameters. They change the project through the same workspace.)

use rustpg_engine::refactor::RefKind;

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

pub(crate) fn kind_named(name: &str) -> Result<RefKind, String> {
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
            ws.save_all()?;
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
        id: "view.log",
        title: "Log",
        keys: "",
        params: &[],
        help: "What the commands of this window did and said this session, newest first (the Log tab beside Problems and History).",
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
        help: "Makes a new definition from its name (the id is made from it). A first word from:ID after the kind starts it as a copy of that definition, library:ID as that asset of the library (with what it needs; without a name the asset is added as it is), file:PATH from a file (a .glb or .png as a prop, a .png as a sheet, an .ogg or .wav as a sound; a path with spaces in double quotes: file:\"/my games/oak tree.png\").",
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
            let mut manifest = rustpg_content::packs::PackManifest::new(&arg(a, 1, "title")?.replace('_', " "));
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
        help: "Says what a pack file is and what installing it would do: what is new, the same or different in the asset library, what in it runs, what it needs.",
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
            // (The step says which one it was: its name is asked for while it is there.)
            let step = ws.def_step_name(kind, id, Some("deleted"));
            ws.delete_def(kind, id, a.get(2).is_some_and(|f| f == "force"))?;
            ws.begin(&step);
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
            ws.unname();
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
            ws.unname();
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
            ws.unname();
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
            ws.unname();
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
            ws.unname();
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
        help: "Makes the map being worked on that many tiles wide and high: its top left stays, what lies beyond the new edges goes. On a structure's map (its tab) the structure gets the size (1..64 tiles).",
        changes: true,
        run: |ws, a| {
            let size = |k: usize, what: &str| arg(a, k, what)?.parse::<u32>().map_err(|_| format!("{} isn't a number of tiles", a[k]));
            ws.resize_map(size(0, "width")?, size(1, "height")?)
        },
    },
    Command {
        id: "map.delete_map",
        title: "Delete map",
        keys: "",
        params: &["map", "force"],
        help: "Deletes a whole map (a copy is kept in editor/backup; Undo brings it back). Not the start map; one that other maps, definitions, scripts or the settings name only with the word force.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            let name = arg(a, 0, "map")?;
            ws.delete_map(name, a.get(1).is_some_and(|f| f == "force"))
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
        id: "check.models",
        title: "Check every 3D model",
        keys: "",
        params: &[],
        help: "Reads every 3D model's and item model's files once and says which don't load (the editor loads a model when it is first shown, so a broken one is otherwise found where it shows). Each is let go of at once.",
        changes: false,
        run: |ws, _| {
            need_project(ws)?;
            Ok(ws.check_models())
        },
    },
    Command {
        id: "assets.library",
        title: "Asset library",
        keys: "Ctrl+L",
        params: &[],
        help: "The Library tab: ready-made characters, props, items, spells, sounds and more, filtered by what each kind is about (a spell's level, a monster's challenge rating), many ticked at once and added with what they need as one step. A kind after it shows that kind's: assets.library spell.",
        changes: false,
        run: |_, _| Err(WINDOW_ONLY.into()),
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
        id: "assets.render_prop",
        title: "Render a prop's picture from its model",
        keys: "",
        params: &["prop"],
        help: "Draws the picture of a prop shown as a 3D model from its model (its first state, facing south) into its picture file (icons/props/ID.png), which the cards, pickers and the library then show (without a prop: every such prop). Without one the editor shows the model itself.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            ws.render_prop_pictures(a.first().map(String::as_str).filter(|p| !p.is_empty()))
        },
    },
    Command {
        id: "assets.render_icons",
        title: "Render items' icons from their models",
        keys: "",
        params: &["item…"],
        help: "Draws the inventory icons of the items named from their 3D models, each into its own icon file (icons/items/ID.png, 32 x 32), and makes them their icons: weapons point up-right, flat things show their face, the rest stands seen from a little above.",
        changes: true,
        run: |ws, a| {
            need_project(ws)?;
            if a.is_empty() {
                return Err("name the items whose icons to render".into());
            }
            ws.render_item_icons(a)
        },
    },
    Command {
        id: "assets.compact_models",
        title: "Store model files tightly",
        keys: "",
        params: &[],
        help: "Makes the project's 3D model files smaller without changing how anything looks: animation keys the keys round them give again are left out and rotations kept as 16-bit numbers, and a texture several model files carry alike goes into one picture under models/textures that their models share. Rewrites the files at once: undo doesn't bring them back.",
        changes: true,
        run: |ws, _| {
            need_project(ws)?;
            ws.compact_models()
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
    // The map view's operations (its tools, the Outliner, the Inspector): `mapcmds.rs`.
    Command {
        id: "map.place",
        title: "Place",
        keys: "",
        params: &["kind", "id", "x", "y"],
        help: "Places a character, prop, item or structure on a tile as the Place tool does: a prop that does nothing by itself goes down as scenery, a structure with its middle there. Fractions of tiles (3.25) or pixels (200px) put a thing there to the pixel. What is placed is selected.",
        changes: true,
        run: crate::mapcmds::place,
    },
    Command {
        id: "map.scenery",
        title: "Place scenery",
        keys: "",
        params: &["prop", "x", "y", "flat|sorted|above"],
        help: "Puts a prop down as scenery on a tile (on its own grid when it has one), in a layer when one is named. Fractions of tiles (3.25) or pixels (200px) put it there to the pixel.",
        changes: true,
        run: crate::mapcmds::scenery,
    },
    Command {
        id: "map.row",
        title: "Place a row",
        keys: "",
        params: &["prop", "x1", "y1", "x2", "y2", "flat|sorted|above"],
        help: "A row of a prop as scenery from one tile to another along its grid (walls, fences).",
        changes: true,
        run: crate::mapcmds::row,
    },
    Command {
        id: "map.along",
        title: "Place along a line",
        keys: "",
        params: &["kind", "id", "x1", "y1", "x2", "y2", "more points, spacing", "turn DEG", "scenery|thing"],
        help: "Props along a line from point to point (cliff pieces, fences, hedges), each turned so its long side follows the line: points as Place reads them (tiles; fractions; 200px), more points for corners, an odd number left over the spacing (tiles or px; else each piece's own length, the long side of its hitbox), turn DEG more, scenery or thing to choose what Place would. The pieces are spread evenly from point to point, at most the spacing apart. One step; at most 500 pieces.",
        changes: true,
        run: crate::mapcmds::along,
    },
    Command {
        id: "map.scatter",
        title: "Scatter",
        keys: "",
        params: &["scatter set", "x", "y", "radius", "seed"],
        help: "A dab of a scatter set around a tile, the radius in tiles (a seed number gives another pattern).",
        changes: true,
        run: crate::mapcmds::scatter,
    },
    Command {
        id: "map.paint",
        title: "Paint ground",
        keys: "",
        params: &["material|erase", "x", "y", "size", "square"],
        help: "A dab of the Terrain tool's brush on a tile: its radius in tiles (1 unless given), round or square; erase takes the ground away.",
        changes: true,
        run: crate::mapcmds::paint,
    },
    Command {
        id: "map.paint_line",
        title: "Paint a line of ground",
        keys: "",
        params: &["material|erase", "x1", "y1", "x2", "y2", "width"],
        help: "A straight line of ground from one tile to another, the width in tiles (a road, a stream).",
        changes: true,
        run: crate::mapcmds::paint_line,
    },
    Command {
        id: "map.paint_rect",
        title: "Paint a rectangle of ground",
        keys: "",
        params: &["material|erase", "x", "y", "width", "height"],
        help: "Fills a rectangle of tiles with a material (a floor, a field), or takes its ground away.",
        changes: true,
        run: crate::mapcmds::paint_rect,
    },
    Command {
        id: "map.circle",
        title: "Paint a circle of ground",
        keys: "",
        params: &["material|erase", "x", "y", "radius", "ring", "width"],
        help: "A round lake, clearing or plaza around a tile (the middle of the tile; 9.5 lies between two), the radius in tiles; ring WIDTH paints only a band that many tiles wide along its edge (a path round a pond).",
        changes: true,
        run: crate::mapcmds::circle,
    },
    Command {
        id: "map.ellipse",
        title: "Paint an ellipse of ground",
        keys: "",
        params: &["material|erase", "x", "y", "half width", "half height", "ring", "width"],
        help: "A long lake or an oval clearing around a tile, as far to each side and up and down as given in tiles; ring WIDTH paints only a band along its edge.",
        changes: true,
        run: crate::mapcmds::paint_ellipse,
    },
    Command {
        id: "map.smooth",
        title: "Smooth the ground's edges",
        keys: "",
        params: &["x", "y", "radius"],
        help: "Rounds the painted edges around a tile, the radius in tiles (1 unless given): stair-steps and corners become curves, lone cells go.",
        changes: true,
        run: crate::mapcmds::smooth,
    },
    Command {
        id: "map.fill",
        title: "Fill ground",
        keys: "",
        params: &["material|erase", "x", "y"],
        help: "Fills the connected area of one material (or of no ground) around a tile.",
        changes: true,
        run: crate::mapcmds::fill,
    },
    Command {
        id: "map.water_way",
        title: "Set the water's way",
        keys: "",
        params: &["x", "y", "degrees|north…|still|auto"],
        help: "The way the body of water at a tile runs: toward a compass bearing (0 north, 90 east, 180 south, 270 west, or north, south-east…), still (a pond: only the wind moves it), or auto (its own way again: still when closed, else toward where it leaves the map).",
        changes: true,
        run: crate::mapcmds::water_way,
    },
    Command {
        id: "map.collision",
        title: "Paint collision",
        keys: "",
        params: &["solid|walkable|auto", "x", "y", "width", "height"],
        help: "Blocks tiles, opens them, or gives them back to the ground and scenery (auto): one tile, or a rectangle.",
        changes: true,
        run: crate::mapcmds::collision,
    },
    Command {
        id: "map.zone",
        title: "Add a zone",
        keys: "",
        params: &["kind", "x", "y", "width", "height", "round"],
        help: "Adds a zone of a kind (Spawn, Trigger, Transition, Spawner…) over a rectangle of tiles, with the values a new one starts with, or with round the circle or ellipse that fits in it; it is selected.",
        changes: true,
        run: crate::mapcmds::zone,
    },
    Command {
        id: "map.delete",
        title: "Delete",
        keys: "",
        params: &["thing…"],
        help: "Deletes placed things, scenery and zones (a region X,Y+WxH: everything in it, its ground too). Without words: what is selected.",
        changes: true,
        run: crate::mapcmds::delete,
    },
    Command {
        id: "map.duplicate",
        title: "Duplicate",
        keys: "",
        params: &["thing…"],
        help: "Copies placed things, scenery and zones a tile to the east of themselves.",
        changes: true,
        run: crate::mapcmds::duplicate,
    },
    Command {
        id: "map.move",
        title: "Move",
        keys: "",
        params: &["dx", "dy", "thing…"],
        help: "Moves placed things, scenery and zones by tiles (east and south; negative: west and north). Fractions of tiles (0.25) or pixels (6px) move things and scenery to the pixel; zones go by whole tiles.",
        changes: true,
        run: crate::mapcmds::move_by,
    },
    Command {
        id: "map.turn",
        title: "Turn",
        keys: "",
        params: &["degrees", "thing…"],
        help: "Turns placed props and scenery a quarter further (those with a 3D model or pictures of four sides), characters to their next side. With degrees first (15, -30): that much further; props that keep to the quarters (doors, seats, beds, wall pieces) take only 90, 180 or 270.",
        changes: true,
        run: crate::mapcmds::turn,
    },
    Command {
        id: "map.angle",
        title: "Turn to an angle",
        keys: "",
        params: &["degrees", "thing…"],
        help: "Turns placed props and scenery to an angle in all (0: facing south, 90: west, 180: north, 270: east). Props that turn freely take any angle; others only quarter turns.",
        changes: true,
        run: crate::mapcmds::angle,
    },
    Command {
        id: "map.put",
        title: "Put at",
        keys: "",
        params: &["x", "y", "thing"],
        help: "Puts a placed thing or scenery with its feet at a place: tiles (the middle of the tile, snapped as it wants), fractions of tiles (3.25) or pixels (200px) to the pixel.",
        changes: true,
        run: crate::mapcmds::put,
    },
    Command {
        id: "map.align",
        title: "Put in a line",
        keys: "",
        params: &["row|column", "thing…"],
        help: "Puts things in a row (the same distance from the north edge) or a column with the first of them.",
        changes: true,
        run: crate::mapcmds::align,
    },
    Command {
        id: "map.replace",
        title: "Replace with",
        keys: "",
        params: &["kind", "id", "thing…"],
        help: "Things of a kind become another definition of that kind, each where it stands and otherwise as it is.",
        changes: true,
        run: crate::mapcmds::replace,
    },
    Command {
        id: "map.interactive",
        title: "Make interactive",
        keys: "",
        params: &["thing"],
        help: "Scenery becomes a thing of the map (a number, a name to give, events, states), on the same spot.",
        changes: true,
        run: crate::mapcmds::interactive,
    },
    Command {
        id: "map.make_scenery",
        title: "Make scenery",
        keys: "",
        params: &["thing"],
        help: "A placed prop with nothing of its own becomes scenery on the same spot.",
        changes: true,
        run: crate::mapcmds::make_scenery,
    },
    Command {
        id: "map.copy",
        title: "Copy",
        keys: "",
        params: &["thing…"],
        help: "Copies things (a region X,Y+WxH: with its ground) for map.paste on this map or another.",
        changes: false,
        run: crate::mapcmds::copy,
    },
    Command {
        id: "map.cut",
        title: "Cut",
        keys: "",
        params: &["thing…"],
        help: "Copies things for map.paste and deletes them.",
        changes: true,
        run: crate::mapcmds::cut,
    },
    Command {
        id: "map.paste",
        title: "Paste",
        keys: "",
        params: &["x", "y"],
        help: "Puts what was copied down with its north-west tile on a tile: new numbers, names free on this map.",
        changes: true,
        run: crate::mapcmds::paste,
    },
    Command {
        id: "map.waypoint",
        title: "Add a waypoint",
        keys: "",
        params: &["character", "x", "y"],
        help: "Adds a waypoint on a tile to a placed character's patrol route (its first one starts the route).",
        changes: true,
        run: crate::mapcmds::waypoint,
    },
    Command {
        id: "map.waypoint_remove",
        title: "Take a waypoint away",
        keys: "",
        params: &["character"],
        help: "Takes the last waypoint of a placed character's patrol route away.",
        changes: true,
        run: crate::mapcmds::waypoint_remove,
    },
    Command {
        id: "map.stop",
        title: "Add a stop",
        keys: "",
        params: &["character", "x", "y", "prop"],
        help: "Adds a stop to a placed character's daily schedule on a tile, an hour after its latest (a placed prop with a use spot named after it: the stop is at that prop).",
        changes: true,
        run: crate::mapcmds::stop,
    },
    Command {
        id: "map.stop_remove",
        title: "Take a stop away",
        keys: "",
        params: &["character"],
        help: "Takes the last stop of a placed character's daily schedule away.",
        changes: true,
        run: crate::mapcmds::stop_remove,
    },
    Command {
        id: "map.spot",
        title: "Move a waypoint or stop",
        keys: "",
        params: &["character", "waypoint|stop", "number", "x", "y"],
        help: "Moves a waypoint or a stop of a placed character's day (1 = the first) to a tile.",
        changes: true,
        run: crate::mapcmds::spot,
    },
    Command {
        id: "map.set",
        title: "Change a thing",
        keys: "",
        params: &["thing", "/place", "value…"],
        help: "Changes a field of a placed thing or a zone as the Inspector does: /name, /facing, /w, /triggers/0… and the value as JSON (else the words as text).",
        changes: true,
        run: crate::mapcmds::set,
    },
    Command {
        id: "map.settings",
        title: "Change the map's settings",
        keys: "",
        params: &["/place", "value…"],
        help: "Changes a setting of the map being worked on as the Inspector does: /music, /lighting, /weather… and the value as JSON (else the words as text).",
        changes: true,
        run: crate::mapcmds::settings,
    },
    Command {
        id: "map.link",
        title: "Link two maps",
        keys: "",
        params: &["map", "zone", "other map", "zone there"],
        help: "Makes two transition zones of two maps lead to each other.",
        changes: true,
        run: crate::mapcmds::link,
    },
    Command {
        id: "map.save_structure",
        title: "Save as structure",
        keys: "",
        params: &["x", "y", "width", "height", "name…"],
        help: "Makes a structure of a rectangle of tiles: what stands there and its ground (the word noground leaves the ground out).",
        changes: true,
        run: crate::mapcmds::save_structure,
    },
    Command {
        id: "map.walls",
        title: "Build walls",
        keys: "",
        params: &["wall", "x", "y", "x", "y…", "door DOOR"],
        help: "Builds a wall of a wall prop through wall points (corners for thin walls, tiles for thick ones), as one step; door DOOR puts that door into its middle piece (a wall between two rooms with its door).",
        changes: true,
        run: crate::mapcmds::walls,
    },
    Command {
        id: "map.room",
        title: "Build a room",
        keys: "",
        params: &["x", "y", "width", "height", "wall|-", "floor|-", "all", "roof LOOK", "round", "door DOOR|none", "window WINDOW"],
        help: "A room on a rectangle of tiles: its floor, walls on its back sides (all: on all four, with a doorway in the south: door DOOR puts that door in it, door none closes it; window WINDOW hangs that window on the north and west walls where they face outside), a roof in a building's look; round: the floor painted in the ellipse inside the rectangle and a round room standing on it, a ring of the wall's look with a doorway to the south (no roof).",
        changes: true,
        run: crate::mapcmds::room,
    },
    Command {
        id: "map.level",
        title: "Add a level to the building",
        keys: "",
        params: &["x", "y", "up|down", "name", "window WINDOW", "wall WALL", "floor FLOOR"],
        help: "A floor above (up) or a cellar below (down) the building of this interior: a new map of its size with one room on the outline of this map's rooms (this map's walls and the floor under the stair, or wall WALL and floor FLOOR), joined by a stair at the tile (a room's floor) and a portal on each side. The new map's file is written at once.",
        changes: true,
        run: crate::mapcmds::level,
    },
    Command {
        id: "map.house",
        title: "Build a house",
        keys: "",
        params: &["x", "y", "width", "height", "look|-", "storeys", "round", "cone|dome|flat"],
        help: "A house on a rectangle of tiles in the look of a building prop (- the first), with a door and windows; touching another it becomes its wing. round: a round house (a tower) in the ellipse inside the rectangle, its roof a cone unless dome or flat is said, its door to the south, never a wing.",
        changes: true,
        run: crate::mapcmds::house,
    },
    Command {
        id: "map.roof",
        title: "Build a roof",
        keys: "",
        params: &["x", "y", "width", "height", "look|-", "gable|hip|shed|flat"],
        help: "A roof alone over a rectangle of tiles, in a building's look.",
        changes: true,
        run: crate::mapcmds::roof,
    },
    Command {
        id: "map.opening",
        title: "Put a door or window in",
        keys: "",
        params: &["x", "y", "door|window|gap", "piece"],
        help: "Puts a door, a window or a gap into the wall or house a Build tool click at that point (tiles, fractions allowed) shows.",
        changes: true,
        run: crate::mapcmds::opening,
    },
    Command {
        id: "map.take_opening",
        title: "Take a door or window away",
        keys: "",
        params: &["x", "y", "wall"],
        help: "Takes away the door or window a click at that point shows (a wall prop comes back in a door's place when named).",
        changes: true,
        run: crate::mapcmds::take_opening,
    },
    Command {
        id: "map.take_wall",
        title: "Take a wall piece away",
        keys: "",
        params: &["x", "y"],
        help: "Takes away the wall piece a Build tool click at that point (tiles, fractions allowed) shows.",
        changes: true,
        run: crate::mapcmds::take_wall,
    },
    Command {
        id: "map.hide",
        title: "Hide in the editor",
        keys: "",
        params: &["thing…"],
        help: "Hides things in the editor's view of the map (the Outliner's eye; kept in the project's editor data, no step of the history).",
        changes: false,
        run: |ws, a| crate::mapcmds::mark(ws, a, false, true),
    },
    Command {
        id: "map.show",
        title: "Show in the editor",
        keys: "",
        params: &["thing…"],
        help: "Shows hidden things in the editor's view again.",
        changes: false,
        run: |ws, a| crate::mapcmds::mark(ws, a, false, false),
    },
    Command {
        id: "map.lock",
        title: "Lock in the editor",
        keys: "",
        params: &["thing…"],
        help: "Locks things in the editor's view: clicks on the map pass through them (no step of the history).",
        changes: false,
        run: |ws, a| crate::mapcmds::mark(ws, a, true, true),
    },
    Command {
        id: "map.unlock",
        title: "Unlock in the editor",
        keys: "",
        params: &["thing…"],
        help: "Unlocks things in the editor's view.",
        changes: false,
        run: |ws, a| crate::mapcmds::mark(ws, a, true, false),
    },
    Command {
        id: "map.open_structure",
        title: "Open a structure",
        keys: "",
        params: &["structure"],
        help: "Opens a structure as a map of its own to work on (its tiles start at 1, 1).",
        changes: false,
        run: crate::mapcmds::structure_open,
    },
    Command {
        id: "map.resize_structure",
        title: "Resize a structure",
        keys: "",
        params: &["structure", "width", "height"],
        help: "Gives a structure another size in tiles: what lies beyond the new edges goes, new tiles are empty.",
        changes: true,
        run: crate::mapcmds::structure_resize,
    },
    // A world map's document (its places and routes on the picture): `worldedit.rs`. Points are
    // the world map's own; a route's points are counted from 1.
    Command {
        id: "world.place_add",
        title: "Add a place",
        keys: "",
        params: &["world map", "x", "y", "name…"],
        help: "Adds a place at a point of a world map's picture, known from the start; its id comes from its name.",
        changes: true,
        run: crate::worldedit::place_add,
    },
    Command {
        id: "world.place_move",
        title: "Move a place",
        keys: "",
        params: &["world map", "place", "x", "y"],
        help: "Moves a place of a world map to another point of its picture.",
        changes: true,
        run: crate::worldedit::place_move,
    },
    Command {
        id: "world.place_remove",
        title: "Remove a place",
        keys: "",
        params: &["world map", "place"],
        help: "Removes a place of a world map with the routes that start or end there.",
        changes: true,
        run: crate::worldedit::place_remove,
    },
    Command {
        id: "world.place_rename",
        title: "Change a place's id",
        keys: "",
        params: &["world map", "place", "new id"],
        help: "Gives a place of a world map another id, its routes following; refused while a map, a definition or a script names it.",
        changes: true,
        run: crate::worldedit::place_rename,
    },
    Command {
        id: "world.route_add",
        title: "Draw a route",
        keys: "",
        params: &["world map", "from", "to", "x,y…"],
        help: "Draws a route between two places of a world map through the points given (none: a straight line), a road of 4 hours.",
        changes: true,
        run: crate::worldedit::route_add,
    },
    Command {
        id: "world.route_remove",
        title: "Remove a route",
        keys: "",
        params: &["world map", "route"],
        help: "Removes a route of a world map (and it from the passage the places sell).",
        changes: true,
        run: crate::worldedit::route_remove,
    },
    Command {
        id: "world.route_rename",
        title: "Change a route's id",
        keys: "",
        params: &["world map", "route", "new id"],
        help: "Gives a route of a world map another id, the passages sold on it following.",
        changes: true,
        run: crate::worldedit::route_rename,
    },
    Command {
        id: "world.point_add",
        title: "Add a point to a route",
        keys: "",
        params: &["world map", "route", "x", "y", "before point"],
        help: "Adds a point a route bends through: before the point named (from 1), else into the stretch of its line nearest to it.",
        changes: true,
        run: crate::worldedit::point_add,
    },
    Command {
        id: "world.point_move",
        title: "Move a route's point",
        keys: "",
        params: &["world map", "route", "point", "x", "y"],
        help: "Moves a point of a route (counted from 1) to another point of the picture.",
        changes: true,
        run: crate::worldedit::point_move,
    },
    Command {
        id: "world.point_remove",
        title: "Remove a route's point",
        keys: "",
        params: &["world map", "route", "point"],
        help: "Removes a point of a route (counted from 1): its line goes straight there.",
        changes: true,
        run: crate::worldedit::point_remove,
    },
    Command {
        id: "world.set",
        title: "Set a field of a place or route",
        keys: "",
        params: &["world map", "place:ID|route:ID", "/field", "value…"],
        help: "Sets one field of a place or a route of a world map (/name, /known, /map, /time, /vehicles…): JSON, else the words as text.",
        changes: true,
        run: crate::worldedit::set,
    },
];

/// The command with this id.
pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// A command's line as words: split at spaces, except inside double quotes, which are left out
/// (`file:"/my games/oak tree.png" Oak` = `file:/my games/oak tree.png`, `Oak`; `""` = an empty
/// word). A quote that isn't closed runs to the end of the line.
pub fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut word, mut quoted, mut any) = (String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(word);
    }
    out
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

    /// Runs a line as scripts and the palette write it: the command's id, then its words
    /// ([`words`]: a word with spaces in double quotes).
    pub fn run_line(&mut self, line: &str) -> Result<String, String> {
        let mut words = words(line).into_iter();
        let Some(id) = words.next() else { return Err("an empty line".into()) };
        let args: Vec<String> = words.collect();
        self.run(&id, &args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_with_spaces_is_written_in_double_quotes() {
        assert_eq!(words("defs.make prop file:\"/my games/oak tree.png\" Old oak"), ["defs.make", "prop", "file:/my games/oak tree.png", "Old", "oak"]);
        assert_eq!(words("  map.open   village "), ["map.open", "village"]);
        assert_eq!(words("say \"\" x"), ["say", "", "x"]);
        assert_eq!(words("a \"b c"), ["a", "b c"], "an open quote runs to the end");
    }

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

    /// A tag, a folder, a deletion: the step in the history says which definition it was (E11 of
    /// the editor's complete test: they were all just "Tag" and "Delete definition").
    #[test]
    fn a_steps_name_says_which_definition_it_was() {
        let dir = std::env::temp_dir().join(format!("rustpg-step-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.run_line("defs.make item Red apple").unwrap();
        ws.history_frame(None);
        for (line, step) in [
            ("meta.tag item red_apple walk", "Red apple: tag \"walk\""),
            ("meta.untag item red_apple walk", "Red apple: tag \"walk\" removed"),
            ("meta.folder item red_apple Food/Fruit", "Red apple: in the folder Food/Fruit"),
            ("meta.folder item red_apple", "Red apple: out of its folder"),
            ("meta.favorite item red_apple on", "Red apple: a favourite"),
            ("meta.notes item red_apple for the baker", "Red apple: notes"),
            ("meta.tag map start first", "start: tag \"first\""),
            ("defs.delete item red_apple", "Red apple: deleted"),
        ] {
            ws.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
            assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some(step), "{line}");
        }
        // Refused or without an effect: no step, and the next one isn't called after it.
        let steps = ws.timeline.done.len();
        assert!(ws.run_line("defs.delete item red_apple").is_err());
        ws.run_line("meta.tag map start first").unwrap();
        assert_eq!(ws.timeline.done.len(), steps);
        let _ = std::fs::remove_dir_all(dir);
    }
}
