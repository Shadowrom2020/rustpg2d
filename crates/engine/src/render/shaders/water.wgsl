// The water's functions of the scene's shader (after the ground's, `ground.wgsl`): the
// ground's `surface` (a material's colour where it is drawn: the water's own for a material with a
// water look), `submerge` (what stands in the water fading below its surface), `mirror_cut` (the
// mirrored pass leaves out what is under the water) and the lamps' streaks (`fs_glow`).

// ---- Water (`render/water.rs`) ----
@group(3) @binding(8) var Field: texture_2d<f32>;
@group(3) @binding(9) var FieldSampler: sampler;
@group(3) @binding(10) var Mirror: texture_2d<f32>;
@group(3) @binding(11) var MirrorSampler: sampler;
@group(3) @binding(12) var Ripples: texture_2d<f32>;
@group(3) @binding(13) var RipplesSampler: sampler;
@group(3) @binding(14) var Foam: texture_2d<f32>;
@group(3) @binding(15) var FoamSampler: sampler;

// The picture's pixel the ground is drawn at, and how lit by the sun it is there (`fs_terrain`):
// the water divides what it mirrors by the ground's shade, which the terrain multiplies its colour
// with afterwards (the sun's shadow darkens what is seen in the water, not what it mirrors).
var<private> frag: vec2<f32>;
var<private> ground_dark: f32 = 1.0;
// Water drawn on a chasm's floor, below the ground (`render/chasm.rs`): what the ground's surface
// mirrors is not what it would mirror; only the sky is.
var<private> sunk: bool = false;

fn field_there() -> bool {
    return g.water[0].w > 0.5;
}

// The field is kept by blocks of 16 texels a side (`render::water::BLOCK`), each on a page of the
// texture with a texel of its neighbours round it, its two halves side by side (`PAGE` texels a
// side each); the table of the blocks' pages is in the texture's corner (a texel a block: the page's
// number in red and green), the pages in rows below it (`g.water[4].z` a row, from row
// `g.water[4].w` on).
const FIELD_BLOCK: f32 = 16.0;
const FIELD_PAGE: f32 = 18.0;

// Ground point `p` in the field's texels (kept between the middles of the edge texels: the texture
// clamped at the map's edge).
fn field_texels(p: vec2<f32>) -> vec2<f32> {
    return clamp(p / g.water[0].z, vec2<f32>(0.5), g.water[1].xy - vec2<f32>(0.5));
}

// The corner (texels) of the page of the block that texel place `t` is in, and `t` inside that page.
fn field_page(t: vec2<f32>) -> vec4<f32> {
    let blocks = ceil(g.water[1].xy / FIELD_BLOCK);
    let b = min(floor(t / FIELD_BLOCK), blocks - vec2<f32>(1.0));
    let e = textureLoad(Field, vec2<i32>(b), 0);
    let k = byte8(e.r) + byte8(e.g) * 256.0;
    let row = floor(k / g.water[4].z);
    let corner = vec2<f32>((k - row * g.water[4].z) * 2.0 * FIELD_PAGE, g.water[4].w + row * FIELD_PAGE);
    return vec4<f32>(corner, t - b * FIELD_BLOCK + vec2<f32>(1.0));
}

// Texel place `t` in page `pg` (`field_page`), the left half or the right, as the texture's 0..1.
fn field_uv(pg: vec4<f32>, right: bool) -> vec2<f32> {
    let x = select(0.0, FIELD_PAGE, right);
    return (pg.xy + pg.zw + vec2<f32>(x, 0.0)) / vec2<f32>(textureDimensions(Field));
}

// How far below zero the bank distances are kept (`render::water::BELOW`).
const FIELD_BELOW: f32 = 32.0;

