//! What the agent server's example clients (`mcp_smoke`, `mcp_build`) share: the text and the
//! pictures of a tool's reply, and the PASS / FAIL lines.

#![allow(dead_code)]

use rmcp::model::*;

/// A client connected to an agent server.
pub type Client = rmcp::service::RunningService<rmcp::RoleClient, ()>;

/// How long [`connect`] and [`call_again`] keep trying (a machine busy compiling answers late).
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

/// Connects to the agent server at `port` on this computer: again, a second apart, while it
/// doesn't answer yet (its port may be open before it serves), for at most [`PATIENCE`].
pub async fn connect(port: &str) -> Result<Client, Box<dyn std::error::Error>> {
    use rmcp::ServiceExt;
    let until = std::time::Instant::now() + PATIENCE;
    loop {
        let transport = rmcp::transport::StreamableHttpClientTransport::from_uri(format!("http://127.0.0.1:{port}/mcp"));
        match tokio::time::timeout(std::time::Duration::from_secs(30), ().serve(transport)).await {
            Ok(Ok(client)) => return Ok(client),
            Ok(Err(e)) if std::time::Instant::now() >= until => return Err(format!("the agent server on port {port} did not answer: {e}").into()),
            Err(_) if std::time::Instant::now() >= until => return Err(format!("the agent server on port {port} did not answer within {} s", PATIENCE.as_secs()).into()),
            _ => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
        }
    }
}

/// Calls a tool with JSON arguments.
pub async fn call(client: &Client, name: &str, args: serde_json::Value) -> Result<CallToolResult, Box<dyn std::error::Error>> {
    let mut p = CallToolRequestParams::new(name.to_string());
    if let Some(o) = args.as_object() {
        p = p.with_arguments(o.clone());
    }
    let r = client.call_tool(p).await?;
    if text(&r).contains("unknown field `") {
        SAID_UNKNOWN.lock().unwrap().push(format!("{name}: {}", text(&r).lines().filter(|l| l.contains("unknown field `")).collect::<Vec<_>>().join(" | ")));
    }
    Ok(r)
}

