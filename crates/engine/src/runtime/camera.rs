//! *Camera*: pans and zooms the game camera to a tile, a character it then follows, or back to
//! the player, over some seconds with an easing. The camera stays where an event put it while
//! the event (or cut-scene) runs; once it is over and the last move has arrived, it glides back
//! to the player. Not saved; a map change returns it at once. In a fight the camera goes to the party member whose
//! turn the player plays, follows it through its turn and comes back to the hero after it (0.44).

use gfx::prelude::*;

use crate::camera::CameraAim;
use crate::pictures::Easing;

use super::Game;

/// How long the camera takes to come back to the player by itself.
const RETURN_SECONDS: f32 = 0.8;
/// How long it takes to glide to the party member whose turn it is (and back to the hero after it).
const TURN_SECONDS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Aim {
    Player,
    /// A point of the map (pixels).
    Point(Vec2),
    /// A placed entity (uid), followed.
    Entity(u32),
}

pub(super) struct CamMove {
    from: Vec2,
    from_zoom: f32,
    aim: Aim,
    zoom: f32,
    t: f32,
    seconds: f32,
    easing: Easing,
    /// A fight's move to whose turn it is ([`Game::turn_aim`]), not an event's: it follows the turns.
    turn: bool,
}

impl Game {
    /// Where the camera looks when nothing moved it: just above the player's feet.
    fn player_focus(&self) -> Vec2 {
        // (A member walked alone: on it, `walking.rs`.)
        if let Some(p) = self.walked_focus() {
            return p;
        }
        // (At the bottom of a chasm halfway down to the hero: the hero drawn down there and the
        // chasm's opening both in view, however deep it is.)
        vec2(self.player().pos.x, self.player().pos.y - 8.0) + crate::decks::lift(-self.chasm_sink(super::who::Who::HERO) / 2.0)
    }

