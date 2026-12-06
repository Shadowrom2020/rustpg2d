//! Smoke test of the editor's AI agent server: an MCP client over Streamable HTTP that lists the
//! tools, reads and edits the example project, writes art, captures a structure, sends assets to
//! the library, shares two as a pack (into `shared-pack` beside `$RUSTPG2D_LIBRARY`) and installs
//! it, and takes screenshots. Start the editor on a copy of `example_project` (and a scratch
//! library: `library_send` and `pack_install` write to it) with its server on, then run this. Without a
//! window (as `scripts/ci/smoke.sh` does; a picture of the window is then refused, and a map's
//! picture is checked when the editor found a graphics device, else refused too; `editor_state`
//! says which):
//!
//! ```sh
//! cargo build -p rustpg2d-game -p rustpg2d-editor && cargo build -p rustpg2d-editor --example mcp_smoke
//! RUSTPG2D_FOLDER_PROJECTS=1 RUSTPG2D_REPO=0 RUSTPG2D_LIBRARY=<scratch>/lib RUSTPG2D_EDITOR_CONFIG=<scratch>/cfg \
//!   target/debug/rustpg2d-editor --headless <copy of example_project> --mcp 7743 --seconds 300 &
//! target/debug/examples/mcp_smoke 7743 headless
//! ```
//!
//! With a window, the server started by the editor's script (the AI agents page's *Start*):
//!
//! ```sh
//! RUSTPG2D_FOLDER_PROJECTS=1 RUSTPG2D_REPO=0 RUSTPG2D_LIBRARY=<scratch>/lib RUSTPG2D_EDITOR_CONFIG=<scratch>/cfg \
//!   RUSTPG2D_STUDIO_SCRIPT="agents start 7743; wait 300; quit" target/debug/rustpg2d-editor <copy of example_project> &
//! target/debug/examples/mcp_smoke 7743
//! ```
//!
//! Prints one PASS / FAIL line per check and exits with 1 when something failed.

mod common;

