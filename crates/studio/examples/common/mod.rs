//! What the agent server's example clients (`mcp_smoke`, `mcp_build`) share: the text and the
//! pictures of a tool's reply, and the PASS / FAIL lines.

#![allow(dead_code)]

use rmcp::model::*;

/// A client connected to an agent server.
pub type Client = rmcp::service::RunningService<rmcp::RoleClient, ()>;

/// Connects to the agent server at `port` on this computer.
pub async fn connect(port: &str) -> Result<Client, Box<dyn std::error::Error>> {
    use rmcp::ServiceExt;
    let transport = rmcp::transport::StreamableHttpClientTransport::from_uri(format!("http://127.0.0.1:{port}/mcp"));
    Ok(().serve(transport).await?)
}

/// Calls a tool with JSON arguments.
pub async fn call(client: &Client, name: &str, args: serde_json::Value) -> Result<CallToolResult, Box<dyn std::error::Error>> {
    let mut p = CallToolRequestParams::new(name.to_string());
    if let Some(o) = args.as_object() {
        p = p.with_arguments(o.clone());
    }
    Ok(client.call_tool(p).await?)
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
    r.content.iter().filter_map(|c| if let ContentBlock::Image(img) = c { rustpg2d_engine::hash::base64_decode(&img.data) } else { None }).collect()
}

/// How many colours a PNG holds (an empty or failed picture has a few).
pub fn colours(png: &[u8]) -> usize {
    rustpg2d_engine::imageio::Rgba::decode(png).map_or(0, |img| img.px.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<std::collections::BTreeSet<_>>().len())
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