/// The replies so far that named a field nobody reads: what these examples send has none, so each is a false alarm.
pub static SAID_UNKNOWN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// [`call`] for a tool that changes nothing (a look, a check, a picture, a play-test from the
/// start): asked again, a few seconds apart, for at most [`PATIENCE`], while the call itself
/// fails or the editor says it was too busy to answer in time.
pub async fn call_again(client: &Client, name: &str, args: serde_json::Value) -> Result<CallToolResult, Box<dyn std::error::Error>> {
    let until = std::time::Instant::now() + PATIENCE;
    loop {
        let r = call(client, name, args.clone()).await;
        let busy = match &r {
            Ok(r) => is_error(r) && text(r).contains("did not answer within"),
            Err(_) => true,
        };
        if !busy || std::time::Instant::now() >= until {
            return r;
        }
        println!("     ({name} again: {})", match &r { Ok(r) => text(r), Err(e) => e.to_string() }.lines().next().unwrap_or(""));
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}

/// The text of a tool's reply.
pub fn text(r: &CallToolResult) -> String {
    r.content.iter().filter_map(|c| c.as_text()).map(|t| t.text.clone()).collect::<Vec<_>>().join("\n")
}

/// How many pictures a reply holds.
pub fn images(r: &CallToolResult) -> usize {
    r.content.iter().filter(|c| matches!(c, ContentBlock::Image(_))).count()
}

/// The PNG files of a reply's pictures.
pub fn pngs(r: &CallToolResult) -> Vec<Vec<u8>> {
    r.content.iter().filter_map(|c| if let ContentBlock::Image(img) = c { rustpg_engine::hash::base64_decode(&img.data) } else { None }).collect()
}

/// How many colours a PNG holds (an empty or failed picture has a few).
pub fn colours(png: &[u8]) -> usize {
    rustpg_engine::imageio::Rgba::decode(png).map_or(0, |img| img.px.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<std::collections::BTreeSet<_>>().len())
}

/// Whether a reply is a tool error.
pub fn is_error(r: &CallToolResult) -> bool {
    r.is_error.unwrap_or(false)
}

/// The PASS / FAIL lines and how many failed.
#[derive(Default)]
pub struct Checks {
    pub failed: usize,
}

impl Checks {
    /// Prints `PASS name: detail` or `FAIL name: detail` (the detail's first line, shortened).
    pub fn check(&mut self, name: &str, ok: bool, detail: impl AsRef<str>) -> bool {
        println!("{} {name}: {}", if ok { "PASS" } else { "FAIL" }, detail.as_ref().lines().next().unwrap_or("").chars().take(140).collect::<String>());
        if !ok {
            self.failed += 1;
        }
        ok
    }

    /// The last line: exits with 1 when something failed.
    pub fn finish(&self) -> ! {
        if self.failed > 0 {
            println!("{} check(s) failed", self.failed);
            std::process::exit(1);
        }
        println!("all checks passed");
        std::process::exit(0);
    }
}

/// What [`walk`] works on: a project's own names.
pub struct Walk<'a> {
    /// The server belongs to an editor without a window.
    pub headless: bool,
    /// A map of at least 20 x 10 tiles.
    pub map: &'a str,
    /// A ground material of the project that does not lie at the map's top left corner.
    pub material: &'a str,
    /// A texture of the project.
    pub texture: &'a str,
    /// The part of the map pictured (x, y, w, h in tiles): something stands there.
    pub view: [u32; 4],
    /// A prop two tiles wide and a tile to place it on.
    pub wide_prop: (&'a str, u32, u32),
    /// The top left tile of five by five tiles captured as a structure.
    pub square: (u32, u32),
    /// A prop and an item shared as a pack.
    pub prop: &'a str,
    pub item: &'a str,
    /// Where the pack is shared into (a scratch folder).
    pub shared: std::path::PathBuf,
    /// Whether a play-test ends the walk (a game is started).
    pub play: bool,
}

/// The tool walk: the map read, painted and undone, saved, pictures, the docs and a prompt, art
/// written and defined, a prop placed, a structure captured, assets sent to the library, a pack
/// shared, looked at and installed, the library asked and added from, a play-test. `mcp_smoke`
/// walks the example, `mcp_build walk` the game it has just built.
pub async fn walk(client: &Client, on: &Walk<'_>, c: &mut Checks) -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::json;
    let r = call(client, "get_map", json!({"map": on.map, "x": 0, "y": 0, "w": 20, "h": 10})).await?;
    c.check("get_map", text(&r).contains("ground (") && text(&r).contains("decorations here:"), text(&r));
    let r = call(client, "paint_ground", json!({"map": on.map, "material": on.material, "circles": [[1.5, 1.5, 0.6]]})).await?;
    c.check("paint_ground", text(&r).starts_with("Painted "), text(&r));
    let r = call(client, "get_map", json!({"map": on.map, "x": 0, "y": 0, "w": 4, "h": 3, "collision": false, "objects": false})).await?;
    c.check("get_map after paint_ground", text(&r).contains(&format!("={}", on.material)), text(&r));
    let r = call(client, "undo", json!({})).await?;
    c.check("undo", text(&r).starts_with("Undid 1"), text(&r));
    let r = call(client, "save", json!({})).await?;
    c.check("save", text(&r).starts_with("Saved: map"), text(&r));
    let r = call(client, "view_image", json!({"kind": "texture", "id": on.texture})).await?;
    c.check("view_image", images(&r) == 1, text(&r));
    // (An editor without a window draws pictures when it found a graphics device: editor_state
    // says which. Without one, screenshot_map says so.)
    let state = text(&call(client, "editor_state", json!({})).await?);
    let pictures = state.contains("Pictures: drawn");
    c.check("editor_state says whether pictures are drawn", state.contains("Pictures: "), state.lines().find(|l| l.starts_with("Pictures")).unwrap_or("no Pictures line"));
    let r = call(client, "screenshot_map", json!({"map": on.map, "x": on.view[0], "y": on.view[1], "w": on.view[2], "h": on.view[3]})).await?;
    if on.headless && !pictures {
        c.check("screenshot_map says there is no graphics device", r.is_error.unwrap_or(false) && text(&r).contains("graphics"), text(&r));
    } else {
        // A picture of the village's tiles, not an empty one: more than a few colours in it.
        let png = r.content.iter().find_map(|c| if let ContentBlock::Image(img) = c { rustpg_engine::hash::base64_decode(&img.data) } else { None });
        let colours = png.as_deref().and_then(|p| rustpg_engine::imageio::Rgba::decode(p).ok()).map_or(0, |img| img.px.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<std::collections::BTreeSet<_>>().len());
        c.check(if on.headless { "screenshot_map without a window" } else { "screenshot_map" }, images(&r) == 1 && colours > 50, format!("{} ({colours} colours)", text(&r)));
        // (`RUSTPG_SMOKE_MAP=PATH`: the map's picture kept, to look at.)
        if let (Some(path), Some(png)) = (std::env::var_os("RUSTPG_SMOKE_MAP"), png) {
            std::fs::write(path, png)?;
        }
    }
    let r = call(client, "screenshot_editor", json!({})).await?;
    if on.headless {
        c.check("screenshot_editor says there is no window", r.is_error.unwrap_or(false) && text(&r).contains("without a window"), text(&r));
    } else {
        c.check("screenshot_editor", images(&r) == 1 && text(&r).starts_with("The editor window."), text(&r));
        // (`RUSTPG_SMOKE_SHOT=PATH`: the window's picture kept, to look at.)
        if let (Some(path), Some(ContentBlock::Image(img))) = (std::env::var_os("RUSTPG_SMOKE_SHOT"), r.content.iter().find(|c| matches!(c, ContentBlock::Image(_)))) {
            if let Some(png) = rustpg_engine::hash::base64_decode(&img.data) {
                std::fs::write(path, png)?;
            }
        }
    }
    let r = call(client, "get_map", json!({"map": "nowhere"})).await?;
    c.check("unknown map is a tool error", r.is_error.unwrap_or(false) && text(&r).contains("Known:"), text(&r));
    let res = client.read_resource(ReadResourceRequestParams::new("rustpg://docs/scripting")).await?;
    let doc = res.contents.iter().filter_map(|c| if let ResourceContents::TextResourceContents { text, .. } = c { Some(text.len()) } else { None }).sum::<usize>();
    c.check("resource docs/scripting", doc > 1000, format!("{doc} chars"));
    let mut gp = GetPromptRequestParams::new("design_quest");
    gp.arguments = json!({"theme": "a lost cat"}).as_object().cloned();
    let prompt = client.get_prompt(gp).await?;
    c.check("prompt design_quest", prompt.messages.len() == 1, format!("{} messages", prompt.messages.len()));
    let mut px = rustpg_engine::imageio::Rgba::new(64, 32);
    px.px.chunks_mut(4).for_each(|c| c.copy_from_slice(&[200, 40, 40, 255]));
    let png = rustpg_engine::hash::base64(&px.encode()?);
    let r = call(client, "write_asset", json!({"path": "textures/smoke.png", "base64": png})).await?;
    c.check("write_asset", text(&r).starts_with("Wrote textures/smoke.png (64x32 px image)"), text(&r));
    let r = call(client, "write_asset", json!({"path": "../smoke.png", "base64": png})).await?;
    c.check("write_asset outside the art folders is refused", r.is_error.unwrap_or(false), text(&r));
    let r = call(client, "upsert_def", json!({"kind": "textures", "def": {"id": "smoke", "image": "textures/smoke.png", "frame_w": 32, "frame_h": 32}})).await?;
    c.check("upsert_def sheet for the new art", !r.is_error.unwrap_or(false), text(&r));
    // A prop two tiles wide stands on a tile edge, like the editor places it.
    let r = call(client, "place_entity", json!({"map": on.map, "kind": "prop", "def": on.wide_prop.0, "x": on.wide_prop.1, "y": on.wide_prop.2})).await?;
    c.check("place_entity of a 2-wide prop", text(&r).contains(&format!("edge between tiles {} and {}", on.wide_prop.1, on.wide_prop.1 + 1)) && text(&r).contains(&format!("\"tile_x\": {}", on.wide_prop.1 + 1)), text(&r));
    let r = call(client, "capture_structure", json!({"map": on.map, "x": on.square.0, "y": on.square.1, "w": 5, "h": 5, "id": "smoke_square", "category": "Smoke"})).await?;
    c.check("capture_structure", text(&r).starts_with("New structure \"smoke_square\" (5x5 tiles"), text(&r));
    let r = call(client, "library_send", json!({"assets": [{"kind": "texture", "id": "smoke"}, {"kind": "structure", "id": "smoke_square"}], "replace": true, "drop_script_triggers": true})).await?;
    // ("Library (PATH): N added …": the sheet, the structure and what they need came in; the assets are
    // named only when few arrived, and the path is wherever the library is.)
    let added = text(&r).split_once("): ").and_then(|(_, rest)| rest.split(' ').next()?.parse::<usize>().ok()).unwrap_or(0);
    c.check("library_send", text(&r).starts_with("Library (") && added >= 2, text(&r));
    // Packs: two assets of the project shared as a pack into the scratch folder beside the
    // scratch library, looked at, installed into that library; the folder as a source.
    let shared = &on.shared;
    let folder = shared.display().to_string();
    let r = call(client, "pack_share", json!({"folder": folder, "title": "Smoke things", "version": "1.0", "author": "Smoke", "licence": "CC0", "assets": [{"kind": "prop", "id": on.prop}, {"kind": "item", "id": on.item}]})).await?;
    c.check("pack_share", text(&r).starts_with("Shared Smoke things 1.0 (id smoke-things)") && shared.join("index.ron").is_file(), text(&r));
    let file = shared.join("smoke-things-1.0.rpgpack").display().to_string();
    let r = call(client, "pack_look", json!({"file": file})).await?;
    c.check("pack_look", text(&r).starts_with("Pack \"Smoke things\" (id smoke-things), version 1.0") && text(&r).contains("Holds: ") && text(&r).contains(&format!("prop {}", on.prop)), text(&r).replace('\n', " | "));
    let r = call(client, "pack_install", json!({"file": file, "same": "keep"})).await?;
    c.check("pack_install", text(&r).starts_with("Installed Smoke things 1.0") && !r.is_error.unwrap_or(false), text(&r));
    let r = call(client, "pack_list", json!({"read_sources": false})).await?;
    c.check("pack_list", text(&r).contains("Smoke things (id smoke-things) 1.0 by Smoke"), text(&r).replace('\n', " | "));
    let r = call(client, "pack_source_add", json!({"address": folder})).await?;
    c.check("pack_source_add", text(&r).starts_with("Added the source") && text(&r).contains("Smoke things (id smoke-things) 1.0"), text(&r));
    let r = call(client, "pack_source_remove", json!({"address": folder})).await?;
    c.check("pack_source_remove", text(&r).starts_with("Took "), text(&r));
    let r = call(client, "library_info", json!({"kind": "texture", "id": "smoke"})).await?;
    c.check("library_info of the sent texture", text(&r).contains("textures/smoke.png"), text(&r));
    // The library's spells of level 3, filtered and added at once (none there: refused).
    let r = call(client, "library_list", json!({"kind": "spell", "filters": {"level": "3"}, "only_new": true})).await?;
    let listed = text(&r);
    if listed.contains("filter level (Level)") {
        c.check("library_list with a kind's filters", listed.contains("with level:3"), listed.lines().take(3).collect::<Vec<_>>().join(" | "));
        // (A project that has them all, as the example does, is told so instead.)
        let none_new = listed.split_whitespace().collect::<Vec<_>>().windows(2).any(|w| w == ["0", "library"]);
        let r = call(client, "library_add", json!({"kind": "spell", "filters": {"level": "3"}})).await?;
        let refused = r.is_error.unwrap_or(false);
        let right = if none_new { refused && text(&r).contains("the project hasn't yet") } else { !refused && text(&r).starts_with("Added to the project") };
        c.check(if none_new { "library_add with filters, the project has them all" } else { "library_add of everything the filters pick" }, right, text(&r));
    } else {
        let r = call(client, "library_add", json!({"kind": "spell", "filters": {"level": "3"}})).await?;
        c.check("library_add with filters, nothing there", r.is_error.unwrap_or(false), text(&r));
    }
    // A clip made for the hero: begun, a raised arm keyed, mirrored later, looked at, saved and played as an animation.
    let r = call(client, "model_info", json!({"model": "hero", "bones": true})).await?;
    c.check("model_info with the bones", text(&r).contains("RightArm < RightShoulder at ") && text(&r).contains("clips: "), text(&r));
    let r = call(client, "clip_edit", json!({"model": "hero", "op": "new", "name": "smoke_wave", "length": 1.0, "fps": 12})).await?;
    c.check("clip_edit new", !is_error(&r) && text(&r).contains("being made: smoke_wave, 1 s at 12 frames a second, NOT SAVED"), text(&r));
    let r = call(client, "clip_key", json!({"model": "hero", "at": 0.25, "bones": [{"bone": "RightArm", "turn": [0, 0, -110]}, {"bone": "RightForeArm", "turn": [0, 0, -15]}]})).await?;
    c.check("clip_key of two bones", text(&r).starts_with("Keyed at 0.25 s: RightArm, RightForeArm"), text(&r));
    let r = call(client, "clip_key", json!({"model": "hero", "at": 0.75, "op": "paste_mirrored", "from_at": 0.25})).await?;
    c.check("clip_key paste_mirrored", text(&r).starts_with("The pose of smoke_wave at 0.25 s pasted mirrored at 0.75 s"), text(&r));
    let r = call(client, "clip_key", json!({"model": "hero", "at": 0.5, "bones": [{"bone": "RightHand", "reach": [-0.15, 0.8, 0.25]}]})).await?;
    c.check("clip_key puts a hand in a place", text(&r).contains("RightHand is at -0.15 0.8 0.25"), text(&r));
    let r = call(client, "clip_key", json!({"model": "hero", "at": 0.25, "bones": [{"bone": "Tail", "turn": [0, 0, 0]}]})).await?;
    c.check("clip_key of a bone that isn't there is refused", is_error(&r) && text(&r).contains("no bone Tail"), text(&r));
    let r = call(client, "clip_key", json!({"model": "hero", "at": 0.25, "whole": true, "bones": [{"bone": "Head", "turn_by": [0, 10, 0]}]})).await?;
    c.check("clip_key through the whole clip", !is_error(&r) && text(&r).contains("Head changed through the whole clip"), text(&r));
    let r = call(client, "model_info", json!({"model": "hero", "bones": true, "at": 0.5})).await?;
    c.check("model_info says a clip's numbers", text(&r).contains("RightHand < ") && text(&r).contains("reach [-0.15, 0.8, 0.25]"), text(&r));
    let r = call(client, "model_sheet", json!({"model": "hero", "clip": "smoke_wave", "at": [0.0, 0.25, 0.75], "views": [[0, 0], [60, 30]]})).await?;
    if pictures {
        let png = pngs(&r).into_iter().next().unwrap_or_default();
        c.check("model_sheet of a clip not saved", colours(&png) > 50 && text(&r).contains("not saved yet"), text(&r));
        // (`RUSTPG_SMOKE_CLIP=PATH`: the clip's picture kept, to look at.)
        if let Some(path) = std::env::var_os("RUSTPG_SMOKE_CLIP") {
            std::fs::write(path, png)?;
        }
    } else {
        c.check("model_sheet says there is no graphics device", is_error(&r) && text(&r).contains("graphics"), text(&r));
    }
    let r = call(client, "clip_edit", json!({"model": "hero", "op": "save", "plays": ["wave"]})).await?;
    c.check("clip_edit save, played by an animation", !is_error(&r) && text(&r).contains("Saved the clip smoke_wave in models/") && text(&r).contains("wave plays smoke_wave"), text(&r));
    let r = call(client, "clip_edit", json!({"model": "hero", "op": "delete", "name": "smoke_wave"})).await?;
    c.check("clip_edit delete of a clip that plays is refused", is_error(&r) && text(&r).contains("played by wave"), text(&r));
    let r = call(client, "clip_edit", json!({"model": "hero", "op": "discard"})).await?;
    c.check("clip_edit discard closes a saved clip", text(&r).contains("smoke_wave is no longer edited") && text(&r).contains("made here (clip_edit open): ") && text(&r).contains("smoke_wave (played by wave)"), text(&r));
    // A clip carried over: the wolf's attack for the cow, whose skeleton is another, under a name of the walk's own (the example's cow has
    // the same attack as wolf_attack since 0.47: nothing would be written). Once more, it is there already. (Only where the project has them.)
    let r = call(client, "carry_clips", json!({"model": "hero", "from": "hero"})).await?;
    c.check("carry_clips from itself is refused", is_error(&r) && text(&r).contains("from itself"), text(&r));
    let r = call(client, "carry_clips", json!({"model": "cow", "from": "wolf"})).await?;
    if !(is_error(&r) && text(&r).contains("no model")) {
        c.check("carry_clips says which bone is which", text(&r).contains("  hips = hips (same name)") && text(&r).contains("wolf's clips: "), text(&r));
        let r = call(client, "carry_clips", json!({"model": "cow", "from": "wolf", "bones": {"head": "nose"}})).await?;
        c.check("carry_clips with a bone that isn't there is refused", is_error(&r) && text(&r).contains("wolf has no bone nose"), text(&r));
        let bite = json!({"model": "cow", "from": "wolf", "clips": [{"clip": "wolf_attack", "name": "smoke_bite", "plays": "attack"}]});
        let r = call(client, "carry_clips", bite.clone()).await?;
        c.check("carry_clips", !is_error(&r) && text(&r).contains("Carried over from wolf: wolf_attack as smoke_bite, played by attack") && !text(&r).contains("Nothing written"), text(&r));
        let r = call(client, "model_info", json!({"model": "cow"})).await?;
        let made = text(&r).lines().find(|l| l.contains("made here (clip_edit open): ")).unwrap_or_default().to_string();
        c.check("the carried clip is a made one", made.contains("smoke_bite (played by attack)"), text(&r));
        let r = call(client, "carry_clips", bite).await?;
        c.check("carry_clips again writes nothing", !is_error(&r) && text(&r).contains("Nothing written for what ") && text(&r).contains("smoke_bite, played by attack") && !text(&r).contains("Carried over"), text(&r));
        let r = call(client, "carry_clips", json!({"model": "cow", "from": "wolf", "from_library": "wolf"})).await?;
        c.check("carry_clips from two sources is refused", is_error(&r) && text(&r).contains("name one source"), text(&r));
        // (Where the library has one: a test's may be empty.)
        let r = call(client, "carry_clips", json!({"model": "cow", "from_library": "wolf"})).await?;
        if !is_error(&r) {
            c.check("carry_clips reads a library model", text(&r).contains("on those of wolf of the library: ") && text(&r).contains("wolf of the library's clips: "), text(&r));
        }
        let r = call(client, "carry_clips", json!({"model": "cow", "from_file": "/nowhere/moves.glb"})).await?;
        c.check("carry_clips from a file that isn't there is refused", is_error(&r) && text(&r).contains("moves.glb can't be read"), text(&r));
    }
    if on.play {
        let r = call(client, "play_test", json!({"map": on.map, "script": "wait 1; status; shot a", "timeout_secs": 30})).await?;
        c.check("play_test", text(&r).contains("[autoplay]") && images(&r) == 1, text(&r));
    }
    Ok(())
}
