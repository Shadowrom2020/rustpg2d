//! How long frames take and what the game holds: the numbers of `status` and of `RUSTPG_PERF`'s `[perf]` lines (`crate::perf`
//! prints them): frames in a window ([`FrameWindow`]), the loading report ([`LoadWatch`]), memory.

use super::*;

/// Frame timing since the last `status` (automated runs), and since the last `[perf]` line
/// (`RUSTPG_PERF=1` logs it every second; it doesn't start `status`'s window anew).
#[derive(Default)]
pub(super) struct Perf {
    pub(super) status: FrameWindow,
    pub(super) second: FrameWindow,
    pub(super) log: bool,
    /// The loading report (`RUSTPG_PERF`, kept across [`Perf::report`]): when the game was
    /// made, frames drawn since, and the poses made settling.
    pub(super) load: LoadWatch,
    /// When the fight's current round began (ms since the start; `RUSTPG_PERF`).
    pub(super) round_began: f64,
    /// Poses rendered in all at the last `[perf]` line.
    pub(super) renders_seen: u64,
}

/// What the loading report watches after the game is made: the first frame, then the first
/// second in which at most [`SETTLED_RENDERS`] poses were made (live ones and pictures: every
/// pose in view drawn; idle animations still add one now and then), and the first second on each map entered.
#[derive(Default)]
pub(super) struct LoadWatch {
    /// Milliseconds since the start when the game was made; 0: not yet (or the report is off).
    pub(super) made_at: f64,
    frames: u32,
    /// When the last frame ended (ms since the start): a frame's time on the report's own clock
    /// (the frame clock's first `dt` after loading holds the loading).
    last_at: f64,
    /// The second being counted: when it began (ms since the start), the frames before it,
    /// the poses made in it.
    second: (f64, u32, u32),
    settled: bool,
    /// The first second on a map: its name, when it was entered (ms since the start), frames,
    /// the worst frame (ms), poses made.
    pub(super) entered: Option<(String, f64, u32, f32, u32)>,
    /// The memory lines at `loaded` were said: the models loaded beside the frame were all in.
    loaded_said: bool,
    /// `load pipelines_ready` was said: every pipeline of the scene asked for ahead is made.
    pipelines_said: bool,
}

/// At most this many poses made in a second: the poses in view count as drawn.
const SETTLED_RENDERS: u32 = 3;
/// Seconds after which the report stops waiting for the poses to settle.
const SETTLE_GIVE_UP: f64 = 20.0;

/// Frames since a moment: how many, their real seconds (not the capped `dt`), the worst, and the
/// seconds of updating and drawing.
#[derive(Default)]
pub(super) struct FrameWindow {
    frames: u32,
    secs: f32,
    worst: f32,
    update: f32,
    draw: f32,
}

impl FrameWindow {
    fn add(&mut self, real: f32, update: f32, draw: f32) {
        self.frames += 1;
        self.secs += real;
        self.worst = self.worst.max(real);
        self.update += update;
        self.draw += draw;
    }

    /// `fps=N frame_ms=avg/worst update_ms=N draw_ms=N gpu=calls/passes:ms` (`gpu=`: the last
    /// frame's draw calls and render passes, and the milliseconds sending them took); then
    /// starts afresh.
    fn take(&mut self) -> String {
        let n = self.frames.max(1) as f32;
        let gpu = gfx::window::frame_stats();
        let s = format!(
            "fps={:.0} frame_ms={:.1}/{:.1} update_ms={:.1} draw_ms={:.1} gpu={}/{}:{:.1}",
            n / self.secs.max(1e-6),
            self.secs * 1000.0 / n,
            self.worst * 1000.0,
            self.update * 1000.0 / n,
            self.draw * 1000.0 / n,
            gpu.draw_calls,
            gpu.passes,
            gpu.flush_ms
        );
        *self = FrameWindow::default();
        s
    }
}

impl Perf {
    fn sample(&mut self, real: f32, update: f32, draw: f32) {
        self.status.add(real, update, draw);
        self.second.add(real, update, draw);
    }

    /// `fps=N frame_ms=avg/worst update_ms=N draw_ms=N gpu=calls/passes:ms astar=searches/nodes`
    /// since the last report, which starts the next window.
    pub(super) fn report(&mut self) -> String {
        let (calls, nodes) = crate::path::take_stats();
        format!("{} astar={calls}/{nodes}", self.status.take())
    }

