//! The map screen (M or the map button in the HUD): the current map drawn in ink on parchment
//! (`parchment.rs`) with the player and the ways to other maps. It pauses the game while open.
//! Scroll with the arrow keys or WASD, by dragging the map or the scrollbars, or with the mouse
//! (the wheel zooms at the pointer); the + and - keys zoom, Space centers on the player, M or Esc close.
//! On maps with fog of war only the explored tiles (`WorldState::explored`) are shown. The HUD's
//! minimaps are drawn the same way (the minimap plugin's key, N, hides and shows them).

use gfx::prelude::*;

use super::skin;

use super::input::{self, Act};
use super::{ui::panel, Game};
use crate::map::{Edge, ZoneKind};
use super::text::draw_text;

/// Zoom levels in screen pixels per tile.
const ZOOMS: [f32; 8] = [4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0];
/// The map opens whole, as large as it fits (in quarter pixels a tile), between these (a map
/// too large even at the least scrolls).
const MIN_OPEN_ZOOM: f32 = 4.0;
const MAX_OPEN_ZOOM: f32 = 48.0;
/// Keyboard scroll speed in screen pixels per second.
const KEY_SPEED: f32 = 700.0;
const MARGIN: f32 = 24.0;
const HEAD: f32 = 52.0;
const FOOT: f32 = 34.0;
const BAR: f32 = 10.0;
/// The paper round the map when the map screen opens (screen pixels a side).
const INK_MARGIN: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    /// Dragging the map: mouse start and view center at the start.
    Map(Vec2, Vec2),
    Horizontal,
    Vertical,
}

#[derive(Default)]
pub(super) struct WorldMap {
    open: bool,
    /// The map screen's picture is made again (it opened).
    pub(super) redraw: bool,
    /// Screen pixels per tile.
    pub(super) zoom: f32,
    /// Map position (in tiles) shown in the middle of the view.
    center: Vec2,
    drag: Option<Drag>,
    /// Fog of war: one pixel per tile, opaque where unexplored (`None` on maps without fog).
    pub(super) fog: Option<Texture2D>,
    /// What the fog texture shows: the map (name, size) and its explored tiles then. The
    /// texture is made again only when they differ.
    fog_of: Option<(String, u32, u32, Option<crate::fog::Explored>)>,
    /// When the fog texture was last made for the minimap (`get_time`).
    pub(super) fog_at: f64,
    /// The map drawn on parchment (`parchment.rs`): the map screen's picture, the minimap's, and
    /// the minimap's being drawn a few bands a frame.
    pub(super) ink_screen: Option<super::parchment::InkPicture>,
    pub(super) ink_mini: Option<super::parchment::InkPicture>,
    pub(super) ink_drawing: Option<super::parchment::InkPicture>,
    /// The minimap's picture of the map about to be entered: its CPU part being made beside the
    /// frame (`minipre.rs`), its picture on the card made in the fade-out (map, width, height).
    pub(super) pre: Option<super::minipre::Pending>,
    pub(super) target_ahead: Option<(String, u32, u32, RenderTarget)>,
    /// The key the map screen drew last (its rows' names; empty: none, it had no room or no
    /// symbols), for `status`.
    pub(super) key_drawn: std::cell::RefCell<Vec<String>>,
}

impl WorldMap {
    /// What its pictures take on the card (bytes; `RUSTPG_PERF`'s memory lines): the fog and the
    /// map drawn on parchment for the map screen and the minimap.
    pub(super) fn gpu_bytes(&self) -> usize {
        self.fog.as_ref().map_or(0, |t| t.bytes())
            + [&self.ink_screen, &self.ink_mini, &self.ink_drawing].iter().filter_map(|p| p.as_ref()).map(|p| p.rt.texture.bytes()).sum::<usize>()
            + self.target_ahead.as_ref().map_or(0, |t| t.3.texture.bytes())
    }
}

/// Bands of the map's picture drawn a frame while it is made for a minimap (the Wilds, 1,024 x
/// 1,024 tiles, has 32 bands).
pub(super) const PICTURE_BANDS_A_FRAME: u32 = 3;

/// Buttons in the map screen's header.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Close,
    ZoomIn,
    ZoomOut,
    Center,
}

const BUTTONS: [Button; 4] = [Button::Close, Button::ZoomIn, Button::ZoomOut, Button::Center];

