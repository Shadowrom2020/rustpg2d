//! Barks: short lines in a speech bubble over a character's head ("Fresh bread!", "Cold
//! tonight...") that don't stop play, unlike dialogs. Said by the *Bark* action and `bark()`;
//! when, is up to the triggers (the hour, a zone near a stall, the weather). The bubble follows
//! the character, pops up and fades out; a character says one line at a time, and from a list of
//! lines never the one it said last. Lines are translated and expanded like dialog text. Not saved.

use std::collections::HashMap;

use gfx::prelude::*;

use super::emotions::Who;
use super::text::{draw_text, measure_text};
use super::Game;

/// Characters farther from the player than this (tiles) don't bark.
const HEARD_TILES: f32 = 12.0;

/// The pop at the start and the fade at the end (seconds).
const POP: f32 = 0.15;
const FADE: f32 = 0.4;

/// A line being said.
#[derive(Clone, Debug)]
pub(super) struct Bark {
    pub text: String,
    t: f32,
    seconds: f32,
}

impl Bark {
    fn alpha(&self) -> f32 {
        ((self.seconds - self.t) / FADE).clamp(0.0, 1.0)
    }

    fn scale(&self) -> f32 {
        if self.t >= POP {
            1.0
        } else {
            0.6 + 0.4 * self.t / POP
        }
    }
}

/// How long a line stays: `seconds`, or by its length (2 to 7 s).
pub(super) fn bark_seconds(text: &str, seconds: f32) -> f32 {
    if seconds > 0.0 {
        seconds
    } else {
        (1.6 + 0.06 * text.chars().count() as f32).clamp(2.0, 7.0)
    }
}

/// One of `lines` (empty ones don't count), the `r`-th of those that aren't `last` (all of
/// them when every line is `last`).
pub(super) fn pick_line<'a>(lines: &'a [String], last: Option<&str>, r: usize) -> Option<&'a str> {
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let fresh: Vec<&str> = lines.iter().copied().filter(|l| Some(*l) != last).collect();
    let pool = if fresh.is_empty() { &lines } else { &fresh };
    (!pool.is_empty()).then(|| pool[r % pool.len()])
}

/// `text` in lines no wider than `max` (pixels at `size`; `text::wrap`).
fn wrap(text: &str, size: f32, max: f32) -> Vec<String> {
    super::text::wrap(text, size, max)
}

/// Where a bubble wanted at `want` goes so it covers none of `taken` (the bubbles already placed, the HUD's parts)
/// and stays on the `screen`: the nearest free place, moved sideways as far as its tail (from `head`'s x, `tail`
/// wide to each side) stays under it, and up or down. `want` itself when there is none, or when the speaker is off the screen.
fn place(want: Rect, head: Vec2, tail: f32, taken: &[Rect], screen: Vec2) -> Rect {
    const GAP: f32 = 3.0;
    if head.x < 0.0 || head.y < 0.0 || head.x > screen.x || head.y > screen.y {
        return want;
    }
    let (left, right) = (head.x + tail - want.w, head.x - tail);
    let (mut xs, mut ys) = (vec![want.x, left, right, 0.0, screen.x - want.w], vec![want.y, 0.0]);
    for t in taken {
        xs.extend([t.x - want.w - GAP, t.right() + GAP]);
        ys.extend([t.y - want.h - GAP, t.bottom() + GAP]);
    }
    let mut best: Option<(f32, Rect)> = None;
    for &x in xs.iter().filter(|x| (left..=right).contains(*x) && **x >= 0.0 && **x + want.w <= screen.x) {
        for &y in ys.iter().filter(|y| **y >= 0.0 && **y + want.h <= screen.y) {
            let r = Rect::new(x, y, want.w, want.h);
            // (Up is better than down: down is over the speaker.)
            let far = (x - want.x).abs() + (want.y - y).max(0.0) + 2.0 * (y - want.y).max(0.0);
            if best.is_none_or(|(b, _)| far < b) && !taken.iter().any(|t| t.overlaps(&r)) {
                best = Some((far, r));
            }
        }
    }
    best.map_or(want, |(_, r)| r)
}

/// A bubble with its place, ready to be drawn.
struct Bubble {
    r: Rect,
    /// The speaker's head, where the tail points, and the tail's half width.
    head: Vec2,
    tail: f32,
    size: f32,
    pad: f32,
    line_h: f32,
    lines: Vec<String>,
    widths: Vec<f32>,
    alpha: f32,
}

/// Whether the tail of bubble `r` down to `head` (`tail` wide to each side at the bubble) would run over one of `others`.
fn tail_crosses(r: Rect, head: Vec2, tail: f32, others: impl Iterator<Item = Rect>) -> bool {
    let (top, bottom) = (r.bottom(), head.y);
    others.into_iter().any(|t| {
        // (Where the tail is at the other's top, or at its own: it only narrows on the way down.)
        let y = t.y.max(top);
        let half = tail * ((bottom - y) / (bottom - top).max(1.0)).clamp(0.0, 1.0);
        y < bottom && t.bottom() > top && t.x < head.x + half && t.right() > head.x - half
    })
}

