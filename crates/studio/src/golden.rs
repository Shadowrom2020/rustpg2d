//! Pictures compared with kept ones, `tests/golden/NAME.png` (the tests' own: the map canvas, the
//! main screens of `snapshots.rs`).
//!
//! - `RUSTPG2D_BLESS=1` writes the kept picture anew (look at it before committing it).
//! - A picture that differs too much is written beside the kept one as `NAME.new.png`, with
//!   `NAME.diff.png` (the kept picture greyed, what differs in red); both are git-ignored and the
//!   failure names them. A run that passes removes them.
//! - Graphics cards and the software renderer (Vulkan's lavapipe on CI) round edges and filter a
//!   little differently: a pixel counts as different when a channel is off by more than
//!   [`Tolerance::channel`], and a picture fails when more than [`Tolerance::percent`] of its
//!   pixels are. Every comparison prints what it measured (`[golden] NAME: …`).
//! - Pictures need a graphics adapter: a test without one is skipped unless `RUSTPG2D_GPU_TESTS=1`
//!   asks for one ([`gpu_required`]; CI sets it with `RUSTPG2D_ALLOW_SOFTWARE=1`).

use std::path::PathBuf;

use rustpg2d_engine::imageio::Rgba;

/// How far a picture may be from the kept one.
#[derive(Clone, Copy, Debug)]
pub struct Tolerance {
    /// A channel off by up to this much is the same.
    pub channel: u8,
    /// The share of pixels (percent) that may differ.
    pub percent: f32,
}

/// Whether a test that draws must have a graphics adapter (`RUSTPG2D_GPU_TESTS=1`): without one it
/// fails instead of being skipped.
pub fn gpu_required() -> bool {
    std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1")
}

/// Whether the kept pictures are written anew (`RUSTPG2D_BLESS=1`).
pub fn blessing() -> bool {
    std::env::var("RUSTPG2D_BLESS").is_ok_and(|v| v == "1")
}

/// Where the kept picture `name` is.
pub fn kept_path(name: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.png"))
}

/// Share of pixels (percent) of which a channel differs by more than `tolerance`.
pub fn differing(a: &[u8], b: &[u8], tolerance: u8) -> f32 {
    let off = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tolerance)).count();
    off as f32 * 100.0 / (a.len() / 4).max(1) as f32
}

/// The kept picture greyed and darkened, the pixels that differ in red.
fn diff_picture(kept: &Rgba, shot: &Rgba, tolerance: u8) -> Rgba {
    let mut px = Vec::with_capacity(kept.px.len());
    for (p, q) in kept.px.as_chunks::<4>().0.iter().zip(shot.px.as_chunks::<4>().0) {
        if p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tolerance) {
            px.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            let grey = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 6) as u8;
            px.extend_from_slice(&[grey, grey, grey, 255]);
        }
    }
    Rgba { w: kept.w, h: kept.h, px }
}

/// Compares `shot` with the kept picture `name` (see the module's notes). `Err`: why it failed,
/// with the paths of this run's picture and of the difference.
pub fn compare(name: &str, shot: &Rgba, tolerance: Tolerance) -> Result<(), String> {
    let kept_at = kept_path(name);
    let dir = kept_at.parent().unwrap().to_path_buf();
    let (new_at, diff_at) = (dir.join(format!("{name}.new.png")), dir.join(format!("{name}.diff.png")));
    let _ = std::fs::remove_file(&new_at);
    let _ = std::fs::remove_file(&diff_at);
    let bytes = shot.encode().map_err(|e| format!("{name}: encoding the picture: {e:#}"))?;
    if blessing() {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&kept_at, &bytes).map_err(|e| format!("writing {}: {e}", kept_at.display()))?;
        eprintln!("[golden] wrote {}", kept_at.display());
        return Ok(());
    }
    let write_new = || {
        let _ = std::fs::write(&new_at, &bytes);
    };
    let kept = match std::fs::read(&kept_at).map_err(|e| e.to_string()).and_then(|b| Rgba::decode(&b).map_err(|e| format!("{e:#}"))) {
        Ok(k) => k,
        Err(e) => {
            write_new();
            return Err(format!("{name}: no kept picture at {} ({e}; RUSTPG2D_BLESS=1 writes it). This run's picture: {}", kept_at.display(), new_at.display()));
        }
    };
    if (kept.w, kept.h) != (shot.w, shot.h) {
        write_new();
        return Err(format!("{name}: the kept picture is {}x{}, this run's {}x{} ({})", kept.w, kept.h, shot.w, shot.h, new_at.display()));
    }
    let off = differing(&kept.px, &shot.px, tolerance.channel);
    // (What a stricter channel tolerance would have counted: to choose the tolerances by measure.)
    let exact = differing(&kept.px, &shot.px, 0);
    eprintln!("[golden] {name}: {off:.3} % of the pixels differ by more than {} ({exact:.3} % differ at all; {:.2} % allowed)", tolerance.channel, tolerance.percent);
    if off > tolerance.percent {
        write_new();
        let _ = std::fs::write(&diff_at, diff_picture(&kept, shot, tolerance.channel).encode().unwrap_or_default());
        return Err(format!(
            "{name}: {off:.3} % of the pixels differ from {} by more than {} (allowed: {:.2} %). This run's picture: {}, the difference: {}",
            kept_at.display(),
            tolerance.channel,
            tolerance.percent,
            new_at.display(),
            diff_at.display()
        ));
    }
    Ok(())
}