fn panel_rect() -> Rect {
    Rect::new(MARGIN, MARGIN, (screen_width() - 2.0 * MARGIN).max(200.0), (screen_height() - 2.0 * MARGIN).max(200.0))
}

/// The area the map is drawn in.
fn view_rect() -> Rect {
    let p = panel_rect();
    Rect::new(p.x + 12.0, p.y + HEAD, p.w - 24.0 - BAR - 4.0, p.h - HEAD - FOOT - BAR - 4.0)
}

fn button_rect(b: Button) -> Rect {
    let p = panel_rect();
    let k = BUTTONS.iter().position(|x| *x == b).unwrap_or(0) as f32;
    let w = if b == Button::Center { 92.0 } else { 30.0 };
    // Right to left: close, +, -, Center.
    let right = p.right() - 12.0 - k * 38.0 - if k >= 3.0 { 62.0 } else { 0.0 };
    Rect::new(right - w, p.y + 12.0, w, 30.0)
}

/// A map's fog of war as a picture, one pixel per tile: opaque where unexplored, clear where
/// explored (the fog shader of `parchment.rs` draws the paper by its opacity).
fn fog_image(width: u32, height: u32, explored: Option<&crate::fog::Explored>) -> Image {
    let mut bytes = vec![0u8; width as usize * height as usize * 4];
    for y in 0..height {
        let row = &mut bytes[(y * width) as usize * 4..][..width as usize * 4];
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = x as u32;
            if explored.is_some_and(|e| e.get(x as i32, y as i32)) {
                continue;
            }
            let n = ((x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)) % 1000) as f32 / 1000.0;
            let v = 0.13 + n * 0.035;
            let grey = (v * 255.0) as u8;
            *px = [grey, grey, ((v + 0.03) * 255.0) as u8, 255];
        }
    }
    Image { bytes, width: width as u16, height: height as u16 }
}

/// Scrollbar tracks below and right of the view.
fn bar_tracks() -> (Rect, Rect) {
    let v = view_rect();
    (Rect::new(v.x, v.bottom() + 4.0, v.w, BAR), Rect::new(v.right() + 4.0, v.y, BAR, v.h))
}

impl Game {
    pub(super) fn world_map_open(&self) -> bool {
        self.worldmap.open
    }

    /// Closes the map screen (the travel screen opens over it).
    pub(super) fn worldmap_close(&mut self) {
        self.worldmap.open = false;
        self.worldmap.drag = None;
    }

    /// Opens the map screen centered on the player (M, the HUD button).
    pub(super) fn open_world_map(&mut self) {
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let v = view_rect();
        // The whole map as large as it fits, a little paper round its rule (+ / - then step
        // through the zoom levels; the cartouche and the compass may lie over blank corners).
        let zoom = crate::mapdraw::opening_zoom(mw, mh, v.w, v.h, INK_MARGIN, MIN_OPEN_ZOOM, MAX_OPEN_ZOOM);
        self.reveal_fog();
        let center = self.player.pos / self.ts();
        let wm = &mut self.worldmap;
        wm.open = true;
        wm.redraw = true;
        wm.zoom = zoom;
        wm.drag = None;
        wm.center = center;
        self.clamp_map_center();
        self.audio.play(&self.project.config.sfx.open_container);
    }

    /// Fog of war: marks the tiles around the player as explored (every frame on fog maps).
    pub(super) fn reveal_fog(&mut self) {
        let m = &self.loaded.map;
        if !m.fog || self.on_title() {
            return;
        }
        let (w, h) = (m.width, m.height);
        let p = self.player.pos / self.ts();
        let e = self.world.explored.entry(m.name.clone()).or_insert_with(|| crate::fog::Explored::new(w, h));
        if e.size() != (w, h) {
            *e = e.resized(w, h);
        }
        e.reveal(p.x, p.y - 0.3, crate::fog::REVEAL_RADIUS);
    }

    /// Middle (in tiles) of the explored part of `r` (in tiles); `None` if none of it is
    /// explored. On maps without fog of war: the middle of `r`.
    pub(super) fn explored_center(&self, r: Rect) -> Option<Vec2> {
        if !self.loaded.map.fog {
            return Some(r.center());
        }
        let e = self.world.explored.get(&self.loaded.map.name)?;
        let (x0, y0) = (r.x.floor() as i32, r.y.floor() as i32);
        let (x1, y1) = ((r.x + r.w).ceil() as i32, (r.y + r.h).ceil() as i32);
        let (mut sum, mut n) = (Vec2::ZERO, 0.0);
        for y in y0..y1.max(y0 + 1) {
            for x in x0..x1.max(x0 + 1) {
                if e.get(x, y) {
                    sum += vec2(x as f32 + 0.5, y as f32 + 0.5);
                    n += 1.0;
                }
            }
        }
        (n > 0.0).then(|| sum / n)
    }