use common::{images, text};
use rmcp::model::*;
use serde_json::json;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "7743".into());
    // `mcp_smoke PORT headless`: the server belongs to an editor without a window.
    let headless = std::env::args().nth(2).is_some_and(|a| a == "headless");
    let client = common::connect(&port).await?;
    let mut failed = 0;
    let mut check = |name: &str, ok: bool, detail: String| {
        println!("{} {name}: {}", if ok { "PASS" } else { "FAIL" }, detail.lines().next().unwrap_or("").chars().take(140).collect::<String>());
        if !ok {
            failed += 1;
        }
    };
    let call = |name: &'static str, args: serde_json::Value| {
        let mut p = CallToolRequestParams::new(name);
        if let Some(o) = args.as_object() {
            p = p.with_arguments(o.clone());
        }
        client.call_tool(p)
    };

    let tools = client.list_all_tools().await?;
    check("tools/list", tools.len() >= 50, format!("{} tools", tools.len()));
    let r = call("project_info", json!({})).await?;
    check("project_info", text(&r).starts_with("Project ") && !r.is_error.unwrap_or(false), text(&r));
    let r = call("get_map", json!({"map": "village", "x": 0, "y": 0, "w": 20, "h": 10})).await?;
    check("get_map", text(&r).contains("ground (") && text(&r).contains("decorations here:"), text(&r));
    let r = call("paint_ground", json!({"map": "village", "material": "cobblestone", "circles": [[1.5, 1.5, 0.6]]})).await?;
    check("paint_ground", text(&r).starts_with("Painted "), text(&r));
    let r = call("get_map", json!({"map": "village", "x": 0, "y": 0, "w": 4, "h": 3, "collision": false, "objects": false})).await?;
    check("get_map after paint_ground", text(&r).contains("=cobblestone"), text(&r));
    let r = call("undo", json!({})).await?;
    check("undo", text(&r).starts_with("Undid 1"), text(&r));
    let r = call("save", json!({})).await?;
    check("save", text(&r).starts_with("Saved: map"), text(&r));
    let r = call("view_image", json!({"kind": "sheet", "id": "terrain_tiles"})).await?;
    check("view_image", images(&r) == 1, text(&r));
    // (An editor without a window draws pictures when it found a graphics device: editor_state
    // says which. Without one, screenshot_map says so.)
    let state = text(&call("editor_state", json!({})).await?);
    let pictures = state.contains("Pictures: drawn");
    check("editor_state says whether pictures are drawn", state.contains("Pictures: "), state.lines().find(|l| l.starts_with("Pictures")).unwrap_or("no Pictures line").to_string());
    let r = call("screenshot_map", json!({"map": "village", "x": 10, "y": 8, "w": 20, "h": 12})).await?;
    if headless && !pictures {
        check("screenshot_map says there is no graphics device", r.is_error.unwrap_or(false) && text(&r).contains("graphics"), text(&r));
    } else {
        // A picture of the village's tiles, not an empty one: more than a few colours in it.
        let png = r.content.iter().find_map(|c| if let ContentBlock::Image(img) = c { rustpg2d_engine::hash::base64_decode(&img.data) } else { None });
        let colours = png.as_deref().and_then(|p| rustpg2d_engine::imageio::Rgba::decode(p).ok()).map_or(0, |img| img.px.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<std::collections::BTreeSet<_>>().len());
        check(if headless { "screenshot_map without a window" } else { "screenshot_map" }, images(&r) == 1 && colours > 50, format!("{} ({colours} colours)", text(&r)));
        // (`RUSTPG2D_SMOKE_MAP=PATH`: the map's picture kept, to look at.)
        if let (Some(path), Some(png)) = (std::env::var_os("RUSTPG2D_SMOKE_MAP"), png) {
            std::fs::write(path, png)?;
        }
    }
    let r = call("screenshot_editor", json!({})).await?;
    if headless {
        check("screenshot_editor says there is no window", r.is_error.unwrap_or(false) && text(&r).contains("without a window"), text(&r));
    } else {
        check("screenshot_editor", images(&r) == 1 && text(&r).starts_with("The editor window."), text(&r));
        // (`RUSTPG2D_SMOKE_SHOT=PATH`: the window's picture kept, to look at.)
        if let (Some(path), Some(ContentBlock::Image(img))) = (std::env::var_os("RUSTPG2D_SMOKE_SHOT"), r.content.iter().find(|c| matches!(c, ContentBlock::Image(_)))) {
            if let Some(png) = rustpg2d_engine::hash::base64_decode(&img.data) {
                std::fs::write(path, png)?;
            }
        }
    }
    let r = call("get_map", json!({"map": "nowhere"})).await?;
    check("unknown map is a tool error", r.is_error.unwrap_or(false) && text(&r).contains("Known:"), text(&r));
    let res = client.read_resource(ReadResourceRequestParams::new("rustpg2d://docs/scripting")).await?;
    let doc = res.contents.iter().filter_map(|c| if let ResourceContents::TextResourceContents { text, .. } = c { Some(text.len()) } else { None }).sum::<usize>();
    check("resource docs/scripting", doc > 1000, format!("{doc} chars"));
    let mut gp = GetPromptRequestParams::new("design_quest");
    gp.arguments = json!({"theme": "a lost cat"}).as_object().cloned();
    let prompt = client.get_prompt(gp).await?;
    check("prompt design_quest", prompt.messages.len() == 1, format!("{} messages", prompt.messages.len()));
    let mut px = rustpg2d_engine::imageio::Rgba::new(64, 32);
    px.px.chunks_mut(4).for_each(|c| c.copy_from_slice(&[200, 40, 40, 255]));
    let png = rustpg2d_engine::hash::base64(&px.encode()?);
    let r = call("write_asset", json!({"path": "sprites/smoke.png", "base64": png})).await?;
    check("write_asset", text(&r).starts_with("Wrote sprites/smoke.png (64x32 px image)"), text(&r));
    let r = call("write_asset", json!({"path": "../smoke.png", "base64": png})).await?;
    check("write_asset outside the art folders is refused", r.is_error.unwrap_or(false), text(&r));
    let r = call("upsert_def", json!({"kind": "sheets", "def": {"id": "smoke", "image": "sprites/smoke.png", "frame_w": 32, "frame_h": 32}})).await?;
    check("upsert_def sheet for the new art", !r.is_error.unwrap_or(false), text(&r));
    // A prop two tiles wide stands on a tile edge, like the editor places it.
    let r = call("place_entity", json!({"map": "village", "kind": "prop", "def": "bench", "x": 12, "y": 52})).await?;
    check("place_entity of a 2-wide prop", text(&r).contains("edge between tiles 12 and 13") && text(&r).contains("\"tile_x\": 13"), text(&r));
    let r = call("capture_structure", json!({"map": "village", "x": 32, "y": 19, "w": 5, "h": 5, "id": "smoke_square", "category": "Smoke"})).await?;
    check("capture_structure", text(&r).starts_with("New structure \"smoke_square\" (5x5 tiles"), text(&r));
    let r = call("library_send", json!({"assets": [{"kind": "sheet", "id": "smoke"}, {"kind": "structure", "id": "smoke_square"}], "replace": true, "drop_script_triggers": true})).await?;
    // ("Library (PATH): N added …": the sheet, the structure and what they need came in; the assets are
    // named only when few arrived, and the path is wherever the library is.)
    let added = text(&r).split_once("): ").and_then(|(_, rest)| rest.split(' ').next()?.parse::<usize>().ok()).unwrap_or(0);
    check("library_send", text(&r).starts_with("Library (") && added >= 2, text(&r));
    // Packs: two assets of the project shared as a pack into the scratch folder beside the
    // scratch library, looked at, installed into that library; the folder as a source.
    let shared = std::env::var("RUSTPG2D_LIBRARY").map(|l| std::path::PathBuf::from(l).with_file_name("shared-pack")).unwrap_or_else(|_| std::env::temp_dir().join(format!("rustpg2d-mcp-smoke-{}", std::process::id())));
    let folder = shared.display().to_string();
    let r = call("pack_share", json!({"folder": folder, "title": "Smoke things", "version": "1.0", "author": "Smoke", "licence": "CC0", "assets": [{"kind": "prop", "id": "chest"}, {"kind": "item", "id": "potion"}]})).await?;
    check("pack_share", text(&r).starts_with("Shared Smoke things 1.0 (id smoke-things)") && shared.join("index.ron").is_file(), text(&r));
    let file = shared.join("smoke-things-1.0.r2dpack").display().to_string();
    let r = call("pack_look", json!({"file": file})).await?;
    check("pack_look", text(&r).starts_with("Pack \"Smoke things\" (id smoke-things), version 1.0") && text(&r).contains("Holds: ") && text(&r).contains("prop chest"), text(&r).replace('\n', " | "));
    let r = call("pack_install", json!({"file": file, "same": "keep"})).await?;
    check("pack_install", text(&r).starts_with("Installed Smoke things 1.0") && !r.is_error.unwrap_or(false), text(&r));
    let r = call("pack_list", json!({"read_sources": false})).await?;
    check("pack_list", text(&r).contains("Smoke things (id smoke-things) 1.0 by Smoke"), text(&r).replace('\n', " | "));
    let r = call("pack_source_add", json!({"address": folder})).await?;
    check("pack_source_add", text(&r).starts_with("Added the source") && text(&r).contains("Smoke things (id smoke-things) 1.0"), text(&r));
    let r = call("pack_source_remove", json!({"address": folder})).await?;
    check("pack_source_remove", text(&r).starts_with("Took "), text(&r));
    let r = call("library_info", json!({"kind": "sheet", "id": "smoke"})).await?;
    check("library_info of the sent sheet", text(&r).contains("sprites/smoke.png"), text(&r));
    // The library's spells of level 3, filtered and added at once (none there: refused).
    let r = call("library_list", json!({"kind": "spell", "filters": {"level": "3"}, "only_new": true})).await?;
    let listed = text(&r);
    if listed.contains("filter level (Level)") {
        check("library_list with a kind's filters", listed.contains("with level:3"), listed.lines().take(3).collect::<Vec<_>>().join(" | "));
        let r = call("library_add", json!({"kind": "spell", "filters": {"level": "3"}})).await?;
        check("library_add of everything the filters pick", text(&r).starts_with("Added to the project") && !r.is_error.unwrap_or(false), text(&r));
    } else {
        let r = call("library_add", json!({"kind": "spell", "filters": {"level": "3"}})).await?;
        check("library_add with filters, nothing there", r.is_error.unwrap_or(false), text(&r));
    }
    let r = call("play_test", json!({"map": "village", "script": "wait 1; status; shot a", "timeout_secs": 30})).await?;
    check("play_test", text(&r).contains("[autoplay]") && images(&r) == 1, text(&r));
    client.cancel().await?;
    if failed > 0 {
        println!("{failed} check(s) failed");
        std::process::exit(1);
    }
    println!("all checks passed");
    Ok(())
}