/// Who said what last (uid; the player is `u32::MAX`), so a list of lines doesn't repeat.
pub(super) type LastBarks = HashMap<u32, String>;

impl Game {
    fn bark_key(&self, who: Who) -> u32 {
        match who {
            Who::Player => u32::MAX,
            Who::Entity(i) => self.loaded.entities[i].uid,
        }
    }

    /// `who` says one of `lines` (see [`pick_line`]); false without a line to say, or when the
    /// character is too far from the player to be seen (a bark is for passing by).
    pub(super) fn start_bark(&mut self, who: Who, lines: &[String], seconds: f32) -> bool {
        if let Who::Entity(i) = who {
            if self.loaded.entities[i].body.pos.distance(self.player.pos) > HEARD_TILES * self.ts() {
                return false;
            }
        }
        let key = self.bark_key(who);
        let Some(raw) = pick_line(lines, self.last_barks.get(&key).map(String::as_str), rand::gen_range(0, 1000)).map(str::to_string) else { return false };
        let text = self.world.expand_text(&raw);
        let b = Bark { seconds: bark_seconds(&text, seconds), text, t: 0.0 };
        match who {
            Who::Player => self.player_bark = Some(b),
            Who::Entity(i) => self.loaded.entities[i].bark = Some(Box::new(b)),
        }
        self.last_barks.insert(key, raw);
        true
    }

    pub(super) fn update_barks(&mut self, dt: f32) {
        let tick = |b: &mut Bark| {
            b.t += dt;
            b.t < b.seconds
        };
        if self.player_bark.as_mut().is_some_and(|b| !tick(b)) {
            self.player_bark = None;
        }
        for e in &mut self.loaded.entities {
            if e.bark.as_mut().is_some_and(|b| !tick(b)) {
                e.bark = None;
            }
        }
    }

    /// Whether the speech bubbles are drawn: not while the player has hidden the interface (H). A
    /// script or a cut-scene that hides it keeps them: the scene's people still speak.
    pub(super) fn barks_shown(&self) -> bool {
        !(self.ui_hidden && self.ui_hidden_by_key) || self.cutscene_active()
    }

