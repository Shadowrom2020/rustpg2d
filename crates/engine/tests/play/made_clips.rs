//! A clip made in the editor (`model::put_clip`), in its own file beside the model: the game plays it as any other.

use rustpg_engine::defs::ClipMap;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::model::{self, Clip, Model, Path, Track};

use crate::common::{frames, start, Scratch};
use crate::testroom::{self, put, FRIEND};

/// The lowest point of `who`'s pose over its feet, in world pixels.
fn low(g: &mut rustpg_engine::runtime::Game, who: &str) -> f32 {
    let said = g.chasm_command(&format!("lift {who}"));
    said.split("pose_low=").nth(1).and_then(|s| s.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{who}: {said}"))
}

/// Two guards side by side, one with a model whose `idle` is a clip of its own file: the standing figure with its hips
/// raised by a quarter of its height. That one floats, the other stands.
#[test]
fn a_clip_of_the_models_own_file_is_what_the_figure_does() {
    if !start("made_clips::a_clip_of_the_models_own_file_is_what_the_figure_does", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("made_clips");
    let mut game = testroom::open(
        &tmp,
        "clips",
        16,
        (2, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Usual", 5, 6);
            put(m, EntityKind::Character, "t_made", "Made", 8, 6);
        },
        |p| {
            let mut who = p.db.character(FRIEND).unwrap().clone();
            let look = &mut who.appearance;
            let mut def = p.db.model(&look.model).expect("its model").clone();
            let read = |f: &str| std::fs::read(p.root.join(f)).unwrap();
            let mut m = Model::load(&read(&def.file)).unwrap();
            for f in def.clip_files.iter().chain(&def.shared_clips) {
                m.add_clips(&read(f)).unwrap();
            }
            let idle = def.clips.iter().find(|c| c.anim == "idle").expect("its idle").clip.clone();
            let from = m.clips.iter().find(|c| c.name == idle).expect("the idle clip");
            // The idle clip's first moment, held for a second; the hips higher.
            let hips = m.root_joint().unwrap();
            assert!(def.stand > 0.0, "a kit figure: its file is its head, `stand` its height");
            let up = def.stand * 0.25;
            let mut tracks: Vec<Track> = from.tracks.iter().map(|t| Track { times: vec![0.0], values: vec![t.at(0.0)], step: false, ..t.clone() }).collect();
            let place = tracks.iter_mut().find(|t| t.node == hips && t.path == Path::Translation).expect("the hips' place");
            let parent = m.pose(None, 0.0)[hips] * rustpg_engine::gfx::prelude::Mat4::from_scale_rotation_translation(m.nodes[hips].s, m.nodes[hips].r, m.nodes[hips].t).inverse();
            let by = parent.inverse().transform_vector3(rustpg_engine::gfx::prelude::vec3(0.0, up, 0.0));
            for (v, d) in place.values[0].iter_mut().zip(by.to_array()) {
                *v += d;
            }
            let made = model::put_clip(None, &m, &Clip { name: "floating".into(), duration: 1.0, tracks }).unwrap();
            std::fs::write(p.root.join("models/t_made_made.glb"), made).unwrap();
            def.id = "t_made".into();
            def.clip_files.push("models/t_made_made.glb".into());
            // (With its spear at rest it would stand in `rest_spear`: whatever it lacks is its `idle`.)
            def.clips.clear();
            def.clips.push(ClipMap { anim: "idle".into(), clip: "floating".into(), fps: 12.0, hit: None, as_made: true });
            // (What its head wears of pieces fits the new model too.)
            for part in p.db.models.iter_mut().filter_map(|m| m.part.as_mut()).filter(|x| x.fits.contains(&look.model)) {
                part.fits.push(def.id.clone());
            }
            look.model = def.id.clone();
            who.id = "t_made".into();
            p.db.models.push(def);
            p.db.characters.push(who);
        },
    );
    frames(&mut game, 20);
    let (usual, made) = (low(&mut game, "Usual"), low(&mut game, "Made"));
    // (A person is about 40 world pixels tall: a quarter of it is ten.)
    assert!(usual.abs() < 4.0 && (8.0..14.0).contains(&(made - usual)), "standing {usual}, raised {made}");
}
