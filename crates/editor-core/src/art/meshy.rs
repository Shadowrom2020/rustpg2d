//! The Meshy API, version 2 (https://docs.meshy.ai/en/api/v2): picture and 3D tasks, their status,
//! downloads and the account balance. Blocking calls, made from the art jobs' worker threads.
//! A task is started on its own route and answers with the task object (`id`); every kind is read
//! on `/tasks/{id}`, with what it made under `output`.

use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};

const BASE: &str = "https://api.meshy.ai/openapi/v2";

/// The model that paints a 3D model's texture (v2 has no default: a textured request without it is
/// refused). Meshy 7 takes a text prompt and paints from several views.
pub const TEXTURE_MODEL: &str = "meshy-7";

/// The models offered, with their price per picture in credits (Meshy's pricing; the task
/// reports what it really cost).
pub const MODELS: [(&str, &str, u32); 5] = [
    ("nano-banana-2-lite", "Nano Banana 2 Lite (cheapest)", 3),
    ("nano-banana-2-1", "Nano Banana 2.1", 4),
    ("nano-banana-2", "Nano Banana 2", 6),
    ("nano-banana-pro", "Nano Banana Pro (Pro plan)", 9),
    ("gpt-image-2", "GPT Image 2", 12),
];

pub fn model_cost(model: &str) -> u32 {
    MODELS.iter().find(|m| m.0 == model).map_or(12, |m| m.2)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(120))).http_status_as_error(false).build().into()
}

/// A request's JSON answer; HTTP errors become messages (with Meshy's own text, never the key).
fn answer(resp: Result<ureq::http::Response<ureq::Body>, ureq::Error>, what: &str) -> Result<Value> {
    let mut resp = resp.map_err(|e| anyhow!("{what}: {e}"))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().with_config().limit(4 << 20).read_to_string().unwrap_or_default();
    if status >= 400 {
        bail!(refusal(status, &text, what));
    }
    serde_json::from_str(&text).with_context(|| format!("{what}: not JSON"))
}

/// What a refused request says to the creator: v2's errors are `{type, code, message, doc_url}`,
/// told apart by `code`.
fn refusal(status: u16, text: &str, what: &str) -> String {
    let v = serde_json::from_str::<Value>(text).ok();
    let field = |name: &str| v.as_ref().and_then(|v| v.get(name)).and_then(Value::as_str).unwrap_or_default().to_string();
    let (code, msg) = (field("code"), if field("message").is_empty() { text.to_string() } else { field("message") });
    match (status, code.as_str()) {
        (401, _) => "Meshy refused the API key (401). Check it on the Generate art page (Your Meshy account).".to_string(),
        (402, _) => format!("Meshy: not enough credits, or the model needs another plan (402): {msg}"),
        (429, "pending_task_limit_reached") => format!("Meshy is busy with your other tasks: wait for one to finish (429): {msg}"),
        (429, _) => format!("Meshy was asked too often, try again in a moment (429): {msg}"),
        (_, "") => format!("{what}: HTTP {status}: {msg}"),
        _ => format!("{what}: HTTP {status} ({code}): {msg}"),
    }
}

/// The account's credits.
pub fn balance(key: &str) -> Result<u64> {
    let v = answer(agent().get(format!("{BASE}/balance")).header("Authorization", format!("Bearer {key}")).call(), "balance")?;
    v.get("balance").and_then(Value::as_u64).ok_or_else(|| anyhow!("balance: no number in the answer"))
}

/// What a picture is made from.
#[derive(Clone, Debug)]
pub enum Request {
    /// Reference pictures (data URIs) and a prompt: matches the references' style.
    FromImages { prompt: String, refs: Vec<String>, aspect: String },
    /// A prompt only; `background`: keep the background (painted pictures).
    FromText { prompt: String, aspect: String, background: bool },
}