    /// Brings the fog texture of the current map up to date (none without fog of war). Painting
    /// a big map's fog takes milliseconds, so it happens only when the explored tiles changed,
    /// into the texture there is.
    pub(super) fn refresh_fog(&mut self) {
        let m = &self.loaded.map;
        if !m.fog {
            (self.worldmap.fog, self.worldmap.fog_of) = (None, None);
            return;
        }
        let explored = self.world.explored.get(&m.name);
        let same = self.worldmap.fog.is_some() && self.worldmap.fog_of.as_ref().is_some_and(|(name, w, h, e)| *name == m.name && (*w, *h) == (m.width, m.height) && e.as_ref() == explored);
        if same {
            return;
        }
        let img = fog_image(m.width, m.height, explored);
        match &self.worldmap.fog {
            Some(t) if t.size() == vec2(m.width as f32, m.height as f32) => t.update(&img),
            _ => {
                let t = Texture2D::from_image(&img);
                // Soft edges between explored and unexplored tiles.
                t.set_filter(FilterMode::Linear);
                self.worldmap.fog = Some(t);
            }
        }
        self.worldmap.fog_of = Some((m.name.clone(), m.width, m.height, explored.cloned()));
    }

    /// Keeps the view on the map; an axis that fits completely is centered.
    fn clamp_map_center(&mut self) {
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let v = view_rect();
        let wm = &mut self.worldmap;
        let axis = |c: f32, size: f32, view: f32| {
            let half = view / wm.zoom / 2.0;
            if size <= 2.0 * half {
                size / 2.0
            } else {
                c.clamp(half, size - half)
            }
        };
        wm.center = vec2(axis(wm.center.x, mw, v.w), axis(wm.center.y, mh, v.h));
    }

    fn zoom_map(&mut self, dir: i32) {
        let wm = &mut self.worldmap;
        // The opening zoom may lie between two levels: step to the next one in that direction.
        wm.zoom = if dir > 0 {
            ZOOMS.iter().copied().find(|z| *z > wm.zoom + 0.01).unwrap_or(ZOOMS[ZOOMS.len() - 1])
        } else {
            ZOOMS.iter().rev().copied().find(|z| *z < wm.zoom - 0.01).unwrap_or(ZOOMS[0])
        };
        self.clamp_map_center();
    }

    /// Screen position of a map tile in the map screen.
    pub(super) fn map_to_screen(&self, tile: Vec2) -> Vec2 {
        let v = view_rect();
        v.center() + (tile - self.worldmap.center) * self.worldmap.zoom
    }

    /// Scrollbar thumbs (horizontal, vertical); `None` where everything is visible.
    fn bar_thumbs(&self) -> (Option<Rect>, Option<Rect>) {
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let v = view_rect();
        let (th, tv) = bar_tracks();
        let z = self.worldmap.zoom;
        let c = self.worldmap.center;
        let hor = (mw * z > v.w).then(|| {
            let len = th.w * v.w / (mw * z);
            let start = (c.x - v.w / z / 2.0) / mw * th.w;
            Rect::new(th.x + start, th.y, len, th.h)
        });
        let ver = (mh * z > v.h).then(|| {
            let len = tv.h * v.h / (mh * z);
            let start = (c.y - v.h / z / 2.0) / mh * tv.h;
            Rect::new(tv.x, tv.y + start, tv.w, len)
        });
        (hor, ver)
    }