    /// The speech bubbles (screen space, over the world; `cam` = the world's camera), each beside those already
    /// drawn and the HUD (as it stood last frame), so all can be read ([`place`]).
    pub(super) fn draw_barks(&self, cam: &Camera2D) {
        if !self.barks_shown() {
            return;
        }
        let _font = super::text::role(super::text::Role::Dialog);
        let ts = self.ts();
        // Screen pixels per world pixel.
        let _ = cam;
        let view = self.view();
        let scale = view.upright_scale();
        // Options › Accessibility: text size, high contrast (pure black on white, a thick rim).
        let (text, contrast) = (self.settings.text_scale(), super::ui::contrast());
        let screen = vec2(screen_width(), screen_height());
        let mut taken: Vec<Rect> = self.hud_seen.borrow().clone();
        let hud = taken.len();
        let mut bubbles = Vec::new();
        let mut put = |b: &Bark, feet: Vec2, height: f32, emote: bool| {
            let size = (0.36 * ts * scale * b.scale() * text).round().max(10.0);
            let lines = wrap(&b.text, size, 5.5 * ts * scale);
            let widths: Vec<f32> = lines.iter().map(|l| measure_text(l, None, size as u16, 1.0).width).collect();
            let w = widths.iter().copied().fold(0.0, f32::max);
            let (pad, line_h) = ((size * 0.35).round(), (size * 0.95).round());
            let (bw, bh) = (w + pad * 2.0, line_h * lines.len() as f32 + pad * 1.4);
            // Above the head, and above an emotion icon when one shows.
            let head = view.above(feet, height + self.head_base(feet) + if emote { 22.0 } else { 6.0 } * ts / 32.0);
            let tail = (size * 0.4).round();
            let r = place(Rect::new((head.x - bw / 2.0).round(), (head.y - tail - bh).round(), bw, bh), head, tail, &taken, screen);
            taken.push(r);
            bubbles.push(Bubble { r, head, tail, size, pad, line_h, lines, widths, alpha: b.alpha() });
        };
        if let Some(b) = &self.player_bark {
            let h = self.player_appearance().map_or(48.0, |a| self.character_frame_size(&a).1);
            put(b, self.player.pos, h, self.player_emote.is_some());
        }
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            if let Some(b) = &e.bark {
                let h = if !e.appearance.has_look() { 32.0 } else { self.character_frame_size(&e.appearance).1 };
                put(b, e.body.pos, h, e.emote.is_some());
            }
        }
        // (Drawn when all have their place: a tail leaves out what it would cross.)
        for (k, b) in bubbles.iter().enumerate() {
            let &Bubble { r, head, tail, size, pad, line_h, alpha, .. } = b;
            let (bw, bh) = (r.w, r.h);
            let (x, y) = (r.x.round(), r.y.round());
            let (paper, ink) = if contrast {
                (Color::new(1.0, 1.0, 1.0, alpha), Color::new(0.0, 0.0, 0.0, alpha))
            } else {
                (Color::new(0.98, 0.95, 0.86, 0.95 * alpha), Color::new(0.22, 0.15, 0.1, alpha))
            };
            let rim = if contrast { 2.0 } else { 1.0 };
            draw_rectangle(x - rim, y - rim, bw + 2.0 * rim, bh + 2.0 * rim, ink);
            draw_rectangle(x, y, bw, bh, paper);
            // (Its tail reaches down to the head from wherever it went; none when it is over the speaker, or when another
            // bubble stands between: the lowest of a stack has the tail.)
            if y + bh < head.y && !tail_crosses(r, head, tail, taken[hud..].iter().enumerate().filter(|(j, _)| *j != k).map(|(_, t)| *t)) {
                draw_triangle(vec2(head.x - tail, y + bh), vec2(head.x + tail, y + bh), vec2(head.x, head.y), paper);
                draw_line(head.x - tail, y + bh, head.x, head.y, 1.0, ink);
                draw_line(head.x + tail, y + bh, head.x, head.y, 1.0, ink);
            }
            for (k, (line, lw)) in b.lines.iter().zip(&b.widths).enumerate() {
                draw_text(line, (x + (bw - lw) / 2.0).round(), (y + pad * 0.7 + line_h * (k as f32 + 0.8)).round(), size, ink);
            }
        }
    }

    /// `barks=` for `status`: who:text.
    pub(super) fn barks_status(&self) -> Vec<String> {
        let mut out: Vec<String> = self.player_bark.iter().map(|b| format!("player:{}", b.text)).collect();
        out.extend(self.loaded.entities.iter().filter_map(|e| e.bark.as_ref().map(|b| format!("{}:{}", if e.name.is_empty() { &e.def } else { &e.name }, b.text))));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_stand_beside_each_other_and_the_hud() {
        let screen = vec2(1280.0, 720.0);
        let at = |x: f32, y: f32| (Rect::new(x - 60.0, y - 38.0, 120.0, 30.0), vec2(x, y));
        // Nothing in the way: over the head.
        let (a, head) = at(400.0, 300.0);
        assert_eq!(place(a, head, 8.0, &[], screen), a);
        // Three speakers side by side: none covers another, each still over its own speaker.
        let mut taken = Vec::new();
        for x in [400.0, 430.0, 460.0] {
            let (want, head) = at(x, 300.0);
            let r = place(want, head, 8.0, &taken, screen);
            assert!(!taken.iter().any(|t: &Rect| t.overlaps(&r)), "{r:?} over {taken:?}");
            assert!(r.x <= head.x - 8.0 && r.right() >= head.x + 8.0, "{r:?} not over {head}");
            taken.push(r);
        }
        // Stacked over one another: the lowest has its tail, one above a bubble that stands on its way none.
        let (low, high) = (Rect::new(340.0, 262.0, 120.0, 30.0), Rect::new(350.0, 229.0, 120.0, 30.0));
        assert!(!tail_crosses(low, vec2(400.0, 300.0), 8.0, [high].into_iter()));
        assert!(tail_crosses(high, vec2(410.0, 300.0), 8.0, [low].into_iter()));
        assert!(!tail_crosses(high, vec2(480.0, 300.0), 8.0, [low].into_iter()), "beside the lower one");
        // Under the clock: beside or below it, on the screen.
        let clock = Rect::new(1120.0, 0.0, 150.0, 66.0);
        let (want, head) = at(1200.0, 60.0);
        let r = place(want, head, 8.0, &[clock], screen);
        assert!(!r.overlaps(&clock) && r.right() <= screen.x && r.y >= 0.0, "{r:?}");
        // A speaker off the screen: left where it is.
        let (want, head) = at(1400.0, 60.0);
        assert_eq!(place(want, head, 8.0, &[clock], screen), want);
    }

    #[test]
    fn barks_pick_another_line_and_last_by_their_length() {
        let lines: Vec<String> = ["Fresh bread!", "", "Warm rolls!"].map(String::from).to_vec();
        for r in 0..6 {
            assert_eq!(pick_line(&lines, Some("Fresh bread!"), r), Some("Warm rolls!"));
        }
        assert_eq!(pick_line(&lines[..1], Some("Fresh bread!"), 3), Some("Fresh bread!"), "a single line repeats");
        assert_eq!(pick_line(&[String::new()], None, 0), None);
        assert_eq!(bark_seconds("Hi", 0.0), 2.0);
        assert_eq!(bark_seconds(&"a".repeat(500), 0.0), 7.0);
        assert_eq!(bark_seconds("Hi", 4.5), 4.5);
    }
}