// At ground point `p`: the distance to the bank (world pixels, below zero outside the water), to
// the bank or what stands in the water, a stream's share of its material's flow, how much the
// water runs there (0 still .. 1: `flow_ways`).
fn field_at4(p: vec2<f32>) -> vec4<f32> {
    if (!field_there()) {
        return vec4<f32>(-FIELD_BELOW, -FIELD_BELOW, 0.0, 0.0);
    }
    let f = textureSampleLevel(Field, FieldSampler, field_uv(field_page(field_texels(p)), false), 0.0);
    return vec4<f32>(f.r * 255.0 - FIELD_BELOW, f.g * 255.0 - FIELD_BELOW, f.b, f.a);
}

fn field_at(p: vec2<f32>) -> vec3<f32> {
    return field_at4(p).xyz;
}

// The map's wind: its strength (0 calm .. 1 a storm; none indoors) and way (x, z).
fn wind_strength() -> f32 {
    return g.water[5].x;
}

// The direction along the water at ground point `p` (x, z; zero where none was found).
fn field_dir(p: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(Field, FieldSampler, field_uv(field_page(field_texels(p)), true), 0.0).rg * 2.0 - 1.0;
}

// The water's material and the bed's at ground point `p` (cell values, the texel's own).
fn field_kind(p: vec2<f32>) -> vec2<f32> {
    let t = floor(field_texels(p)) + vec2<f32>(0.5);
    let pg = field_page(t);
    let k = textureLoad(Field, vec2<i32>(floor(pg.xy + pg.zw + vec2<f32>(FIELD_PAGE, 0.0))), 0);
    return vec2<f32>(byte8(k.b), byte8(k.a));
}

// The two ripple layers' slopes at `q` (a repeat a unit), mipmap level `lvl`.
fn ripples_at(q: vec2<f32>, lvl: f32) -> vec4<f32> {
    let uv = vec2<f32>(0.25) + fract(q) * 0.5;
    return textureSampleLevel(Ripples, RipplesSampler, uv, lvl) * 2.0 - 1.0;
}

fn foam_at(q: vec2<f32>, lvl: f32) -> f32 {
    let uv = vec2<f32>(0.25) + fract(q) * 0.5;
    return textureSampleLevel(Foam, FoamSampler, uv, lvl).r;
}

fn rot2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

// Rings where rain drops fall: their slopes at `p` (world pixels), in `amount` of the cells.
fn rain_rings(p: vec2<f32>, t: f32, amount: f32) -> vec2<f32> {
    var s = vec2<f32>(0.0);
    let cell = 13.0;
    let c = floor(p / cell);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let id = c + vec2<f32>(f32(i), f32(j));
            let h = hash2(id);
            if (h.x > amount) {
                continue;
            }
            let centre = (id + vec2<f32>(0.2) + 0.6 * hash2(id + vec2<f32>(7.0, 3.0))) * cell;
            let ph = fract(t * 1.1 + h.y);
            let dv = p - centre;
            let dist = length(dv);
            let x = dist - ph * 10.0;
            let ring = exp(-x * x * 0.8) * (1.0 - ph) * (1.0 - ph);
            s += dv / max(dist, 0.001) * ring * 0.9;
        }
    }
    return s;
}