    /// Handles M (open / close) and the open map screen. Returns true while the map screen is
    /// open (the game is paused then).
    pub(super) fn update_world_map(&mut self, dt: f32) -> bool {
        if !self.worldmap.open {
            let can_open = !self.on_title()
                && !self.runner.busy()
                && matches!(self.fade, super::Fade::None)
                && !self.ui.dialog_open()
                && !self.inventory_open()
                && self.game_over.is_none()
                && !self.aiming()
                && !self.travel_open();
            if can_open && input::act_pressed(Act::Map) {
                if self.menu_allowed("map") {
                    self.open_world_map();
                }
                return true;
            }
            return false;
        }
        let m = input::mouse_pos();
        let click = input::mouse_pressed(MouseButton::Left);
        if input::any_act_pressed(&[Act::Map, Act::Cancel]) || (click && button_rect(Button::Close).contains(m)) {
            self.worldmap.open = false;
            self.worldmap.drag = None;
            return true;
        }
        // Zoom: + / - keys and buttons.
        if input::act_pressed(Act::ZoomIn) || (click && button_rect(Button::ZoomIn).contains(m)) {
            self.zoom_map(1);
        }
        if input::act_pressed(Act::ZoomOut) || (click && button_rect(Button::ZoomOut).contains(m)) {
            self.zoom_map(-1);
        }
        if input::act_pressed(Act::MapCenter) || (click && button_rect(Button::Center).contains(m)) {
            self.worldmap.center = self.player.pos / self.ts();
        }
        // Keyboard scrolling.
        let mut dir = Vec2::ZERO;
        if input::act_down(Act::Left) {
            dir.x -= 1.0;
        }
        if input::act_down(Act::Right) {
            dir.x += 1.0;
        }
        if input::act_down(Act::Up) {
            dir.y -= 1.0;
        }
        if input::act_down(Act::Down) {
            dir.y += 1.0;
        }
        let zoom = self.worldmap.zoom;
        self.worldmap.center += dir * KEY_SPEED * dt / zoom;
        // Mouse wheel: zooms a step, the spot under the pointer staying under it.
        let wheel = input::wheel();
        if wheel != 0.0 {
            let v = view_rect();
            let at = if v.contains(m) { m } else { v.center() };
            let spot = self.worldmap.center + (at - v.center()) / zoom;
            self.zoom_map(if wheel > 0.0 { 1 } else { -1 });
            self.worldmap.center = spot - (at - v.center()) / self.worldmap.zoom;
            self.clamp_map_center();
        }
        // Dragging the map or a scrollbar.
        let (th, tv) = bar_tracks();
        if click {
            let (hor, ver) = self.bar_thumbs();
            self.worldmap.drag = if hor.is_some() && th.contains(m) {
                Some(Drag::Horizontal)
            } else if ver.is_some() && tv.contains(m) {
                Some(Drag::Vertical)
            } else if view_rect().contains(m) {
                Some(Drag::Map(m, self.worldmap.center))
            } else {
                None
            };
        }
        if !input::mouse_down(MouseButton::Left) {
            self.worldmap.drag = None;
        }
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        match self.worldmap.drag {
            Some(Drag::Map(start, c)) => self.worldmap.center = c - (m - start) / zoom,
            // A scrollbar puts the thumb's middle under the mouse.
            Some(Drag::Horizontal) => self.worldmap.center.x = (m.x - th.x) / th.w * mw,
            Some(Drag::Vertical) => self.worldmap.center.y = (m.y - tv.y) / tv.h * mh,
            None => {}
        }
        self.clamp_map_center();
        true
    }

    /// Before drawing (with no camera set): the picture and fog the HUD's minimaps need — the
    /// picture once per map, a few bands a frame ([`PICTURE_BANDS_A_FRAME`]; the minimap shows
    /// once it is whole), the fog once a second.
    pub(super) fn prepare_minimap(&mut self) {
        if self.on_title() || self.minimap_element().is_none() || self.loaded.map.name.is_empty() {
            return;
        }
        let look = super::parchment::look();
        self.prepare_ink_minimap(&look);
        if get_time() - self.worldmap.fog_at > 1.0 {
            let _t = crate::perf::span("minimap_fog");
            self.refresh_fog();
            self.worldmap.fog_at = get_time();
        }
    }

    /// A minimap HUD element: `r` on the screen showing `tiles` tiles across around the player
    /// (kept inside the map; a small map whole), with the fog of war, the quests' flags and the
    /// player's pin (not drawn while its flag hides it: `HudElement::hide_flag`).
    pub(super) fn draw_minimap(&self, r: Rect, tiles: f32) {
        self.draw_ink_minimap(&super::parchment::look(), r, tiles);
    }

