// The ground's own functions, shared by the 2D shader (`render/ground.rs`) and the 3D scene's (`render/scene3d.rs`):
// `ground_at(local)`, the ground's colour (not premultiplied; clear where there is none) at
// point `local` of a chunk (world pixels from its corner). They read `u.Origin` (the chunk's
// corner, world pixels), `u.AtlasPx` (the atlas's size), `u._Time.x` (seconds), the chunk's
// cell texture as `Texture` / `TextureSampler` and `Atlas`, `Info`, `Noise` with their samplers.

const CELL: f32 = 8.0;
const CELLS: f32 = 128.0;
const SIDE: f32 = 132.0;
const LEVELS: f32 = 4.0;

// GLSL's mod: the result has the sign of y.
fn fmod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn fmod2(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> {
    return x - y * floor(x / y);
}

// The cell at chunk cell `c0` (-2..=CELLS + 1: the texture has two cells of the neighbours round
// the chunk's own): its value in red, its distance to its material's border in green (quarter
// cells, a byte; materials with a shore only).
fn cellTex(c0: vec2<f32>) -> vec4<f32> {
    let c = clamp(c0, vec2<f32>(-2.0), vec2<f32>(CELLS + 1.0));
    return textureSampleLevel(Texture, TextureSampler, (c + 2.5) / SIDE, 0.0);
}

fn cellAt(c0: vec2<f32>) -> f32 {
    return floor(cellTex(c0).r * 255.0 + 0.5);
}

fn info(v: f32, row: f32) -> vec4<f32> {
    return textureSampleLevel(Info, InfoSampler, vec2<f32>((v + 0.5) / 128.0, (row + 0.5) / 16.0), 0.0);
}

fn byte8(x: f32) -> f32 {
    return floor(x * 255.0 + 0.5);
}

fn noiseAt(f: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(Noise, NoiseSampler, (fmod2(f, vec2<f32>(64.0)) + 0.5) / 64.0, 0.0).rg;
}

// Smooth value noise (two channels, -0.5..0.5), one noise texel per unit of `p`.
fn noise(p: vec2<f32>) -> vec2<f32> {
    let f = floor(p);
    var t = p - f;
    t = t * t * (3.0 - 2.0 * t);
    let a = noiseAt(f);
    let b = noiseAt(f + vec2<f32>(1.0, 0.0));
    let c = noiseAt(f + vec2<f32>(0.0, 1.0));
    let d = noiseAt(f + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y) - 0.5;
}

fn isCell(c: vec2<f32>, v: f32) -> f32 {
    return select(0.0, 1.0, cellAt(c) == v);
}

// Texel `q` (whole, of mipmap level `lvl`) of the frame at `base` (level-0 pixels of the atlas)
// `size` pixels large, wrapped inside the frame.
fn fetch(base: vec2<f32>, q: vec2<f32>, size: vec2<f32>, lvl: f32) -> vec4<f32> {
    let k = exp2(lvl);
    let at = base / k + fmod2(q, size / k);
    return textureSampleLevel(Atlas, AtlasSampler, (at + 0.5) / (u.AtlasPx / k), lvl);
}

// The frame at point `p` (level-0 texels), filtered by hand at level `lvl` (the atlas's own
// filtering would reach into the next slot instead of wrapping).
fn filtered(base: vec2<f32>, p: vec2<f32>, size: vec2<f32>, lvl: f32) -> vec4<f32> {
    let q = p / exp2(lvl) - 0.5;
    let f = floor(q);
    let t = q - f;
    let a = fetch(base, f, size, lvl);
    let b = fetch(base, f + vec2<f32>(1.0, 0.0), size, lvl);
    let c = fetch(base, f + vec2<f32>(0.0, 1.0), size, lvl);
    let d = fetch(base, f + vec2<f32>(1.0, 1.0), size, lvl);
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}

// Material `v`'s texture at world point `world`; `fw`: world pixels per screen pixel.
fn texel(v: f32, world: vec2<f32>, fw: f32) -> vec4<f32> {
    let i0 = info(v, 0.0);
    let i3 = info(v, 3.0);
    let i4 = info(v, 4.0);
    let size = vec2<f32>(byte8(i0.z), byte8(i0.w)) * 8.0;
    let base = vec2<f32>(byte8(i0.x), byte8(i0.y)) * 32.0;
    let slot = byte8(i4.y) * 8.0;
    let density = max(byte8(i4.x) / 16.0, 0.0625);
    let flow = vec2<f32>(byte8(i3.x), byte8(i3.y)) - 128.0;
    // Animation: the frame of the clock, laid out in rows of as many as fit in the slot.
    let frames = byte8(i3.z);
    var k = 0.0;
    if (frames > 1.0) {
        k = fmod(floor(u._Time.x * byte8(i3.w) / 10.0), frames);
    }
    let cols = max(floor(slot / size.x), 1.0);
    let frame = base + vec2<f32>(fmod(k, cols), floor(k / cols)) * size;
    // The mipmap level of as many texels as a screen pixel covers.
    let lvl = clamp(floor(log2(max(fw * density, 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
    let p = world * density - fmod2(flow * u._Time.x * density, size);
    var col = filtered(frame, p, size, lvl);
    // Its repetition broken up: a second copy, shifted (and mirrored where nothing flows),
    // blended in by noise a few repeats wide, and its brightness varying slowly.
    if (byte8(i4.z) > 0.5) {
        var p2 = p + size * vec2<f32>(0.5, 0.31);
        if (flow.x == 0.0 && flow.y == 0.0) {
            p2 = vec2<f32>(-p.x, p.y) + size * vec2<f32>(0.37, 0.5);
        }
        let m = smoothstep(-0.16, 0.16, noise(world / 90.0).x);
        if (m > 0.002) {
            col = mix(col, filtered(frame, p2, size, lvl), m);
        }
        col = vec4<f32>(col.rgb * (1.0 + noise(world / 230.0).y * 0.16), col.a);
    }
    // A second picture in soft patches (row 5: its place; row 7: the patches' size in quarter
    // tiles and the share it takes), covering what a repeat of the first covers.
    let i5 = info(v, 5.0);
    if (i5.z > 0.0) {
        let i7 = info(v, 7.0);
        let share = i7.y;
        let spot = max(byte8(i7.x), 1.0) * 8.0;
        let pn = noise(world / spot + vec2<f32>(23.17, 41.53)).x + noise(world / (spot * 0.37) + vec2<f32>(7.31, 3.97)).y * 0.4;
        let t = (0.5 - share) * 0.8;
        var m = smoothstep(t - 0.2, t + 0.2, pn);
        if (share > 0.996) {
            m = 1.0;
        }
        if (m > 0.002) {
            let size2 = vec2<f32>(byte8(i5.z), byte8(i5.w)) * 8.0;
            let base2 = vec2<f32>(byte8(i5.x), byte8(i5.y)) * 32.0;
            let r = size2 / size;
            let lvl2 = clamp(floor(log2(max(fw * density * max(r.x, r.y), 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
            col = mix(col, filtered(base2, p * r + size2 * vec2<f32>(0.37, 0.61), size2, lvl2), m);
        }
    }
    // A detail picture multiplied over it, mid grey changing nothing (row 6: its place; row 7:
    // the tiles it covers).
    let i6 = info(v, 6.0);
    if (i6.z > 0.0) {
        let size3 = vec2<f32>(byte8(i6.z), byte8(i6.w)) * 8.0;
        let base3 = vec2<f32>(byte8(i6.x), byte8(i6.y)) * 32.0;
        let dd = size3.x / (max(byte8(info(v, 7.0).z), 1.0) * 32.0);
        let lvl3 = clamp(floor(log2(max(fw * dd, 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
        let grey = filtered(base3, world * dd, size3, lvl3).rgb;
        col = vec4<f32>(col.rgb * grey * 2.0, col.a);
    }
    return col;
}

// Material `v`'s colour `col` turned toward its shore's colour (row 8: the colour and how far it
// reaches in sixteenths of a tile; row 9: its strength) by how close its border is (`d`, world
// pixels): fully at the border, nothing at the shore's width and beyond.
fn shore(v: f32, col: vec4<f32>, d: f32) -> vec4<f32> {
    let s = info(v, 8.0);
    if (s.a <= 0.0) {
        return col;
    }
    let reach = byte8(s.a) / 16.0 * 32.0;
    // (Falling off fast near the border and slowly at the width's end: a narrow brook keeps
    // its own colour in the middle, and the fade has no edge where it ends.)
    let x = 1.0 - clamp(d / reach, 0.0, 1.0);
    let k = x * x * info(v, 9.0).x;
    return vec4<f32>(mix(col.rgb, s.rgb, k), col.a);
}

// Cubic B-spline weights of the four cells around a point `t` (0..1) of the way from one cell's
// middle to the next one's.
fn bspline(t: f32) -> vec4<f32> {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4<f32>(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}

// Weights of a bell (a Gaussian 0.9 cells wide) at the five cells -2..2 from the nearest one,
// `t` (-0.5..0.5) of a cell from its middle; they add up to one.
fn bell(t: f32) -> array<f32, 5> {
    var w: array<f32, 5>;
    var sum = 0.0;
    for (var i = 0; i < 5; i++) {
        let d = f32(i - 2) - t;
        w[i] = exp(-d * d / 1.62);
        sum += w[i];
    }
    for (var i = 0; i < 5; i++) {
        w[i] = w[i] / sum;
    }
    return w;
}

// How much of the area round grid point `g` (cells, from the middle of the chunk's first one)
// material `v` holds, weighed by a bell over the 5 x 5 cells round the nearest one (inside the
// chunk texture's border of two cells).
fn roundShare(g: vec2<f32>, v: f32) -> f32 {
    let n = floor(g + 0.5);
    let wx = bell(g.x - n.x);
    let wy = bell(g.y - n.y);
    var s = 0.0;
    for (var j = 0; j < 5; j++) {
        for (var i = 0; i < 5; i++) {
            s += wx[i] * wy[j] * isCell(n + vec2<f32>(f32(i - 2), f32(j - 2)), v);
        }
    }
    return s;
}

fn ground_at(local: vec2<f32>) -> vec4<f32> {
    let world = u.Origin + local;
    // World pixels per screen pixel (the textures' mipmap level).
    let fw = sqrt(length(dpdx(world)) * length(dpdy(world)));
    let g = local / CELL - 0.5;
    let c = floor(g);
    let wx = bspline(g.x - c.x);
    let wy = bspline(g.y - c.y);
    // The 4 x 4 cells around: one material everywhere draws it plainly. The distances to the
    // border of materials with a shore, smoothed by the same weights (world pixels).
    var vals: array<f32, 16>;
    var same = true;
    var depth = 0.0;
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let ct = cellTex(c + vec2<f32>(f32(i - 1), f32(j - 1)));
            let v = floor(ct.r * 255.0 + 0.5);
            depth += wx[i] * wy[j] * ct.g * 510.0;
            vals[j * 4 + i] = v;
            if (v != vals[0]) {
                same = false;
            }
        }
    }
    if (same) {
        if (vals[0] == 0.0) {
            return vec4<f32>(0.0);
        }
        return surface(vals[0], world, fw, depth);
    }
    // The materials there with how much of the area round the point each covers (smoothly: the
    // cells' B-spline weights, so the fade between two runs half a tile wide), up to six.
    var mv: array<f32, 6>;
    var mw: array<f32, 6>;
    var n = 0;
    for (var k = 0; k < 16; k++) {
        let v = vals[k];
        let w = wx[k % 4] * wy[k / 4];
        var found = false;
        for (var m = 0; m < 6; m++) {
            if (m < n && mv[m] == v) {
                mw[m] += w;
                found = true;
            }
        }
        if (!found && n < 6) {
            mv[n] = v;
            mw[n] = w;
            n++;
        }
    }
    // Drawn from the lowest priority up (no ground lowest of all).
    var pr: array<f32, 6>;
    for (var m = 0; m < 6; m++) {
        if (m < n) {
            if (mv[m] == 0.0) {
                pr[m] = -1.0;
            } else {
                pr[m] = byte8(info(mv[m], 1.0).z) + mv[m] / 256.0;
            }
        }
    }
    var col = vec4<f32>(0.0);
    var last = -1.5;
    var first = true;
    for (var layer = 0; layer < 6; layer++) {
        var best = 1000.0;
        var bi = -1;
        for (var m = 0; m < 6; m++) {
            if (m < n && pr[m] > last && pr[m] < best) {
                best = pr[m];
                bi = m;
            }
        }
        if (bi < 0) {
            break;
        }
        last = best;
        let bv = mv[bi];
        var tex = vec4<f32>(0.0);
        if (bv != 0.0) {
            tex = surface(bv, world, fw, depth);
        }
        // (Mixed premultiplied: a clear texture's colour doesn't show at its edge.)
        tex = vec4<f32>(tex.rgb * tex.a, tex.a);
        if (first) {
            col = tex;
            first = false;
            continue;
        }
        let e = info(bv, 1.0);
        let soft = e.x;
        var a = 0.0;
        if (byte8(soft) == 64.0) {
            // Round: a hard edge where the material's share of the area round the point is a
            // half, the share taken wider than the B-spline's (a bell of the 5 x 5 cells round
            // the nearest one), so the cells' steps smooth into curves (diagonals are lines,
            // corners a little rounded). Soft over about a screen pixel: across a straight edge
            // the share changes by about 0.44 a cell (8 world pixels), so a screen pixel is about
            // fw * 0.055 of it. The rim is a band of its width in world pixels just outside.
            let w = roundShare(g, bv);
            let k = max(fw * 0.028, 0.002);
            a = smoothstep(0.5 - k, 0.5 + k, w);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0) {
                let out = 0.5 - byte8(rim.a) * 0.055;
                let band = smoothstep(out - k, out + k, w) * (1.0 - a);
                col = mix(col, vec4<f32>(rim.rgb, 1.0), band);
            }
        } else if (soft > 0.25 && soft < 0.75) {
            // Straight: the cell under the pixel decides; the rim is a band of the neighbouring
            // cells along the material's cells.
            let cl = floor(local / CELL);
            a = isCell(cl, bv);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0 && a < 0.5) {
                let f = local - cl * CELL;
                let r = min(byte8(rim.a), 4.0);
                var close = 0.0;
                if (f.x < r && cellAt(cl + vec2<f32>(-1.0, 0.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && cellAt(cl + vec2<f32>(1.0, 0.0)) == bv) { close = 1.0; }
                if (f.y < r && cellAt(cl + vec2<f32>(0.0, -1.0)) == bv) { close = 1.0; }
                if (CELL - f.y <= r && cellAt(cl + vec2<f32>(0.0, 1.0)) == bv) { close = 1.0; }
                if (f.x < r && f.y < r && cellAt(cl + vec2<f32>(-1.0, -1.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && f.y < r && cellAt(cl + vec2<f32>(1.0, -1.0)) == bv) { close = 1.0; }
                if (f.x < r && CELL - f.y <= r && cellAt(cl + vec2<f32>(-1.0, 1.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && CELL - f.y <= r && cellAt(cl + vec2<f32>(1.0, 1.0)) == bv) { close = 1.0; }
                col = mix(col, vec4<f32>(rim.rgb, 1.0), close);
            }
        } else {
            // Soft: the share of the area, moved by noise where it is between none and all (fine
            // ragged noise by the material's edge noise, and a slow wander), so the edge wanders.
            let w = mw[bi];
            let amp = byte8(e.y) / 32.0;
            let wobble = noise(world / CELL).x * (0.15 + amp * 0.12) + noise(world / 40.0).y * 0.9;
            let ww = clamp(w + wobble * w * (1.0 - w) * 2.0, 0.0, 1.0);
            a = smoothstep(0.15, 0.85, ww);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0) {
                // A material with a rim (water against its shore): a firmer edge, the rim a band
                // of its colour just outside it, its own picture lighter for a little inside.
                let rw = byte8(rim.a) / 16.0;
                a = smoothstep(0.44, 0.58, ww);
                let band = smoothstep(0.5 - rw, 0.5 - rw * 0.25, ww) * (1.0 - a);
                col = mix(col, vec4<f32>(rim.rgb, 1.0), band * 0.8);
                // (Water drawn as water has shallows of its own: `render/water.rs`.)
                if (info(bv, 10.0).r <= 0.0) {
                    let shallow = (1.0 - smoothstep(0.52, 0.95, ww)) * 0.5;
                    tex = vec4<f32>(mix(tex.rgb, tex.rgb * 0.8 + vec3<f32>(0.10, 0.13, 0.11) * tex.a, shallow), tex.a);
                }
            }
        }
        col = mix(col, tex, a);
    }
    if (col.a < 0.01) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(col.rgb / col.a, col.a);
}