// The surface's slopes at world point `world` (`fw`: world pixels a screen pixel) for a stream of
// `flow` pixels a second at most where it runs fully (`runs`: 0 still .. 1): two layers of ripples
// carried by the flow (a stream along its course, still water drifting with the map's wind, its
// crests across the wind, calmer or rougher with its strength, a fine chop in a strong wind), each
// in two phases half a period apart that take over from each other before they jump back, bent by
// slow noise; the rain's rings. Also gives the foam's pattern carried the same way (z) and how much
// it runs as a stream (w; below zero: the white caps a strong wind raises on still water, as -1..0).
fn water_slope(world: vec2<f32>, fw: f32, flow_max: f32, d: f32, share: f32, runs: f32) -> vec4<f32> {
    let t = u._Time.x;
    // (Faster in the middle, but not much: ripples carried at very different speeds side by side
    // shear into chevrons within a period.)
    let speed = flow_max * (0.72 + 0.28 * share) * runs;
    var dir = field_dir(world);
    if (length(dir) > 0.2) {
        dir = normalize(dir);
    }
    let stream = smoothstep(1.0, 6.0, speed);
    let ws = wind_strength();
    let wdir = g.water[1].zw;
    let across_dir = vec2<f32>(-wdir.y, wdir.x);
    // (Still water drifts with the wind: 1.5 pixels a second in a calm, 4 in a breeze, 12.5 in a storm.)
    let flow = mix(wdir * (1.5 + 11.0 * ws), dir * speed, stream);
    let bend = noise(world / 160.0 + vec2<f32>(t * 0.019, -t * 0.015)) * 6.0;
    var p = world + bend;
    // (Crests across the wind: the ripples squeezed along it, on still water.)
    let squeezed = wdir * dot(p, wdir) * mix(1.0, 1.5, ws) + across_dir * dot(p, across_dir);
    p = mix(squeezed, p, stream);
    // (The period's start varies slowly over the water: no pulse seen all at once.)
    let off = noise(world / 310.0 + vec2<f32>(5.3, 1.7)).x * 1.2;
    let ph0 = fract(t * 0.8 + off);
    let ph1 = fract(t * 0.8 + off + 0.5);
    let w0 = 1.0 - abs(2.0 * ph0 - 1.0);
    let sA = 1.0 / 300.0;
    let sB = 1.0 / 430.0;
    let lvlA = clamp(log2(max(fw * 256.0 * sA, 1e-4)) + 0.3, 0.0, 3.0);
    let lvlB = clamp(log2(max(fw * 256.0 * sB, 1e-4)) + 0.3, 0.0, 3.0);
    let s0 = flow * (ph0 / 0.8);
    let s1 = flow * (ph1 / 0.8);
    let a0 = ripples_at((p - s0) * sA, lvlA).xy;
    let a1 = ripples_at((p - s1) * sA + vec2<f32>(0.37, 0.61), lvlA).xy;
    let b0 = ripples_at(rot2(p - s0 * 1.3, 0.9) * sB, lvlB).zw;
    let b1 = ripples_at(rot2(p - s1 * 1.3, 0.9) * sB + vec2<f32>(0.53, 0.19), lvlB).zw;
    // (Two layers blended lose some of their contrast: given back.)
    let keep = 1.0 / sqrt(w0 * w0 + (1.0 - w0) * (1.0 - w0));
    var slope = (mix(a1, a0, w0) + mix(b1, b0, w0) * 0.7) * keep * (0.8 + 0.2 * stream);
    // Still water by the wind: nearly a mirror in a calm, as before 0.42 in a breeze, choppy in a
    // storm with a fine chop running with the wind on top.
    let amp = select(1.0 + 1.2 * (ws - 0.25), 0.12 + 3.52 * ws, ws < 0.25);
    var chop = vec2<f32>(0.0);
    var caps = 0.0;
    if (ws > 0.5 && stream < 0.99) {
        let sC = 1.0 / 110.0;
        let lvlC = clamp(log2(max(fw * 256.0 * sC, 1e-4)) + 0.3, 0.0, 3.0);
        chop = ripples_at(rot2(world - wdir * t * 22.0, 2.1) * sC, lvlC).xy * (ws - 0.5) * 1.6;
        // (White caps: patches of foam drifting with the wind, coming and going slowly where the
        // noise says, not all at once.)
        let lvlF = clamp(log2(max(fw * 256.0 / 95.0, 1e-4)), 0.0, 3.0);
        let fc = foam_at((world - wdir * t * 14.0) / 95.0 + vec2<f32>(0.31, 0.17), lvlF);
        let gust = smoothstep(0.05, 0.35, noise(world / 140.0 + wdir * t * 0.03 + vec2<f32>(t * 0.02, 0.0)).x);
        caps = smoothstep(0.55, 1.0, ws) * smoothstep(0.62, 0.85, fc) * gust * (1.0 - stream);
    }
    slope = slope * mix(amp, 1.0, stream) + chop * (1.0 - stream);
    if (g.water[0].y > 0.0) {
        slope += rain_rings(world, t, g.water[0].y * 0.6);
    }
    let ff = clamp(log2(max(fw * 256.0 / 170.0, 1e-4)), 0.0, 3.0);
    let fa = mix(foam_at((p - s1) / 170.0 + vec2<f32>(0.21, 0.77), ff), foam_at((p - s0) / 170.0, ff), w0);
    return vec4<f32>(slope, fa, select(stream * smoothstep(12.0, 24.0, speed), -caps, caps > 0.0));
}

