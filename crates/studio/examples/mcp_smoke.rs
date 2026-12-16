//! Smoke test of the editor's AI agent server: an MCP client over Streamable HTTP that lists the
//! tools, reads and edits the example project, writes art, captures a structure, sends assets to
//! the library, shares two as a pack (into `shared-pack` beside `$RUSTPG_LIBRARY`) and installs
//! it, and takes screenshots. Start the editor on a copy of `example_project` (and a scratch
//! library: `library_send` and `pack_install` write to it) with its server on, then run this. Without a
//! window (as `scripts/ci/smoke.sh` does; a picture of the window is then refused, and a map's
//! picture is checked when the editor found a graphics device, else refused too; `editor_state`
//! says which):
//!
//! ```sh
//! cargo build -p rustpg-game -p rustpg-editor && cargo build -p rustpg-editor --example mcp_smoke
//! RUSTPG_FOLDER_PROJECTS=1 RUSTPG_REPO=0 RUSTPG_LIBRARY=<scratch>/lib RUSTPG_EDITOR_CONFIG=<scratch>/cfg \
//!   target/debug/rustpg-editor --headless <copy of example_project> --mcp 7743 --seconds 300 &
//! target/debug/examples/mcp_smoke 7743 headless
//! ```
//!
//! With a window, the server started by the editor's script (the AI agents page's *Start*):
//!
//! ```sh
//! RUSTPG_FOLDER_PROJECTS=1 RUSTPG_REPO=0 RUSTPG_LIBRARY=<scratch>/lib RUSTPG_EDITOR_CONFIG=<scratch>/cfg \
//!   RUSTPG_STUDIO_SCRIPT="agents start 7743; wait 300; quit" target/debug/rustpg-editor <copy of example_project> &
//! target/debug/examples/mcp_smoke 7743
//! ```
//!
//! Prints one PASS / FAIL line per check and exits with 1 when something failed.

mod common;

use common::text;
use serde_json::json;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "7743".into());
    // `mcp_smoke PORT headless`: the server belongs to an editor without a window.
    let headless = std::env::args().nth(2).is_some_and(|a| a == "headless");
    let client = common::connect(&port).await?;
    let mut c = common::Checks::default();

    let tools = client.list_all_tools().await?;
    c.check("tools/list", tools.len() >= 50, format!("{} tools", tools.len()));
    let r = common::call(&client, "project_info", json!({})).await?;
    c.check("project_info", text(&r).starts_with("Project ") && !r.is_error.unwrap_or(false), text(&r));
    // (Shared beside the scratch library.)
    let shared = std::env::var("RUSTPG_LIBRARY").map(|l| std::path::PathBuf::from(l).with_file_name("shared-pack")).unwrap_or_else(|_| std::env::temp_dir().join(format!("rustpg-mcp-smoke-{}", std::process::id())));
    let on = common::Walk { headless, map: "village", material: "cobblestone", texture: "terrain_tiles", view: [10, 8, 20, 12], wide_prop: ("bench", 12, 52), square: (32, 19), prop: "chest", item: "potion", shared, play: true };
    common::walk(&client, &on, &mut c).await?;
    client.cancel().await?;
    c.finish()
}
