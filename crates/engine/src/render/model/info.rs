//! What a model is made of, for the editor and the tools: its check, its colours, its joints, its clips.

use super::*;

impl Models {
    /// A model's frame size in world pixels (as a figure's frame).
    pub fn frame_size(&self, id: &str) -> Option<(f32, f32)> {
        self.get(id).map(|l| (l.frame.0 as f32 / PX, l.frame.1 as f32 / PX))
    }

    /// What to know before using model `id`: its size, its colours and
    /// colour features, its bones and animations, and for a piece the bones the figures it fits
    /// lack. Lines starting with `!` are problems. None = the model isn't loaded. `figure`: somebody is or can be drawn as it, so the
    /// animations every figure plays are asked of it (a chest's or a tree's are not).
    pub fn check(&self, db: &Database, id: &str, figure: bool) -> Option<Vec<String>> {
        let l = self.get(id)?;
        let m = &l.model;
        let mut out = Vec::new();
        let (v, t) = (m.vertices.len(), m.indices.len() / 3);
        // (The scene's pass draws a mesh whole, however large.)
        out.push(format!("{v} vertices, {t} triangles"));
        let colors: std::collections::HashSet<[u8; 3]> = l.image().map_or_else(Default::default, |t| t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect());
        out.push(match colors.len() {
            0 => "! no texture and no coloured materials".to_string(),
            n if n > 64 && l.def.features.iter().any(|f| f.mask.is_empty() && !f.shades.is_empty()) => format!("! {n} colours in its texture: colour features match exact colours, reduce it to a small palette (32 or fewer)"),
            n => format!("{n} colours"),
        });
        out.extend(l.mask_notes.iter().cloned());
        for m in &l.masks {
            let share = m.mask.iter().map(|&v| v as f64).sum::<f64>() / (255.0 * m.mask.len().max(1) as f64);
            out.push(format!("colour feature {}: its mask covers {:.0} % of the texture, average #{:02x}{:02x}{:02x}", m.name, share * 100.0, m.mean[0] as u8, m.mean[1] as u8, m.mean[2] as u8));
        }
        for b in &l.def.bone_scales {
            if !l.shape.iter().any(|(n, _)| m.nodes.get(*n).is_some_and(|x| x.name.eq_ignore_ascii_case(&b.bone))) {
                out.push(format!("! bone scale {}: the model has no such bone", b.bone));
            }
        }
        for f in l.def.features.iter().filter(|f| f.mask.is_empty()) {
            for s in f.shades.iter().filter(|s| !colors.contains(*s)) {
                out.push(format!("! colour feature {}: its shade #{:02x}{:02x}{:02x} is no colour of the model", f.name, s[0], s[1], s[2]));
            }
        }
        // The size of one pixel of the drawn figure in the model's units, and the model's finest
        // detail against it (the shortest edge of a triangle).
        let drawn = match &l.def.part {
            Some(p) => p.fits.iter().find_map(|b| self.get(b)),
            None => Some(l),
        };
        let edge = m.indices.as_chunks::<3>().0.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (m.vertices[a as usize].pos - m.vertices[b as usize].pos).length()).filter(|d| *d > 1e-6).fold(f32::MAX, f32::min);
        if let Some(f) = drawn.filter(|_| edge < f32::MAX) {
            let px = edge * f.ppu;
            out.push(format!("its finest detail is {px:.2} pixels of the drawn figure{}", if px < 0.75 { " (finer than a pixel: it won't show)" } else { "" }));
        }
        match &l.def.part {
            Some(p) => {
                out.push(format!("a piece: slot \"{}\"{}, {}", p.slot, if p.style.is_empty() { String::new() } else { format!(", style \"{}\"", p.style) }, if p.fits.is_empty() { "fits every figure".to_string() } else { format!("fits {}", p.fits.join(", ")) }));
                if p.slot.is_empty() {
                    out.push("! it has no slot: it never shows".to_string());
                }
                out.extend(l.cloth_note());
                let has = |b: &str, bone: &str| self.get(b).map(|body| body.model.joints.iter().any(|&j| body.model.nodes[j].name.eq_ignore_ascii_case(bone)));
                out.extend(l.fit_notes(|bone| p.fits.iter().filter_map(|b| has(b, bone)).reduce(|a, b| a || b)));
                for b in &p.fits {
                    match self.get(b) {
                        None => out.push(format!("! it fits {b}, which isn't a loaded model")),
                        Some(body) => {
                            let bind = m.bind_to(&body.model);
                            let used: std::collections::HashSet<usize> = m.vertices.iter().flat_map(|v| (0..4).filter(|k| v.weights[*k] > 0.0).map(|k| v.joints[k] as usize)).collect();
                            let own: std::ops::Range<usize> = l.grid.as_ref().map_or(0..0, |g| g.first..g.first + g.rest.len());
                            let hangs = |k: usize| own.contains(&k) || m.joints.get(k).and_then(|j| m.nodes.get(*j)).is_some_and(|n| super::super::sway::is_sway_bone(&n.name));
                            let missing: Vec<&str> = bind.iter().enumerate().filter(|(k, b)| b.is_none() && used.contains(k) && !hangs(*k)).filter_map(|(k, _)| m.joints.get(k).and_then(|j| m.nodes.get(*j)).map(|n| n.name.as_str())).collect();
                            if !missing.is_empty() {
                                out.push(format!("! on {b} the bones {} are missing: what hangs on them stays in place", missing.join(", ")));
                            }
                        }
                    }
                }
            }
            None => {
                let what = format!("{} px tall ({:.3} of its own units), {} bones", l.def.height, l.height, m.joints.len());
                out.push(if !figure { format!("no figure, {what}") } else { format!("a figure {what}, hands: {}", match (l.hands[0].is_some(), l.hands[1].is_some()) {
                    (true, true) => "both",
                    (true, false) => "right only",
                    (false, true) => "left only",
                    _ => "none (it can't hold items)",
                }) });
                // (Work animations, sitting and weapon stances are extras; these four every figure plays.)
                for anim in ["walk", "idle", "attack", "hurt"] {
                    match l.def.clip_of(anim) {
                        None if !figure => {}
                        None => out.push(format!("! no clip for the animation {anim}")),
                        Some(c) if m.clip(&c.clip).is_none() => out.push(format!("! the animation {anim} plays the clip {}, which its files don't have", c.clip)),
                        _ => {}
                    }
                }
                for p in &l.def.parts {
                    match db.model(p).and_then(|d| d.part.as_ref()) {
                        None => out.push(format!("! it wears {p}, which is no piece")),
                        Some(part) if !(part.fits.is_empty() || part.fits.iter().any(|f| f == id)) => out.push(format!("! it wears {p}, which doesn't list it under the figures it fits")),
                        _ => {}
                    }
                }
            }
        }
        Some(out)
    }

    /// Model `id` as it was read: its nodes with their parents and rest transforms, its joints, its clips.
    pub fn model(&self, id: &str) -> Option<&Model> {
        self.get(id).map(|l| &l.model)
    }

    /// What model `id` is made of.
    pub fn info(&self, id: &str) -> Option<ModelInfo> {
        let l = self.get(id)?;
        let m = &l.model;
        Some(ModelInfo {
            vertices: m.vertices.len(),
            triangles: m.indices.len() / 3,
            bones: m.joints.iter().map(|&j| m.nodes[j].name.clone()).collect(),
            clips: m.clips.iter().map(|c| (c.name.clone(), c.duration)).collect(),
            hands: l.hands.iter().all(Option::is_some),
            texture: l.image().map(|t| (t.width, t.height)),
            emissive: l.emissive.as_ref().map(|t| (t.width, t.height)),
            rigged: l.fitted.is_none() && m.joints.len() >= 2,
        })
    }

    /// Where each colour of model `id`'s texture is on the model at rest: colour -> (average
    /// height, 0 = the feet .. 1 = the top; the number of triangles showing it). Telling the
    /// shades of hair from the same browns of boots, for colour features.
    pub fn texture_heights(&self, id: &str) -> HashMap<[u8; 3], (f32, u32)> {
        let mut out: HashMap<[u8; 3], (f32, u32)> = HashMap::new();
        let Some(l) = self.get(id) else { return out };
        let (Some(t), m) = (l.image(), &l.model) else { return out };
        let mut pts = Vec::new();
        m.skin(&m.pose(None, 0.0), &mut pts);
        let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (p, _)| (lo.min(p.y), hi.max(p.y)));
        let h = (hi - lo).max(1e-5);
        let (w, th) = (t.width as f32, t.height as f32);
        for tri in m.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = tri.map(|i| m.vertices.get(i as usize)) else { continue };
            let uv = (a.uv + b.uv + c.uv) / 3.0;
            let (x, y) = (((uv.x.rem_euclid(1.0)) * w) as u32, ((uv.y.rem_euclid(1.0)) * th) as u32);
            let k = ((y.min(t.height as u32 - 1) * t.width as u32 + x.min(t.width as u32 - 1)) * 4) as usize;
            let Some(px) = t.bytes.get(k..k + 4) else { continue };
            if px[3] == 0 {
                continue;
            }
            let at = tri.iter().filter_map(|&i| pts.get(i as usize)).map(|(p, _)| (p.y - lo) / h).sum::<f32>() / 3.0;
            let e = out.entry([px[0], px[1], px[2]]).or_default();
            e.0 += at;
            e.1 += 1;
        }
        for e in out.values_mut() {
            e.0 /= e.1.max(1) as f32;
        }
        out
    }

    /// Model `id` at rest with its joints (a fitted rig template's: the editor drags them).
    pub fn rig_view(&self, id: &str) -> Option<RigView> {
        let m = &self.get(id)?.model;
        let mut pts = Vec::new();
        m.skin(&m.pose(None, 0.0), &mut pts);
        let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        // Corners and the middles of the triangles (a silhouette also for models of few, big faces).
        let mut all: Vec<Vec3> = pts.iter().map(|(p, _)| *p).collect();
        all.extend(m.indices.as_chunks::<3>().0.iter().filter_map(|t| Some((pts.get(t[0] as usize)?.0 + pts.get(t[1] as usize)?.0 + pts.get(t[2] as usize)?.0) / 3.0)));
        let step = (all.len() / 3000).max(1);
        let points = all.into_iter().step_by(step).collect();
        let rest = m.joints_at_rest();
        let joints = rest.iter().map(|(_, name, p, parent)| (name.clone(), *p, parent.and_then(|pn| rest.iter().position(|r| r.0 == pn)))).collect();
        Some(RigView { points, joints, lo, hi })
    }

    /// Model `id`'s texture as loaded (downsized), for picking colour features.
    pub fn texture_image(&self, id: &str) -> Option<std::sync::Arc<Image>> {
        self.get(id)?.image()
    }

    /// Whether model `id` has a clip for animation `anim`.
    /// How long one loop of a model's animation lasts as it plays (seconds; its clip at the
    /// mapped fps). None without the model or a clip for it.
    pub fn cycle_seconds(&self, id: &str, anim: &str) -> Option<f32> {
        let l = self.get(id)?;
        let map = l.def.clip_of(anim)?;
        let clip = l.model.clip(&map.clip)?;
        let fps = map.fps.max(1.0);
        Some(((clip.duration * fps).round()).max(1.0) / fps)
    }

    /// The clip mapping of model `id`'s animation `anim`, if the model has that clip.
    pub fn clip_map(&self, id: &str, anim: &str) -> Option<&ClipMap> {
        self.get(id).and_then(|l| l.def.clip_of(anim).filter(|c| l.model.clip(&c.clip).is_some()))
    }

    pub fn has_anim(&self, id: &str, anim: &str) -> bool {
        self.get(id).is_some_and(|l| l.def.clip_of(anim).is_some_and(|c| l.model.clip(&c.clip).is_some()))
    }

    /// The model's colour features (for the creator and the editor).
    pub fn def(&self, id: &str) -> Option<&ModelDef> {
        self.get(id).map(|l| &l.def)
    }
}

/// What a loaded model is made of (the editor's Models tab).
#[derive(Clone, Debug, Default)]
pub struct ModelInfo {
    pub vertices: usize,
    pub triangles: usize,
    pub bones: Vec<String>,
    /// Name and seconds of every clip (its own file's and the clip files').
    pub clips: Vec<(String, f32)>,
    /// Hand bones found (gear can be held).
    pub hands: bool,
    pub texture: Option<(u16, u16)>,
    /// Its emissive texture's size ([`Model::emissive`]): what glows.
    pub emissive: Option<(u16, u16)>,
    /// Its own skeleton: false for an unrigged model (with or without a rig template fitted).
    pub rigged: bool,
}

/// A model at rest for editing a fitted rig template: a sample of its mesh's points and the
/// joints (name, position, parent joint index), in model space; its height.
pub struct RigView {
    pub points: Vec<Vec3>,
    pub joints: Vec<(String, Vec3, Option<usize>)>,
    pub lo: Vec3,
    pub hi: Vec3,
}