// The sea's swell: its slopes at `world` and its height (z), three long waves travelling with the
// wind (the longer the faster, as in deep water), higher the stronger the wind.
fn sea_swell(world: vec2<f32>, t: f32, rough: f32) -> vec3<f32> {
    let wd = g.water[1].zw;
    var s = vec2<f32>(0.0);
    var h = 0.0;
    var lens = array<f32, 3>(230.0, 150.0, 97.0);
    var turns = array<f32, 3>(0.0, 0.35, -0.3);
    var amps = array<f32, 3>(1.0, 0.6, 0.35);
    for (var k = 0; k < 3; k++) {
        let dk = rot2(wd, turns[k]);
        let kk = 6.2831853 / lens[k];
        let c = 2.4 * sqrt(lens[k]);
        let ph = kk * (dot(world, dk) - c * t) + f32(k) * 1.7;
        let a = amps[k] * (0.6 + 0.8 * rough);
        h += a * sin(ph);
        s += dk * a * cos(ph) * kk * 9.0;
    }
    return vec3<f32>(s, h);
}

// Where a wave coming in to the shore is at a distance `d` from the bank at `world`: 0..1 through
// its period (0 its crest arriving), a wave every 4.5 seconds, 2.4 tiles apart, the lines wandering
// a little along the shore.
fn sea_wave(world: vec2<f32>, d: f32, t: f32) -> f32 {
    let wob = noise(world / 90.0 + vec2<f32>(t * 0.05, 0.0)).x * 14.0;
    return fract((d + wob) / 78.0 + t / 4.5);
}

// Material `v`'s water look (`render/ground.rs`, rows 10 to 12 of the table): (foam, reflect, the
// sea: 0 not, 0.5 without surf, 1 with it),
// the shallows' colour and how far the bed shows (pixels), the deep colour and the flow (pixels a
// second).
fn water_look(v: f32) -> array<vec4<f32>, 3> {
    let a = info(v, 10.0);
    let b = info(v, 11.0);
    let c = info(v, 12.0);
    return array<vec4<f32>, 3>(vec4<f32>(a.b, a.a, a.g, 0.0), vec4<f32>(b.rgb, byte8(b.a)), vec4<f32>(c.rgb, byte8(c.a) / 4.0));
}

