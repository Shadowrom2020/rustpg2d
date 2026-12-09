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
    Ok(client.call_tool(p).await?)
}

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