/// Starts a task; returns its id.
pub fn start(key: &str, model: &str, req: &Request) -> Result<String> {
    let (path, body) = match req {
        Request::FromImages { prompt, refs, aspect } => ("image-to-image", json!({ "ai_model": model, "prompt": prompt, "reference_image_urls": refs, "aspect_ratio": aspect, "background": "transparent" })),
        Request::FromText { prompt, aspect, background } => ("text-to-image", json!({ "ai_model": model, "prompt": prompt, "aspect_ratio": aspect, "background": if *background { "opaque" } else { "transparent" } })),
    };
    let v = answer(agent().post(format!("{BASE}/{path}")).header("Authorization", format!("Bearer {key}")).send_json(&body), "starting a picture")?;
    v.get("id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("starting a picture: no task id in the answer"))
}

/// A task's state.
#[derive(Clone, Debug, Default)]
pub struct Task {
    pub status: String,
    pub progress: u32,
    pub url: Option<String>,
    pub credits: u32,
    pub error: String,
}

pub fn task(key: &str, id: &str) -> Result<Task> {
    let v = answer(agent().get(format!("{BASE}/tasks/{id}")).header("Authorization", format!("Bearer {key}")).call(), "checking a picture")?;
    Ok(picture_task(&v))
}

/// A picture task read from the task object.
fn picture_task(v: &Value) -> Task {
    Task {
        status: v.get("status").and_then(Value::as_str).unwrap_or("PENDING").to_string(),
        progress: v.get("progress").and_then(Value::as_u64).unwrap_or(0) as u32,
        url: v.get("output").and_then(|o| o.get("image_urls")).and_then(|u| u.get(0)).and_then(Value::as_str).map(str::to_string),
        credits: v.get("consumed_credits").and_then(Value::as_u64).unwrap_or(0) as u32,
        error: v.get("task_error").and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or_default().to_string(),
    }
}

/// Downloads a finished picture.
pub fn download(url: &str) -> Result<Vec<u8>> {
    let mut resp = agent().get(url).call().map_err(|e| anyhow!("downloading the picture: {e}"))?;
    if resp.status().as_u16() >= 400 {
        bail!("downloading the picture: HTTP {}", resp.status());
    }
    resp.body_mut().with_config().limit(64 << 20).read_to_vec().context("downloading the picture")
}

/// A PNG as a data URI (reference pictures).
pub fn data_uri(png: &[u8]) -> String {
    data_uri_of(png, "image/png")
}

/// A file as a data URI of type `mime` (a model to rig: "application/octet-stream").
pub fn data_uri_of(bytes: &[u8], mime: &str) -> String {
    format!("data:{mime};base64,{}", rustpg2d_engine::hash::base64(bytes))
}

/// Starts a 3D task (`path`: "multi-image-to-3d", "image-to-3d", "rigging" or "animations") with
/// its JSON body; returns its id.
pub fn start3d(key: &str, path: &str, body: &Value) -> Result<String> {
    // (Meshy joins at most ten library animations into one file, and charges nothing for a refusal;
    // said here in the creator's words.)
    if body.get("action_ids").and_then(Value::as_array).is_some_and(|a| a.len() > 10) {
        bail!("Meshy puts at most 10 animations into one file: choose fewer, and ask for the others in a second run");
    }
    let v = answer(agent().post(format!("{BASE}/{path}")).header("Authorization", format!("Bearer {key}")).send_json(body), "starting a 3D task")?;
    v.get("id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("starting a 3D task: no task id in the answer"))
}

/// A 3D task's state and the files it made (name, address): `model.glb` (a model), `rig.glb` (the
/// rigged model), `clips.glb` (animations).
#[derive(Clone, Debug, Default)]
pub struct Task3d {
    pub status: String,
    pub progress: u32,
    pub credits: u32,
    pub error: String,
    pub files: Vec<(&'static str, String)>,
}

pub fn task3d(key: &str, id: &str) -> Result<Task3d> {
    let v = answer(agent().get(format!("{BASE}/tasks/{id}")).header("Authorization", format!("Bearer {key}")).call(), "checking a 3D task")?;
    Ok(model_task(&v))
}

/// A 3D task read from the task object (a file the task didn't make is `null` or has no key).
fn model_task(v: &Value) -> Task3d {
    let out = |name: &str| v.get("output").and_then(|o| o.get(name));
    let s = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    let mut files = Vec::new();
    if let Some(u) = s(out("model_urls").and_then(|m| m.get("glb"))) {
        files.push(("model.glb", u));
    }
    if let Some(u) = s(out("rigged_character_glb_url")) {
        files.push(("rig.glb", u));
    }
    if let Some(u) = s(out("animation_glb_url")) {
        files.push(("clips.glb", u));
    }
    Task3d {
        status: v.get("status").and_then(Value::as_str).unwrap_or("PENDING").to_string(),
        progress: v.get("progress").and_then(Value::as_u64).unwrap_or(0) as u32,
        credits: v.get("consumed_credits").and_then(Value::as_u64).unwrap_or(0) as u32,
        error: v.get("task_error").and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or_default().to_string(),
        files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The task objects of Meshy's v2 documentation, shortened.
    #[test]
    fn a_task_is_read_from_the_task_object() {
        let running = json!({ "id": "t", "type": "image-to-3d", "status": "IN_PROGRESS", "progress": 42, "consumed_credits": 30, "task_error": null, "output": null });
        let t = model_task(&running);
        assert_eq!((t.status.as_str(), t.progress, t.credits, t.files.len()), ("IN_PROGRESS", 42, 30, 0));
        let model = json!({ "status": "SUCCEEDED", "progress": 100, "consumed_credits": 30, "output": { "model_urls": { "glb": "https://x/model.glb" }, "thumbnail_url": "https://x/p.png" } });
        assert_eq!(model_task(&model).files, vec![("model.glb", "https://x/model.glb".to_string())]);
        let rig = json!({ "status": "SUCCEEDED", "consumed_credits": 5, "output": { "rigged_character_glb_url": "https://x/rig.glb", "rigged_character_fbx_url": null, "basic_animations": {} } });
        assert_eq!(model_task(&rig).files, vec![("rig.glb", "https://x/rig.glb".to_string())]);
        let clips = json!({ "status": "SUCCEEDED", "consumed_credits": 15, "output": { "animation_glb_url": "https://x/a.glb", "animation_fbx_url": null } });
        assert_eq!(model_task(&clips).files, vec![("clips.glb", "https://x/a.glb".to_string())]);
        let failed = json!({ "status": "FAILED", "progress": 0, "consumed_credits": null, "task_error": { "type": "invalid_input", "code": "invalid_input", "message": "No valid objects found", "doc_url": null }, "output": null });
        let t = model_task(&failed);
        assert_eq!((t.status.as_str(), t.credits, t.error.as_str()), ("FAILED", 0, "No valid objects found"));
        let picture = json!({ "status": "SUCCEEDED", "progress": 100, "consumed_credits": 3, "output": { "image_urls": ["https://x/i.png"] } });
        let p = picture_task(&picture);
        assert_eq!((p.url.as_deref(), p.credits), (Some("https://x/i.png"), 3));
        assert_eq!(picture_task(&running).url, None);
    }

    #[test]
    fn a_refusal_says_what_meshy_said() {
        let unknown = r#"{"type":"invalid_request_error","code":"parameter_unknown","message":"Unknown parameter: hd_texture","doc_url":null}"#;
        assert_eq!(refusal(400, unknown, "starting a 3D task"), "starting a 3D task: HTTP 400 (parameter_unknown): Unknown parameter: hd_texture");
        assert!(refusal(429, r#"{"code":"pending_task_limit_reached","message":"limit"}"#, "x").contains("wait for one to finish"));
        assert!(refusal(429, r#"{"code":"rate_limit_exceeded","message":"slow"}"#, "x").contains("try again in a moment"));
        assert!(refusal(401, "{}", "x").contains("API key"));
        assert_eq!(refusal(500, "oops", "balance"), "balance: HTTP 500: oops");
    }
}