    /// Starts making the minimap's picture of map `map` (about to be entered, or entered at the
    /// start) beside the frame, when the HUD shows a minimap: its CPU part on a thread,
    /// its picture on the card now (`minipre.rs`).
    pub(super) fn start_minimap_pre(&mut self, map: &crate::map::Map) {
        let Some((side, tiles)) = self.minimap_element() else { return };
        if self.on_title() || map.name.is_empty() {
            return;
        }
        let watch = crate::perf::Watch::start();
        let ts = self.ts();
        let (mw, mh) = (map.width.max(1) as f32, map.height.max(1) as f32);
        let (shown, _) = crate::mapdraw::minimap_view(side, tiles, Vec2::ZERO, mw, mh, true);
        let ppt = super::parchment::picture_ppt(shown, mw, mh);
        let db = &self.project.db;
        // The props it places as they will stand (`build_placed`: what changed in this game).
        let placed: Vec<(String, Vec2, u8)> = map
            .entities
            .iter()
            .filter(|e| e.kind == crate::entity::EntityKind::Prop && !self.world.is_companion(&map.name, e.uid))
            .filter_map(|e| {
                let st = self.world.entity_state(&map.name, e.uid);
                st.map_or(e.active, |s| s.active).then(|| (e.def.clone(), st.map_or(vec2(e.x, e.y), |s| vec2(s.x, s.y)), crate::decor::facing_turn(st.map_or(e.facing, |s| s.facing))))
            })
            .collect();
        let looks = map.decor_defs.iter().chain(placed.iter().map(|(d, ..)| d)).filter_map(|id| Some((id.clone(), crate::mapdraw::PropLook::of(db.prop(id)?)))).collect();
        let ask = super::minipre::Ask { shown, ppt, spacing: super::parchment::tree_spacing(shown, true, ts), ts, looks, kinds: crate::mapdraw::slot_kinds(map, db), placed };
        self.worldmap.pre = super::minipre::start(map, ask);
        let (w, h) = ((mw * ppt).ceil() as u32, (mh * ppt).ceil() as u32);
        self.worldmap.target_ahead = Some((map.name.clone(), w, h, render_target(w, h)));
        crate::perf::step("map", "minimap_ahead", watch.total(), &format!("map={}", map.name));
    }

    /// What was made beside the frame of map `name`'s minimap picture at `shown` pixels a tile.
    pub(super) fn minimap_pre(&mut self, name: &str, shown: f32) -> super::minipre::Got {
        use super::minipre::Got;
        match self.worldmap.pre.take() {
            Some(p) if p.map != name => {
                // (Another map's: the one about to be entered.)
                self.worldmap.pre = Some(p);
                Got::None
            }
            Some(p) if p.shown != shown => Got::None,
            Some(p) if !p.done() => {
                self.worldmap.pre = Some(p);
                Got::Waiting
            }
            Some(p) => p.take().map_or(Got::None, Got::Made),
            None => Got::None,
        }
    }