// The water of material `v` at world point `world` (`fw`: world pixels a screen pixel).
fn water_surface(v: f32, world: vec2<f32>, fw: f32) -> vec4<f32> {
    let t = u._Time.x;
    let look = water_look(v);
    let f4 = field_at4(world);
    let f = f4.xyz;
    // (How much of the field's banks show: none on a coarse field drawn while the detailed one is
    // made, whose banks are up to a texel of 64 px off, then fading in: `Field::detail_from`.)
    let detail = clamp(g.water[0].w - 1.0, 0.0, 1.0);
    let d = select(40.0, mix(40.0, max(f.x, 0.0), detail), field_there());
    let dob = select(40.0, mix(40.0, f.y, detail), field_there());
    var s = water_slope(world, fw, look[2].w, d, f.z, f4.w);
    // The sea: a swell travelling with the wind that fades in the shallows, where the waves coming
    // in to the shore rise from it (lighter crests, a little foam near the bank) and break as surf.
    let sea = look[0].z > 0.25;
    let rough = wind_strength();
    var crest = 0.0;
    var surf = 0.0;
    var swell_h = 0.0;
    if (sea) {
        let sw = sea_swell(world, t, rough);
        let out = smoothstep(20.0, 120.0, d);
        s = vec4<f32>(s.xy * 0.8 + sw.xy * mix(0.25, 1.0, out), s.zw);
        swell_h = sw.z * out;
        if (field_there()) {
            // (Toward the land: down the bank distance's slope.)
            let e = 4.0;
            let gx = field_at(world + vec2<f32>(e, 0.0)).x - field_at(world - vec2<f32>(e, 0.0)).x;
            let gz = field_at(world + vec2<f32>(0.0, e)).x - field_at(world - vec2<f32>(0.0, e)).x;
            let toland = -normalize(vec2<f32>(gx, gz) + vec2<f32>(1e-4));
            let x = sea_wave(world, d, t);
            // (Steep in front, long behind: the crest's face toward the land; in sets of higher and
            // lower waves along the shore.)
            let shape = smoothstep(0.0, 0.16, x) * (1.0 - smoothstep(0.16, 0.8, x));
            let sets = clamp(0.55 + 1.1 * noise(world / 140.0 + vec2<f32>(t * 0.04, -t * 0.03)).y, 0.15, 1.0);
            let near = smoothstep(180.0, 100.0, d) * smoothstep(2.0, 18.0, d) * sets;
            let amp = (0.6 + 0.8 * rough) * near;
            let dshape = (smoothstep(0.0, 0.16, x + 0.02) * (1.0 - smoothstep(0.16, 0.8, x + 0.02)) - shape) / 0.02;
            s = vec4<f32>(s.xy - toland * dshape * amp * 0.09, s.zw);
            crest = shape * near;
            if (look[0].z > 0.75) {
                // The surf: the crest breaks in the last tiles into a band of white water, the foam
                // it leaves behind fading over seconds.
                let breaking = smoothstep(90.0, 28.0, d) * (0.8 + 0.6 * rough);
                let behind = exp(-max(x - 0.08, 0.0) * 4.5) * step(0.06, x);
                let lace = foam_at((world + vec2<f32>(t * 3.0, t * 1.0)) / 60.0, 0.0);
                surf = clamp((smoothstep(0.0, 0.06, x) * (1.0 - smoothstep(0.06, 0.3, x)) * 1.4 + behind * 0.6) * breaking * max(sets, 0.5) * smoothstep(0.25, 0.6, lace + 0.2), 0.0, 1.0) * detail;
            }
        }
    }
    let n = normalize(vec3<f32>(-s.x * 0.2, 1.0, -s.y * 0.2));
    // Depth: clear and showing its bed at the bank, darker further out.
    let deep = pow(smoothstep(4.0, 110.0, d), 0.6);
    let clear = exp(-max(d - 2.0, 0.0) / max(look[1].w, 1.0));
    let refr = n.xz * (3.0 + 9.0 * (1.0 - clear));
    let kind = field_kind(world);
    var bed: vec3<f32>;
    if (field_there() && kind.y > 0.5) {
        bed = texel(kind.y, world + refr, fw).rgb;
    } else {
        bed = vec3<f32>(0.52, 0.47, 0.36) * (0.85 + noise((world + refr) / 7.0).x * 0.4);
    }
    // Caustics on the bed by day: the foam's pattern, drifting.
    let fl = clamp(log2(max(fw * 256.0 / 150.0, 1e-4)), 0.0, 3.0);
    let caust = foam_at((world + refr * 2.0 + vec2<f32>(t * 2.5, t * 1.7)) / 150.0, fl);
    bed = bed * (0.85 + 0.5 * (caust - 0.4) * g.water[2].w);
    let shallow = look[1].rgb;
    var body0 = mix(shallow, look[2].rgb, deep);
    if (sea) {
        // (Deeper and bluer far out, the bed long gone; lighter on the swell's and the waves' crests.)
        body0 = mix(body0, look[2].rgb * vec3<f32>(0.55, 0.7, 0.95), smoothstep(110.0, 220.0, d));
        body0 = body0 * (1.0 + swell_h * 0.06) + vec3<f32>(0.06, 0.15, 0.13) * crest;
    }
    // (The bed seen through the shallows takes the water's colour.)
    var body = mix(body0, mix(bed, shallow, 0.3) * 0.9, clear);
    // The ripples lit by the key light a little (they show without a reflection too).
    let key = normalize(g.key.xyz);
    body = body * (1.0 + clamp((dot(n, key) - key.y) * 1.6, -0.18, 0.18));
    // What the surface mirrors: the sky of the hour and the weather...
    let v3 = normalize(g.camera.xyz);
    let r = reflect(-v3, n);
    let sky = mix(g.water[3].rgb, g.water[2].rgb, smoothstep(0.1, 0.9, r.y));
    let fres = 0.02 + 0.98 * pow(1.0 - max(dot(n, v3), 0.0), 5.0);
    let rk = clamp(look[0].y * ((0.35 + 0.65 * deep) * (1.0 - 0.6 * clear) + 2.6 * fres), 0.0, 0.9);
    // (The sky is shaded with the water: where the sun's shadow lies, what casts it hides the sky
    // too. What is mirrored is not: the ground's shade is taken out of it beforehand.)
    let dark = max(ground_dark, 0.05);
    var refl = sky;
    if (g.water[0].x > 0.5 && g.water[0].x < 1.5 && !sunk) {
        // ...what stands at or over it, drawn mirrored this frame...
        let uv = frag * g.time.yz + n.xz * vec2<f32>(0.012, 0.02);
        let m = textureSampleLevel(Mirror, MirrorSampler, uv, 0.0);
        refl = m.rgb * 1.15 * mix(1.0, dark, 0.4) / dark + sky * (1.0 - m.a);
    }
    // ...and a glint toward the sun or the moon, sparkles on the ripples.
    let l = normalize(g.sun.xyz);
    let sl = max(dot(r, l), 0.0);
    let hv = normalize(l + v3);
    let glint = (pow(sl, 500.0) * 5.0 + pow(sl, 40.0) * 0.18 + pow(max(dot(n, hv), 0.0), 700.0) * 2.5) * g.water[2].w;
    // Foam at the bank and round what stands in the water, carried by the flow as the ripples.
    let edge = 1.0 - smoothstep(0.0, 7.0, dob + (s.z - 0.5) * 6.0);
    var foam = edge * smoothstep(0.35, 0.8, s.z + edge * 0.35) * mix(1.0, 0.6, step(0.5, d - dob));
    foam += max(s.w, 0.0) * smoothstep(0.8, 0.97, s.z) * 0.25;
    foam = clamp(foam, 0.0, 1.0) * look[0].x * detail;
    // (A strong wind's white caps on still water.)
    foam = max(foam, -min(s.w, 0.0) * 0.9);
    if (sea) {
        foam = max(foam, crest * smoothstep(70.0, 30.0, d) * smoothstep(0.5, 0.85, s.z + 0.15) * 0.6 * detail);
    }
    // (By night and at dusk the water is lifted a little: a pond still reads as water under the
    // light map.)
    let lift = 1.0 + g.water[4].y;
    var col = mix(body * lift, refl * lift, rk) + g.key_color.rgb * glint * 1.5;
    col = mix(col, vec3<f32>(0.80, 0.86, 0.85) * mix(1.0 / dark, 1.0, 0.85) * lift, foam * 0.85);
    // (The surf's white water isn't lifted at night: it is no brighter than the sand beside it.)
    col = mix(col, vec3<f32>(0.82, 0.88, 0.87) * mix(1.0 / dark, 1.0, 0.85), surf * 0.85);
    if (sea && field_there()) {
        // A haze where the sea meets the map's edge (the horizon's colour).
        let size = g.water[1].xy * g.water[0].z;
        let e = min(min(world.x, world.y), min(size.x - world.x, size.y - world.y));
        col = mix(col, g.water[3].rgb * lift, (1.0 - smoothstep(0.0, 200.0, e)) * 0.55);
    }
    return vec4<f32>(col, 1.0);
}