    fn aim_point(&self, aim: Aim) -> Vec2 {
        match aim {
            Aim::Player => self.player_focus(),
            Aim::Point(p) => p,
            Aim::Entity(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map_or_else(|| self.player_focus(), |e| vec2(e.body.pos.x, e.body.pos.y - 8.0)),
        }
    }

    /// The point the camera looks at and its zoom (1 = usual) this frame.
    pub(super) fn camera_focus(&self) -> (Vec2, f32) {
        match &self.cam {
            None => (self.player_focus(), 1.0),
            Some(c) => {
                let k = if c.seconds <= 0.0 { 1.0 } else { c.easing.apply((c.t / c.seconds).clamp(0.0, 1.0)) };
                (c.from.lerp(self.aim_point(c.aim), k), c.from_zoom + (c.zoom - c.from_zoom) * k)
            }
        }
    }

    /// The largest zoom the camera shows on its way now (where it starts or where it ends; 1 without
    /// a camera of a cut-scene): the texture detail it needs (`render::detail`) is asked for once.
    pub(super) fn camera_zoom_most(&self) -> f32 {
        self.cam.as_ref().map_or(1.0, |c| c.zoom.max(c.from_zoom))
    }

    /// *Camera*: false when its character isn't on the map (the camera stays).
    pub(super) fn start_camera(&mut self, aim: &CameraAim, owner: Option<u32>, seconds: f32, easing: Easing, zoom: f32) -> bool {
        let aim = match aim {
            CameraAim::Player => Aim::Player,
            CameraAim::Tile { x, y } => {
                let ts = self.ts();
                Aim::Point(vec2((*x as f32 + 0.5) * ts, (*y as f32 + 0.5) * ts))
            }
            CameraAim::Follow { target } if target == "player" => Aim::Player,
            CameraAim::Follow { target } => match self.entity_index(target, owner) {
                Some(i) => Aim::Entity(self.loaded.entities[i].uid),
                None => {
                    crate::say!(Camera, "Camera: no character '{target}' here");
                    return false;
                }
            },
        };
        self.move_camera(aim, seconds, easing, zoom);
        true
    }

    fn move_camera(&mut self, aim: Aim, seconds: f32, easing: Easing, zoom: f32) {
        let (from, from_zoom) = self.camera_focus();
        self.cam = Some(CamMove { from, from_zoom, aim, zoom: if zoom > 0.0 { zoom.clamp(0.25, 4.0) } else { 1.0 }, t: 0.0, seconds: seconds.max(0.0), easing, turn: false });
    }

    /// Where the camera rests when no event moves it: on the party member whose turn the player plays in a fight,
    /// else on the hero.
    fn turn_aim(&self) -> Aim {
        self.played_member().map_or(Aim::Player, Aim::Entity)
    }

    /// A glide to `aim` that follows the fight's turns (`CamMove::turn`).
    fn turn_camera(&mut self, aim: Aim, seconds: f32) {
        self.move_camera(aim, seconds, Easing::InOut, 1.0);
        if let Some(c) = &mut self.cam {
            c.turn = true;
        }
    }

    /// Advances the move; hands the camera back to the player (or the member whose turn it is) once the event that
    /// moved it is over (and the move has arrived), and forgets it when it is back on the hero. In a fight it glides
    /// to the party member whose turn the player plays and back to the hero after it.
    pub(super) fn update_camera(&mut self, dt: f32) {
        let want = self.turn_aim();
        let Some(c) = &mut self.cam else {
            if want != Aim::Player {
                self.turn_camera(want, TURN_SECONDS);
            }
            return;
        };
        c.t += dt;
        let arrived = c.t >= c.seconds;
        let home = c.aim == Aim::Player && (c.zoom - 1.0).abs() < 0.001;
        if c.turn {
            // (Whose turn changed: on to the next one; back on the hero: done.)
            if c.aim != want {
                self.turn_camera(want, TURN_SECONDS);
            } else if arrived && home {
                self.cam = None;
            }
        } else if arrived && home && want == Aim::Player {
            self.cam = None;
        } else if arrived && !self.events.runner.busy() && !self.cutscene_active() && !(home && want == Aim::Player) {
            let seconds = if want == Aim::Player { RETURN_SECONDS } else { TURN_SECONDS };
            self.turn_camera(want, seconds);
        }
    }

    /// Back on the player at once (a new map, loading).
    pub(super) fn reset_camera(&mut self) {
        self.cam = None;
    }

    /// For `status()`: `player` (`follow:NAME` while a member walks alone), `tile:X,Y`, `follow:NAME`, plus `@ZOOMx` when zoomed and `>`
    /// while moving.
    /// `view=` for `status`: `iso:ZOOM@x,y` (the isometric view's zoom and the tile in its middle),
    /// then ` view_size=closer|normal|wider:WxH` (the player's view size and the screen in pixels)
    /// and ` walls=DRAWN/CUT` (walls and counters drawn as blocks last frame and round rooms'
    /// sectors, cut down in front of the hero).
    pub(super) fn view_status(&self) -> String {
        let v = self.view();
        let ts = self.ts();
        let (n, c) = self.view.blocks_drawn.get();
        let size = self.settings.view_size.name().to_lowercase();
        let dpi = dpi_scale();
        format!("iso:{:.2}@{},{} view_size={size}:{}x{} walls={n}/{c}", v.scale * ui_scale(), (v.target.x / ts).floor(), (v.target.y / ts).floor(), (v.screen.x * dpi).round(), (v.screen.y * dpi).round())
    }

    pub(super) fn camera_status(&self) -> String {
        // (At the player's: the hero, or `follow:NAME` while a member walks alone, `walking.rs`.)
        let player = || self.walked().map_or_else(|| "player".to_string(), |m| format!("follow:{}", self.loaded.entities[m].name));
        let Some(c) = &self.cam else { return player() };
        let ts = self.ts();
        let what = match c.aim {
            Aim::Player => player(),
            Aim::Point(p) => format!("tile:{},{}", (p.x / ts).floor(), (p.y / ts).floor()),
            Aim::Entity(uid) => format!("follow:{}", self.loaded.entities.iter().find(|e| e.uid == uid).map_or(uid.to_string(), |e| if e.name.is_empty() { uid.to_string() } else { e.name.clone() })),
        };
        let zoom = if (c.zoom - 1.0).abs() > 0.001 { format!("@{}x", c.zoom) } else { String::new() };
        format!("{what}{zoom}{}", if c.t < c.seconds { ">" } else { "" })
    }
}