    /// Exits to other maps: (rect in tiles, target map).
    pub(super) fn map_exits(&self) -> Vec<(Rect, String)> {
        let m = &self.loaded.map;
        let mut out: Vec<(Rect, String)> = m
            .zones
            .iter()
            .filter_map(|z| match &z.kind {
                ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. } => Some((z.pixel_rect(1.0), target_map.clone())),
                _ => None,
            })
            .collect();
        for e in Edge::ALL {
            if let (Some(link), Some(r)) = (m.edges.get(e), m.edges.strip_rect(e, m.width, m.height, 1.0)) {
                out.push((r, link.target_map.clone()));
            }
        }
        out
    }

    pub(super) fn draw_world_map(&mut self) {
        if !self.worldmap.open {
            return;
        }
        let look = super::parchment::look();
        self.prepare_ink_screen(&look);
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.6));
        let p = panel_rect();
        panel(p.x, p.y, p.w, p.h);
        let title = format!("Map - {}", self.map_title(&self.loaded.map.name));
        draw_text(&title, p.x + 16.0, p.y + 36.0, 30.0, skin::highlight());
        let mouse = input::mouse_pos();
        self.draw_ink_view(&look, view_rect(), mouse);
        self.draw_map_chrome(p, mouse);
    }
    /// The map screen's scrollbars, header buttons and help line.
    fn draw_map_chrome(&self, p: Rect, mouse: Vec2) {
        // Scrollbars.
        let (th, tv) = bar_tracks();
        let (hor, ver) = self.bar_thumbs();
        for (track, thumb, axis) in [(th, hor, Drag::Horizontal), (tv, ver, Drag::Vertical)] {
            let Some(t) = thumb else { continue };
            draw_rectangle(track.x, track.y, track.w, track.h, Color::new(1.0, 1.0, 1.0, 0.08));
            let hot = self.worldmap.drag == Some(axis) || track.contains(mouse);
            draw_rectangle(t.x, t.y, t.w, t.h, if hot { skin::highlight() } else { skin::line(0.7) });
        }

        // Header buttons.
        for b in BUTTONS {
            let r = button_rect(b);
            let hot = r.contains(mouse);
            if !skin::button_picture(r, hot) {
                draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(hot, Color::new(1.0, 1.0, 1.0, if hot { 0.18 } else { 0.06 })));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, skin::line(1.0));
            }
            let c = r.center();
            match b {
                Button::Close => {
                    draw_line(c.x - 7.0, c.y - 7.0, c.x + 7.0, c.y + 7.0, 2.0, skin::normal());
                    draw_line(c.x + 7.0, c.y - 7.0, c.x - 7.0, c.y + 7.0, 2.0, skin::normal());
                }
                Button::ZoomIn | Button::ZoomOut => {
                    draw_line(c.x - 7.0, c.y, c.x + 7.0, c.y, 2.0, skin::normal());
                    if b == Button::ZoomIn {
                        draw_line(c.x, c.y - 7.0, c.x, c.y + 7.0, 2.0, skin::normal());
                    }
                }
                Button::Center => {
                    // (Smaller when the translation is wider than the button: "Zentrieren".)
                    let t = crate::lang::tr_ui("Center");
                    let size = super::text::fit_size(&t, 20.0, r.w - 8.0, 12.0);
                    let tw = super::text::measure_plain(&t, size).width;
                    super::text::draw_plain(&t, c.x - tw / 2.0, c.y + size * 0.3, size, skin::normal());
                }
            }
        }
        super::hints::draw_hint_in(
            "Arrows / WASD or drag: scroll   Wheel, {key:zoom_in} / {key:zoom_out}: zoom   {key:map_center}: center on you   {key:map} / {key:cancel}: close",
            p.x + 16.0,
            skin::hint_baseline(p.bottom()),
            16.0,
            p.w - 32.0,
            skin::disabled(),
        );
    }

    /// A map's name for the player: "dark_forest" -> "Dark forest".
    /// A map's title in the current language (`ProjectConfig::map_titles`).
    pub(super) fn map_title(&self, name: &str) -> String {
        crate::lang::tr(&self.project.config.map_title(name))
    }

    /// Screen position of a map screen button ("close", "zoomin", "zoomout", "center") for
    /// automated play-throughs; `None` while the map screen is closed.
    pub fn world_map_button_pos(&self, name: &str) -> Option<Vec2> {
        let b = match name {
            "close" => Button::Close,
            "zoomin" => Button::ZoomIn,
            "zoomout" => Button::ZoomOut,
            "center" => Button::Center,
            _ => return None,
        };
        self.worldmap.open.then(|| button_rect(b).center())
    }

    /// Map screen state for `Game::status()`.
    pub(super) fn world_map_status(&self) -> String {
        let wm = &self.worldmap;
        if !wm.open {
            return "closed".into();
        }
        let explored = self.world.explored.get(&self.loaded.map.name).map_or(0, |e| e.count());
        let key = wm.key_drawn.borrow();
        format!("open zoom={} center={:.1},{:.1} fog={} explored={explored} key={}", wm.zoom, wm.center.x, wm.center.y, self.loaded.map.fog, if key.is_empty() { "-".to_string() } else { key.join(",") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fog_picture_is_opaque_where_unexplored() {
        let mut explored = crate::fog::Explored::new(6, 4);
        explored.reveal(1.5, 1.5, 1.0);
        let img = fog_image(6, 4, Some(&explored));
        assert_eq!((img.width, img.height, img.bytes.len()), (6, 4, 6 * 4 * 4));
        for y in 0..4 {
            for x in 0..6 {
                let px = &img.bytes[(y * 6 + x) * 4..][..4];
                if explored.get(x as i32, y as i32) {
                    assert_eq!(px, [0, 0, 0, 0], "explored tile {x},{y} is clear");
                } else {
                    // (As `Color::new(v, v, v + 0.03, 1.0)` of v in 0.13..0.165 comes out in bytes.)
                    assert!(px[3] == 255 && (33..=42).contains(&px[0]) && px[0] == px[1] && px[2] > px[0], "fog at {x},{y}: {px:?}");
                }
            }
        }
        assert!(explored.count() > 0 && explored.count() < 24);
        // Never explored: fog everywhere.
        assert!(fog_image(6, 4, None).bytes.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
    }
}