// The ground beside a sea with surf: wet and darker near the water, a film of water running up
// fast as each wave arrives and drawing back slowly (further in a stronger wind), foam at its front.
fn sea_shore(col: vec4<f32>, world: vec2<f32>) -> vec4<f32> {
    let f = field_at(world);
    if (f.x < 0.5 - FIELD_BELOW || f.x > 0.5) {
        return col;
    }
    let k = field_kind(world).x;
    if (k < 0.5 || info(k, 10.0).g < 0.75) {
        return col;
    }
    let t = u._Time.x;
    let land = -f.x;
    let x = sea_wave(world, 0.0, t);
    let up = select(smoothstep(0.0, 0.25, x), 1.0 - smoothstep(0.25, 1.0, x), x > 0.25);
    let reach = (6.0 + 9.0 * max(wind_strength(), 0.3)) * up;
    var c = col.rgb;
    let wet = 1.0 - smoothstep(0.0, 15.0, land);
    c = c * mix(1.0, 0.62, wet);
    let film = 1.0 - smoothstep(reach - 1.5, reach, land);
    let front = (1.0 - smoothstep(0.0, 1.5, abs(land - reach + 0.8))) * step(1.0, reach);
    let lace = foam_at((world + vec2<f32>(t * 2.0, 0.0)) / 60.0, 0.0);
    c = mix(c, c * 0.8 + g.water[3].rgb * 0.25, film * 0.7);
    c = mix(c, vec3<f32>(0.85, 0.9, 0.9), front * smoothstep(0.3, 0.6, lace) * 0.85);
    return vec4<f32>(c, col.a);
}

