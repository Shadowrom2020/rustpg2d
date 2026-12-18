//! Contact sheets of a project's figures as the game draws them, with a look (colours, pieces) and gear (held, worn,
//! carried), at any density: the figure kit's pictures (`scripts/art/kit/README.md`). One process renders many:
//!
//! `cargo run -p rustpg-engine --example figure_sheet -- PROJECT JOBS.txt`
//!
//! Each line of JOBS.txt: `OUT.png MODEL [--color NAME=R,G,B]… [--part SLOT=ID]… [--weapon ITEM] [--offhand ITEM] [--wear ITEM]…
//! [--back ITEM] [--carry PROP] [--ready] [--anims a,b] [--facing down|left|right|up|all] [--moments N] [--times t1,t2] [--px PX]`.

use rustpg_engine::defs::Appearance;
use rustpg_engine::entity::Facing;
use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::render::model::{Gear, Models};

fn main() {
    match gfx::window::run_headless(1600, 900, run()) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("figure_sheet: {e}");
            std::process::exit(1);
        }
    }
}

struct Job {
    out: String,
    look: Appearance,
    gear: Gear,
    anims: Vec<String>,
    facings: Vec<Facing>,
    times: Vec<f32>,
    px: f32,
}

fn parse(line: &str) -> Option<Job> {
    let a: Vec<&str> = line.split_whitespace().collect();
    if a.len() < 2 || a[0].starts_with('#') {
        return None;
    }
    let mut look = Appearance { model: a[1].into(), ..Default::default() };
    let mut gear = Gear::default();
    let mut job = Job { out: a[0].into(), look: Appearance::default(), gear: Gear::default(), anims: vec!["idle".into(), "walk".into(), "attack".into()], facings: vec![Facing::Down, Facing::Left, Facing::Right, Facing::Up], times: vec![0.5], px: 2.0 };
    let mut i = 2;
    while i < a.len() {
        let v = a.get(i + 1).copied().unwrap_or("");
        match a[i] {
            "--color" => {
                if let Some((n, c)) = v.split_once('=') {
                    let c: Vec<u8> = c.split(',').filter_map(|x| x.parse().ok()).collect();
                    if c.len() == 3 {
                        look.colors.insert(n.into(), [c[0], c[1], c[2]]);
                    }
                }
            }
            "--part" => {
                if let Some((s, id)) = v.split_once('=') {
                    look.parts.insert(s.into(), id.into());
                }
            }
            "--weapon" => gear.weapon = Some(v.into()),
            "--offhand" => gear.offhand = Some(v.into()),
            "--wear" => gear.worn.push(v.into()),
            "--back" => gear.back = Some(v.into()),
            "--carry" => gear.carrying = v.into(),
            "--ready" => {
                gear.ready = true;
                i += 1;
                continue;
            }
            "--anims" => job.anims = v.split(',').map(String::from).collect(),
            "--moments" => {
                let n: usize = v.parse().unwrap_or(1).max(1);
                job.times = (0..n).map(|m| (m as f32 + 0.5) / n as f32).collect();
            }
            "--times" => job.times = v.split(',').filter_map(|x| x.parse().ok()).collect(),
            "--px" => job.px = v.parse().unwrap_or(2.0),
            "--facing" => {
                job.facings = match v {
                    "down" => vec![Facing::Down],
                    "left" => vec![Facing::Left],
                    "right" => vec![Facing::Right],
                    "up" => vec![Facing::Up],
                    _ => job.facings.clone(),
                }
            }
            _ => {}
        }
        i += 2;
    }
    job.look = look;
    job.gear = gear;
    Some(job)
}

async fn run() {
    set_default_filter_mode(FilterMode::Nearest);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(root), Some(jobs)) = (args.first(), args.get(1)) else {
        eprintln!("usage: figure_sheet PROJECT JOBS.txt");
        std::process::exit(2);
    };
    let root = std::path::PathBuf::from(root);
    let project = rustpg_engine::project::Project::load(&root).expect("project");
    let jobs: Vec<Job> = std::fs::read_to_string(jobs).expect("jobs").lines().filter_map(parse).collect();
    // Only what the jobs need: their bodies, the pieces they and their bodies name (and every piece that fits them), their items.
    let mut db = project.db.clone();
    let mut want: std::collections::HashSet<String> = std::collections::HashSet::new();
    for j in &jobs {
        want.insert(j.look.model.clone());
        want.extend(j.look.parts.values().cloned());
        want.extend(j.gear.worn.iter().filter_map(|i| db.item(i)).map(|i| i.wear.clone()));
        if !j.gear.carrying.is_empty() {
            if let Some(m) = db.prop(&j.gear.carrying).map(|p| p.model.clone()) {
                want.insert(m);
            }
        }
        if let Some(d) = db.model(&j.look.model) {
            want.extend(d.parts.iter().cloned());
        }
    }
    let bodies: Vec<String> = want.iter().cloned().collect();
    db.models.retain(|m| want.contains(&m.id) || m.part.as_ref().is_some_and(|p| p.fits.iter().any(|f| bodies.contains(f))));
    let items: std::collections::HashSet<String> = jobs.iter().flat_map(|j| j.gear.weapon.iter().chain(j.gear.offhand.iter()).chain(j.gear.back.iter()).chain(j.gear.worn.iter()).cloned()).collect();
    db.items.retain(|i| items.contains(&i.id));
    db.reindex();
    let t0 = std::time::Instant::now();
    let read = |p: &str| std::fs::read(root.join(p));
    let models = Models::load(&db, &read);
    println!("loaded {} models in {:.0} ms", db.models.len(), t0.elapsed().as_secs_f64() * 1000.0);
    for e in &models.errors {
        eprintln!("{e}");
    }
    next_frame().await;
    for j in &jobs {
        models.begin_frame();
        match models.sheet_at(&db, &j.look, &j.gear, &j.anims, &j.facings, &j.times, Color::from_rgba(92, 118, 70, 255), j.px) {
            Some((im, _)) => {
                let mut out = rustpg_engine::imageio::Rgba::new(im.width as u32, im.height as u32);
                out.px.copy_from_slice(&im.bytes);
                std::fs::write(&j.out, out.encode().expect("png")).expect("write");
                println!("wrote {}", j.out);
            }
            None => eprintln!("no sheet for {}", j.out),
        }
        next_frame().await;
    }
}
