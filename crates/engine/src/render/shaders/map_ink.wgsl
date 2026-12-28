struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = u.Projection * u.Model * vec4<f32>(v.position, 1.0);
    out.color = v.color0;
    out.uv = v.texcoord;
    return out;
}

const DEPTH_SCALE: f32 = 63.0;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(a, b, s.y);
}

// How far (pixels) `v` is from `level`, given its change per pixel `fw`.
fn dist(v: f32, level: f32, fw: f32) -> f32 {
    return abs(v - level) / max(fw, 0.0001);
}

// A line `w` pixels wide at distance `d` pixels.
fn line(d: f32, w: f32) -> f32 {
    return clamp(w * 0.5 + 0.5 - d, 0.0, 1.0);
}

// Inside a soft mask (its 0.5 level), smoothed over a pixel.
fn inside(m: f32, fw: f32) -> f32 {
    return clamp((m - 0.5) / max(fw, 0.0001) + 0.5, 0.0, 1.0);
}

// Lines across every `step` pixels along `v` (pixels), `w` wide.
fn ruled(v: f32, step: f32, w: f32) -> f32 {
    let d = abs(fract(v / step + 0.5) - 0.5) * step;
    return line(d, w);
}

// Short wavy strokes in rows (open water).
fn waves(q: vec2<f32>) -> f32 {
    let rowh = 7.0;
    let row = floor(q.y / rowh);
    let x = q.x + hash(vec2<f32>(row, 3.1)) * 60.0;
    let seg = floor(x / 26.0);
    let t = fract(x / 26.0) * 26.0;
    let on = step(hash(vec2<f32>(seg, row)), 0.6) * step(t, 11.0) * step(0.5, t);
    let yc = row * rowh + rowh * 0.5 + sin(t / 11.0 * 6.2832) * 1.2;
    return on * line(abs(q.y - yc), 0.9);
}

// Dots on a staggered grid `sp` apart, radius `r`.
fn dots(q: vec2<f32>, sp: f32, r: f32) -> f32 {
    let row = floor(q.y / sp);
    let g = vec2<f32>(q.x / sp + 0.5 * (row - 2.0 * floor(row * 0.5)), q.y / sp);
    let f = (fract(g) - 0.5) * sp;
    return clamp(r + 0.5 - length(f), 0.0, 1.0);
}

// Scattered dots (sand).
fn grains(q: vec2<f32>) -> f32 {
    let cell = floor(q / 3.2);
    let h = hash(cell);
    let c = (cell + 0.5 + (vec2<f32>(hash(cell + 7.1), hash(cell + 3.7)) - 0.5) * 0.6) * 3.2;
    return step(h, 0.4) * clamp(1.0 - length(q - c), 0.0, 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = u.Origin + in.uv * u.Span;
    // Picture pixels, and the shown pixels the line widths are measured in.
    let q = world * u.Scale;
    let s = u.Shown;
    let full = u.Detail;
    // A hand's wobble.
    let wob = (vec2<f32>(vnoise(world / 45.0), vnoise(world / 45.0 + 17.3)) - 0.5) * (5.0 / u.Span);
    let uv = in.uv + wob;
    let a = textureSample(Texture, TextureSampler, uv);
    let b = textureSample(MaskB, MaskBSampler, uv);
    let c = textureSample(MaskC, MaskCSampler, uv);
    let fa = fwidth(a);
    let fb = fwidth(b);
    let fc = fwidth(c);
    let dw = c.b * 255.0 / DEPTH_SCALE;
    let dv = c.a * 255.0 / DEPTH_SCALE;
    let fdw = fwidth(dw);
    let fdv = fwidth(dv);
    let wq = waves(q / s);
    var ink = 0.0;

    // Water: its shore, three lines following it (one on a small map), waves in the open; none
    // of it on a bridge.
    let bridge = inside(c.g, fc.g);
    let wet = (1.0 - bridge) * inside(a.r, fa.r);
    ink = max(ink, line(dist(a.r, 0.5, fa.r), s * mix(1.5, 1.4, full)) * (1.0 - bridge));
    ink = max(ink, line(dist(dw, 0.28, fdw), s * mix(1.2, 0.9, full)) * 0.85 * wet);
    ink = max(ink, line(dist(dw, 0.7, fdw), s * 0.9) * 0.6 * wet * full);
    ink = max(ink, line(dist(dw, 1.3, fdw), s * 0.8) * 0.4 * wet * full);
    ink = max(ink, wq * smoothstep(1.6, 2.4, dw) * wet * full * 0.8);

    // Bridges: their outline and planks along the water's flow (the depth's levels).
    ink = max(ink, line(dist(c.g, 0.5, fc.g), s * 1.4));
    let planks = min(7.0, u.PerTile / 3.0);
    ink = max(ink, line(abs(fract(dw * planks + 0.5) - 0.5) / max(fdw * planks, 0.0001), s * 0.8) * bridge * 0.7 * full);

    // Ways: roads, paving and bridges between two lines.
    ink = max(ink, line(dist(a.g, 0.5, fa.g), s * mix(1.4, 1.2, full)) * 0.95);
    // Paving: dotted (on a small map a light tone).
    let paved = inside(a.b, fa.b);
    ink = max(ink, paved * mix(0.1, dots(q / s, 4.6, 0.65) * 0.55, full));
    // Fields: ruled lines and a light edge.
    let field = inside(a.a, fa.a);
    ink = max(ink, field * ruled(q.y / s, mix(2.8, 3.4, full), 0.8) * 0.55);
    ink = max(ink, line(dist(a.a, 0.5, fa.a), s * 1.0) * 0.6);
    // Floors: faint boards a quarter tile apart.
    ink = max(ink, inside(b.r, fb.r) * ruled(world.y, 8.0, s * 0.7 / u.Scale) * 0.22 * full);
    // Rugs: hatched, outlined.
    let rug = inside(b.g, fb.g);
    ink = max(ink, rug * ruled((q.x + q.y) / s * 0.7071, 3.0, 0.8) * mix(0.15, 0.5, full));
    ink = max(ink, line(dist(b.g, 0.5, fb.g), s * 1.0) * 0.8);
    // Sand: grains.
    ink = max(ink, inside(b.b, fb.b) * grains(q / s) * 0.6 * full);
    ink = max(ink, line(dist(b.b, 0.5, fb.b), s * 0.8) * 0.35);
    // Rock underfoot: broken hatching.
    let rock = inside(b.a, fb.a);
    ink = max(ink, rock * mix(0.12, ruled((q.x - q.y) / s * 0.7071, 4.0, 0.8) * step(0.45, vnoise(q / s / 5.0)) * 0.55, full));
    // The void: blank, its edge a wall with hatching outside.
    let void_in = inside(c.r, fc.r);
    ink = max(ink, line(dist(c.r, 0.5, fc.r), s * mix(2.4, 2.2, full)));
    let band = void_in * (1.0 - smoothstep(0.32, 0.45, dv));
    ink = max(ink, band * mix(0.35, ruled((q.x + q.y) / s * 0.7071, 3.0, 0.9) * 0.7, full));

    return vec4<f32>(u.Ink.rgb, u.Ink.a * clamp(ink, 0.0, 1.0));
}
