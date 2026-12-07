//! Hint lines that name the player's keys. A hint is a template with action tokens,
//! `"{key:cancel}: close"`: translated as a whole (`lang::tr_ui`), then every token is drawn as
//! the action's first key ("Esc"). Content texts use the same tokens ([`key_text`],
//! `WorldState::expand_text`).

use gfx::prelude::*;

use super::input::{self, Act};

/// The action an `{key:ID}` token names (`interact` is *confirm*).
fn token_act(id: &str) -> Option<Act> {
    match id.trim() {
        "interact" | "talk" => Some(Act::Confirm),
        id => Act::from_id(id),
    }
}

/// What an action is pressed with now, as text: its first key ("E"; "-" without one). None for an
/// unknown action.
pub fn key_text(act_id: &str) -> Option<String> {
    let a = token_act(act_id)?;
    // The name in the current language ("Leertaste").
    Some(input::keys_of(a).first().map_or_else(|| "-".to_string(), |k| crate::lang::tr_ui(&input::key_label(*k)).to_string()))
}

/// A text with its `{key:ACTION}` tokens as plain key names (item descriptions, which
/// don't go through `WorldState::expand_text`).
pub fn expand_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("{key:") {
        let Some(j) = rest[i..].find('}') else { break };
        out.push_str(&rest[..i]);
        match key_text(&rest[i + 5..i + j]) {
            Some(k) => out.push_str(&k),
            None => out.push_str(&rest[i..i + j + 1]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

/// A hint template, translated, with its tokens as key names: the pieces of the line.
fn segments(template: &str) -> Vec<String> {
    let text = crate::lang::tr_ui(template).to_string();
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("{key:") {
        let Some(j) = rest[i..].find('}') else { break };
        out.push(rest[..i].to_string());
        let id = &rest[i + 5..i + j];
        match token_act(id) {
            Some(_) => out.push(key_text(id).unwrap_or_default()),
            None => out.push(rest[i..i + j + 1].to_string()),
        }
        rest = &rest[i + j + 1..];
    }
    out.push(rest.to_string());
    out.retain(|t| !t.is_empty());
    out
}

/// The hint as plain text, e.g. for logs and tests.
pub fn hint_text(template: &str) -> String {
    segments(template).concat()
}

/// Width of a hint line at `size`.
pub fn measure_hint(template: &str, size: f32) -> f32 {
    segs_width(&segments(template), size)
}

fn segs_width(segs: &[String], size: f32) -> f32 {
    segs.iter().map(|t| super::text::measure_plain(t, size).width).sum()
}

fn draw_segs(segs: &[String], x: f32, y: f32, size: f32, color: Color) -> f32 {
    let mut cx = x;
    for t in segs {
        cx += super::text::draw_plain(t, cx, y, size, color).width;
    }
    cx - x
}

/// The parts of a hint between its " · " separators, put into lines no wider than `width` at
/// `size` (a part wider than that gets a line of its own).
fn hint_lines(segs: Vec<String>, size: f32, width: f32) -> Vec<Vec<String>> {
    // Parts are split by " · " (or by wide gaps in hints written that way).
    let has = |sep: &str| segs.iter().any(|t| t.contains(sep));
    let sep = [" · ", "  -  "].into_iter().find(|s| has(s)).unwrap_or("   ");
    let mut parts: Vec<Vec<String>> = vec![Vec::new()];
    for t in segs {
        for (k, piece) in t.split(sep).enumerate() {
            if k > 0 {
                parts.push(Vec::new());
            }
            // (Only a new part loses its leading spaces: the text after a key keeps its gap.)
            let piece = if k > 0 { piece.trim_start() } else { piece };
            if !piece.is_empty() {
                parts.last_mut().unwrap().push(piece.to_string());
            }
        }
    }
    parts.retain(|p| !p.is_empty());
    let mut lines: Vec<Vec<String>> = Vec::new();
    for part in parts {
        if let Some(line) = lines.last_mut() {
            let mut joined = line.clone();
            joined.push(sep.to_string());
            joined.extend(part.iter().cloned());
            if segs_width(&joined, size) <= width {
                *line = joined;
                continue;
            }
        }
        lines.push(part);
    }
    lines
}

/// Draws a hint line into `width` pixels, its last line's baseline at `y`: as [`draw_hint`] when
/// it fits, else smaller (down to 70 % of `size`), else in lines broken between its " · "
/// parts, the first lines above. Returns how many lines it took.
pub fn draw_hint_in(template: &str, x: f32, y: f32, size: f32, width: f32, color: Color) -> usize {
    let segs = segments(template);
    if segs_width(&segs, size) <= width {
        draw_segs(&segs, x, y, size, color);
        return 1;
    }
    let min = (size * 0.7).floor().max(10.0);
    let mut s = size.floor();
    while s > min {
        s -= 1.0;
        if segs_width(&segs, s) <= width {
            draw_segs(&segs, x, y, s, color);
            return 1;
        }
    }
    let lines = hint_lines(segs, s, width);
    let step = (s * 1.15).round();
    let n = lines.len();
    for (k, line) in lines.iter().enumerate() {
        draw_segs(line, x, y - (n - 1 - k) as f32 * step, s, color);
    }
    n
}

/// How many lines [`draw_hint_in`] needs for `template` in `width` (1, or 2+ when it wraps).
pub fn hint_lines_in(template: &str, size: f32, width: f32) -> usize {
    let segs = segments(template);
    let min = (size * 0.7).floor().max(10.0);
    let mut s = size.floor();
    if segs_width(&segs, s) <= width {
        return 1;
    }
    while s > min {
        s -= 1.0;
        if segs_width(&segs, s) <= width {
            return 1;
        }
    }
    hint_lines(segs, s, width).len()
}

/// Draws a hint line with its text baseline at `y`; returns its width.
pub fn draw_hint(template: &str, x: f32, y: f32, size: f32, color: Color) -> f32 {
    draw_segs(&segments(template), x, y, size, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_name_the_keys() {
        // The first key of each action.
        assert_eq!(hint_text("{key:confirm}: use · {key:cancel}: close"), "E: use · Esc: close");
        assert_eq!(hint_text("{key:interact}"), "E");
        assert_eq!(hint_text("{key:nonsense} stays"), "{key:nonsense} stays");
        assert_eq!(key_text("journal").as_deref(), Some("J"));
        assert_eq!(key_text("nonsense"), None);
    }
}