    /// The loading report's lines after a frame that made `renders` poses.
    fn watch_load(&mut self, renders: u32, models: &render::model::Models) {
        let w = &mut self.load;
        if w.made_at <= 0.0 {
            return;
        }
        let now = crate::perf::since_start_ms();
        let took = now - if w.last_at > 0.0 { w.last_at } else { w.made_at };
        w.last_at = now;
        w.frames += 1;
        if w.frames == 1 {
            crate::perf::say(&format!("load first_frame ms={now:.1} took_ms={took:.1} made={renders}"));
        }
        if !w.pipelines_said && gfx::ready() {
            let (done, left) = gfx::scene::prepared();
            if left == 0 {
                w.pipelines_said = true;
                crate::perf::say(&format!("load pipelines_ready ms={now:.1} frames={} made={done} on_the_spot={}", w.frames, gfx::scene::made_on_the_spot()));
            }
        }
        if !w.settled {
            if w.second.0 <= 0.0 {
                w.second = (w.made_at, 0, 0);
            }
            w.second.2 += renders;
            let (at, frames, in_it) = w.second;
            if now - at >= 1000.0 && in_it <= SETTLED_RENDERS {
                w.settled = true;
                crate::perf::say(&format!("load poses_settled ms={at:.1} frames={frames} made={}", models.made().1));
                crate::perf::memory("poses_settled");
                crate::perf::say(&format!("poses {}", models.poses_report()));
            } else if now - w.made_at >= SETTLE_GIVE_UP * 1000.0 {
                w.settled = true;
                crate::perf::say(&format!("load poses_settled ms=never within_s={SETTLE_GIVE_UP} made={}", models.made().1));
                crate::perf::memory("poses_settled");
                crate::perf::say(&format!("poses {}", models.poses_report()));
            } else if now - at >= 1000.0 {
                w.second = (now, w.frames, 0);
            }
        }
        if let Some((map, at, frames, worst, poses)) = &mut w.entered {
            *frames += 1;
            *worst = worst.max(took as f32);
            *poses += renders;
            if now - *at >= 1000.0 {
                crate::perf::say(&format!("map first_second map={map} frames={frames} worst_ms={worst:.1} made={poses}"));
                w.entered = None;
            }
        }
    }
}

impl Game {
    /// `RUSTPG_PERF`: fight round `round` of `fighters` is over: `[perf] fight round=N
    /// fighters=N ms=N` (the real time since the fight or the round before began).
    pub(super) fn perf_round(&self, round: u32, fighters: usize) {
        if crate::perf::on() {
            let now = crate::perf::since_start_ms();
            let mut p = self.perf.borrow_mut();
            if p.round_began > 0.0 {
                crate::perf::say(&format!("fight round={round} fighters={fighters} ms={:.0}", now - p.round_began));
            }
            p.round_began = now;
        }
    }

    /// `RUSTPG_PERF`'s memory lines at `at`: `mem`, `held` (the pictures and models) and
    /// `held_more` (the rest that can be sized, [`Game::held_more`]). Nothing when the report is off.
    pub(super) fn perf_memory(&self, at: &str) {
        if !crate::perf::on() {
            return;
        }
        crate::perf::memory(at);
        crate::perf::say(&format!("held at={at} {}", self.assets.held()));
        crate::perf::say(&format!("held_more at={at} {}", self.held_more()));
    }

    /// What the game holds besides the pictures and models of `held`, in MB (estimates from the
    /// lengths of what is held): the map and the runtime's data for it, the maps kept for the way
    /// back, the ground and the water on the card and in memory, the map screen's and the
    /// minimap's pictures, the fonts' glyph atlases, the sounds, and every texture alive on the
    /// card (everything above that is on the card included). Not sized: the scripts compiled
    /// (rhai's), the fonts' outlines (fontdue's), the mixer's own buffers (kira's).
    fn held_more(&self) -> String {
        let mb = crate::perf::mb;
        let l = &self.loaded;
        let kept: usize = self.map_change.cache.iter().map(Map::held_bytes).sum();
        let g = self.painters.ground.held();
        let (textures, textures_gpu) = gfx::texture::textures_held();
        format!(
            "map_mb={:.1} map_runtime_mb={:.1} occupancy_mb={:.1} maps_kept={} maps_kept_mb={:.1} ground_gpu_mb={:.1} water_cpu_mb={:.1} water_gpu_mb={:.1} mapscreen_gpu_mb={:.1} {} {} textures={textures} textures_gpu_mb={:.1} detail={}",
            mb(l.map.held_bytes()),
            mb(l.runtime_bytes()),
            mb(l.occupancy.bytes()),
            self.map_change.cache.len(),
            mb(kept),
            mb(g.ground_gpu),
            mb(g.water_cpu),
            mb(g.water_gpu),
            mb(self.worldmap.gpu_bytes()),
            text::held(),
            self.audio.held(),
            mb(textures_gpu),
            render::detail::plan().said()
        )
    }

    pub(super) fn perf_sample(&self, real: f32, update: f32, draw: f32) {
        let mut p = self.perf.borrow_mut();
        p.sample(real, update, draw);
        if p.log {
            p.watch_load(self.assets.models.made().0, &self.assets.models);
            // Once the models loaded beside the frame are all in: what the game holds then.
            if !p.load.loaded_said && p.load.made_at > 0.0 && self.assets.models.loading() == 0 {
                p.load.loaded_said = true;
                drop(p);
                self.perf_memory("loaded");
                p = self.perf.borrow_mut();
            }
        }
        if p.log && p.second.secs >= 1.0 {
            let frames = p.second.frames;
            let line = p.second.take();
            let (fighters, round) = self.fight.as_ref().map_or((0, 0), |f| (f.order.len(), f.round));
            let total = self.assets.models.made().1;
            let poses = total.saturating_sub(std::mem::replace(&mut p.renders_seen, total));
            crate::perf::say(&format!("{line} poses={poses} entities={} fight={fighters} round={round} map={}", self.loaded.entities.iter().filter(|e| e.active).count(), self.loaded.map.name));
            let systems = crate::perf::systems_report(frames);
            if !systems.is_empty() {
                crate::perf::say(&format!("systems {systems}"));
            }
        }
    }
}