// Material `v`'s surface at `world` (its texture with its shore, or the water's): what the ground
// draws of it (`ground_at`).
fn surface(v: f32, world: vec2<f32>, fw: f32, d: f32) -> vec4<f32> {
    if (info(v, 10.0).r > 0.0) {
        return water_surface(v, world, fw);
    }
    let c = shore(v, texel(v, world, fw), d);
    // (Beside a sea with surf: the shore it runs up; only on maps that have one.)
    if (g.water[5].w > 0.5 && field_there()) {
        return sea_shore(c, world);
    }
    return c;
}

// How high the water's surface reaches on what stands at ground point `p` (world pixels: a few
// pixels, higher where it is deeper; below zero where there is no water) and the water's colour
// there.
fn waterline(p: vec2<f32>) -> vec4<f32> {
    let f = field_at(p);
    if (f.x <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let d = f.x;
    let look = water_look(field_kind(p).x);
    let wc = mix(look[1].rgb, look[2].rgb, smoothstep(4.0, 120.0, d));
    return vec4<f32>(wc, mix(2.0, 6.0, smoothstep(0.0, 64.0, d)) * smoothstep(0.0, 4.0, d));
}

// What stands in the water fades below its surface toward the water's colour, with a light line
// where it meets it.
fn submerge(p: vec3<f32>, nn: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    // (Not what faces the sky: a boat's floor is inside its hull.)
    if (p.y > 12.0 || !field_there() || nn.y > 0.6) {
        return c;
    }
    let wl = waterline(p.xz);
    if (wl.w <= 0.0 || p.y > wl.w + 1.0) {
        return c;
    }
    let k = clamp((wl.w - p.y) / max(wl.w, 0.5), 0.0, 1.0);
    var o = c;
    if (p.y < wl.w) {
        o = mix(c * 0.85, wl.rgb, clamp(0.4 + 0.55 * k, 0.0, 0.95));
    }
    let line = (1.0 - smoothstep(0.0, 1.0, abs(p.y - wl.w))) * 0.4 * smoothstep(0.0, 4.0, wl.w);
    return mix(o, vec3<f32>(0.85, 0.9, 0.9), line);
}

// The mirrored pass leaves out what is under the water's surface, and what lies on the ground
// (flat things, the bottoms of boxes: mirrored in place they would only draw their edges' lines).
fn mirror_cut(p: vec3<f32>) -> bool {
    if (g.water[0].x < 1.5 || p.y > 12.0) {
        return false;
    }
    if (p.y < 1.5) {
        return true;
    }
    if (!field_there()) {
        return false;
    }
    return p.y < waterline(p.xz).w;
}

// The lamps' streaks on the water (drawn after the scene into a picture of their own, added after
// the light map: the night doesn't dim them).
@fragment
fn fs_glow(i: VertexOut) -> @location(0) vec4<f32> {
    // Lava down a chasm (`render/chasm.rs`) glows after the light map, more at night: its walls
    // toward their foot (`extra.w`: minus the floor's kind, `tint.a` the depth), its floor.
    let night = 1.0 - clamp(max(max(g.ambient.r, g.ambient.g), g.ambient.b), 0.0, 1.0);
    if ((i.extra.w < -0.5 || i.tint.w < -0.5) && chasm_past_edge(i.world)) {
        discard;
    }
    if (i.extra.w < -0.5) {
        let f = clamp(-i.world.y / max(abs(i.tint.a), 1.0), 0.0, 1.0);
        return vec4<f32>(vec3<f32>(1.0, 0.38, 0.1) * pow(f, 2.5) * (0.15 + 0.85 * night), 0.0);
    }
    if (i.tint.w < -0.5) {
        if (!chasm_floor_here(i.world.xz - i.extra.xy, i.tint.x)) {
            discard;
        }
        let nz = noise(i.world.xz / 30.0 + vec2<f32>(g.time.x * 0.1, 0.0)).x;
        return vec4<f32>(vec3<f32>(1.0, 0.45, 0.12) * (0.55 + nz) * (0.1 + 0.6 * night), 0.0);
    }
    // (No streaks over a chasm's hole: the water there is down on its floor.)
    if (i.tint.w > 1.5 && chasm_mask(i.world.xz - i.extra.xy) > 0.5) {
        discard;
    }
    let world = i.world.xz;
    let f = field_at(world);
    if (f.x <= 0.0) {
        discard;
    }
    u._Time = vec4<f32>(g.time.x, 0.0, 0.0, 0.0);
    let t = g.time.x;
    let q = ripples_at((world + g.water[1].zw * t * 4.0) / 300.0, 1.0).xy + ripples_at(rot2(world - g.water[1].zw * t * 5.0, 0.9) / 430.0, 1.0).zw * 0.7;
    let n = normalize(vec3<f32>(-q.x * 0.2, 1.0, -q.y * 0.2));
    let uv = i.clip.xy * g.time.yz;
    var c = vec3<f32>(0.0);
    let count = u32(g.ambient.w);
    for (var k = 0u; k < count; k++) {
        let a = g.lamps[3u * k];
        let col = g.lamps[3u * k + 1u];
        let im = g.view_proj * vec4<f32>(a.x, -a.w, a.y, 1.0);
        let ui = vec2<f32>(im.x * 0.5 + 0.5, 0.5 - im.y * 0.5);
        let dp = (uv - ui) / g.time.yz + n.xz * vec2<f32>(18.0, 8.0);
        let streak = exp(-dp.x * dp.x / 40.0 - dp.y * dp.y / 1800.0) + exp(-dp.x * dp.x / 400.0 - dp.y * dp.y / 6000.0) * 0.15;
        c += col.rgb * col.a * streak;
    }
    let a = smoothstep(0.0, 3.0, f.x) * 0.9;
    return vec4<f32>(c * a, 0.0);
}
