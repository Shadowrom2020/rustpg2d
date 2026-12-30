struct Globals {
    view_proj: mat4x4<f32>,
    light: mat4x4<f32>,
    key: vec4<f32>,
    sun: vec4<f32>,
    shade: vec4<f32>,
    sky: vec4<f32>,
    earth: vec4<f32>,
    key_color: vec4<f32>,
    camera: vec4<f32>,
    time: vec4<f32>,
    ambient: vec4<f32>,
    to_ground: array<vec4<f32>, 2>,
    // A lamp: (under it x, z, its circle's radius, its height), (its colour, its strength),
    // (its circle's middle x, y, how much it lights from its side: less near the list's end on a black map, -).
    lamps: array<vec4<f32>, 24>,
    // The water's (`render::water::globals`).
    water: array<vec4<f32>, 6>,
    // Inside a building: how many patches and casters follow (`indoor`).
    indoor: vec4<f32>,
    // A window's patch of daylight: (corner x, y, first edge x, y), (second edge x, y, soft, -),
    // (colour, strength).
    patches: array<vec4<f32>, 12>,
    // A light casting shadows inside: its camera (four columns), (its part of the shadow map: left,
    // width; a texel, the depth bias), (1 a lamp, 2 a patch; its number).
    casters: array<vec4<f32>, 12>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> Bones: array<vec4<f32>>;
@group(1) @binding(0) var Texture: texture_2d<f32>;
@group(1) @binding(1) var TextureSampler: sampler;
// What of the texture glows (a model's emissive texture; black without one): added after the light.
@group(1) @binding(2) var Emissive: texture_2d<f32>;
@group(1) @binding(3) var EmissiveSampler: sampler;
@group(2) @binding(0) var ShadowMap: texture_depth_2d;
@group(2) @binding(1) var ShadowSampler: sampler_comparison;
// The ground's: the materials' atlas and table, the noise, what lies on the ground (the water's
// four textures follow, `render/water/`).
@group(3) @binding(0) var Atlas: texture_2d<f32>;
@group(3) @binding(1) var AtlasSampler: sampler;
@group(3) @binding(2) var Info: texture_2d<f32>;
@group(3) @binding(3) var InfoSampler: sampler;
@group(3) @binding(4) var Noise: texture_2d<f32>;
@group(3) @binding(5) var NoiseSampler: sampler;
@group(3) @binding(6) var Flats: texture_2d<f32>;
@group(3) @binding(7) var FlatsSampler: sampler;

// What the ground's functions read as the 2D material's uniforms (`render/ground.rs`), set by
// `fs_terrain` from its chunk.
struct GroundUniforms {
    Origin: vec2<f32>,
    AtlasPx: vec2<f32>,
    _Time: vec4<f32>,
};
var<private> u: GroundUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(9) extra: vec4<f32>,
    // (A still prop: its sway in the wind, `swayed`; nothing else uses it.)
    @location(10) skin: vec4<f32>,
};

// World point `p` of a prop swaying in the wind (`skin`: how far its top sways, the height of its
// foot and of its top above that, world pixels): moved sideways by the sway times its height's
// share squared, so the foot stays and the crown moves most; two slow waves whose phase follows
// where the prop stands, so neighbours sway out of step. The map's wind (`g.water[1].zw` its way,
// `g.water[5].x` its strength) leads: the sway runs along the way it blows (a little across), as
// much as a prop's own sway in a breeze, hardly any in a calm, three times as much and faster in a
// storm, the crown leaning with it the stronger it blows. The time is the frame's clock (a fixed
// step's in tests and kept pictures).
fn swayed(p: vec3<f32>, skin: vec4<f32>, at: vec3<f32>) -> vec3<f32> {
    if (skin.x <= 0.0) {
        return p;
    }
    let h = clamp((p.y - skin.y) / skin.z, 0.0, 1.0);
    let phase = at.x * 0.013 + at.z * 0.021;
    let ws = g.water[5].x;
    let way = g.water[1].zw;
    let t = g.time.x * (1.0 + 0.6 * ws);
    let a = sin(t * 1.3 + phase) * 0.8 + sin(t * 2.3 + phase * 1.7) * 0.2;
    let b = sin(t * 1.1 + phase * 0.6 + 1.0) * 0.35;
    let much = select(1.0 + 2.67 * (ws - 0.25), 0.1 + 3.6 * ws, ws < 0.25);
    let lean = ws * ws * 1.6;
    let side = way * (a * much + lean) + vec2<f32>(-way.y, way.x) * (b * much);
    return p + vec3<f32>(side.x, 0.0, side.y) * (skin.x * h * h);
}

// (Invariant: a see-through mesh's depth pass and its colour pass reach the same depths.)
struct VertexOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) n: vec3<f32>,
    @location(3) world: vec3<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) extra: vec4<f32>,
};

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let p = vec4<f32>(swayed((m * vec4<f32>(v.position, 1.0)).xyz, v.skin, v.m3.xyz), 1.0);
    var o: VertexOut;
    o.clip = g.view_proj * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = (m * vec4<f32>(v.normal.xyz, 0.0)).xyz;
    // (A model lying pressed flat, `lying`: its faces turned to the sky, as the ground's.)
    if (v.extra.z < -0.5) {
        o.n = vec3<f32>(0.0, 1.0, 0.0);
    }
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = v.extra;
    return o;
}

// A skinned mesh's vertex (a figure): the batch's, the instance's and four bones with weights.
struct SkinIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(9) extra: vec4<f32>,
    @location(10) skin: vec4<f32>,
    @location(11) joints: vec4<u32>,
    @location(12) weights: vec4<f32>,
};

// Bone `i` of the frame: three rows of a 3 x 4 matrix.
fn bone(i: u32) -> mat4x4<f32> {
    let a = Bones[i * 3u];
    let b = Bones[i * 3u + 1u];
    let c = Bones[i * 3u + 2u];
    return mat4x4<f32>(vec4<f32>(a.x, b.x, c.x, 0.0), vec4<f32>(a.y, b.y, c.y, 0.0), vec4<f32>(a.z, b.z, c.z, 0.0), vec4<f32>(a.w, b.w, c.w, 1.0));
}

// The vertex's bones blended by their weights (`Model::skin`), from the instance's first bone.
fn skinning(v: SkinIn) -> mat4x4<f32> {
    let base = u32(v.skin.x + 0.5);
    var m = mat4x4<f32>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    if (v.weights.x > 0.0) {
        m = m + bone(base + v.joints.x) * v.weights.x;
    }
    if (v.weights.y > 0.0) {
        m = m + bone(base + v.joints.y) * v.weights.y;
    }
    if (v.weights.z > 0.0) {
        m = m + bone(base + v.joints.z) * v.weights.z;
    }
    if (v.weights.w > 0.0) {
        m = m + bone(base + v.joints.w) * v.weights.w;
    }
    return m;
}

// Normal `n` turned by skin matrix `s` (`model::skin_normal`): by the inverse transpose of its
// 3 x 3 part as the cofactors, the determinant's sign kept (a bone scaled unevenly, a squashed
// ooze, tilts it the right way); not unit length.
fn skin_normal(s: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = s[0].xyz;
    let c1 = s[1].xyz;
    let c2 = s[2].xyz;
    let cof = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    return select(cof, -cof, dot(c0, cross(c1, c2)) < 0.0);
}

// A figure: skinned, then placed by its instance. `extra` goes on as the meshes' (x: the shade
// near the ground), with the skin's cut (z: nothing drawn below that height; 0 none) and flash
// (w: drawn as the tint's colour, the hit flash).
@vertex
fn vs_skin(v: SkinIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let s = skinning(v);
    let p = m * (s * vec4<f32>(v.position, 1.0));
    let sn = skin_normal(s, v.normal.xyz);
    let len = length(sn);
    var o: VertexOut;
    o.clip = g.view_proj * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = (m * vec4<f32>(select(vec3<f32>(0.0), sn / len, len > 0.000001), 0.0)).xyz;
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = vec4<f32>(v.extra.x, v.extra.y, v.skin.y, v.skin.z);
    return o;
}

@vertex
fn vs_shadow_skin(v: SkinIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let p = m * (skinning(v) * vec4<f32>(v.position, 1.0));
    var o: VertexOut;
    o.clip = g.light * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0, 0.0, v.skin.y, 0.0);
    return o;
}

// Whether the face at world point `world` is seen edge-on from the camera (within EDGE_ON of it):
// a thin card (a half-card of a tree's crown) turned along the view shows only as a line of its
// texels squeezed together, so its fragments are dropped. A closed mesh loses nothing by it: no
// face is culled, the faces behind a grazing one fill its few pixels. Its geometric normal from the
// world point's derivatives (called where control flow is uniform); no camera direction (the shadow
// views'): never.
const EDGE_ON: f32 = 0.06;
fn edge_on(world: vec3<f32>) -> bool {
    let n = cross(dpdx(world), dpdy(world));
    let l = length(n);
    return l > 0.0 && dot(g.camera.xyz, g.camera.xyz) > 0.25 && abs(dot(n / l, normalize(g.camera.xyz))) < EDGE_ON;
}

// Below a figure's cut (sitting without a clip of its own: the legs go).
fn cut_off(i: VertexOut) -> bool {
    return i.extra.z > 0.0 && i.world.y < i.extra.z;
}

// A card: the quad's corner (x along, y up) placed by its instance (m0 along, m1 up, m3 the
// bottom-left corner; m2 its anchor and whether its texture is straight), `extra` its picture.
fn card_point(v: VertexIn) -> vec3<f32> {
    return v.m3.xyz + v.m0.xyz * v.position.x + v.m1.xyz * v.position.y;
}

fn card_uv(v: VertexIn) -> vec2<f32> {
    return vec2<f32>(mix(v.extra.x, v.extra.z, v.position.x), mix(v.extra.w, v.extra.y, v.position.y));
}

// A card is tested nearer the camera than it stands by m0.w (world pixels, along the view's own
// direction: on the same pixels), as the depth order drew it (`card_bias`).
@vertex
fn vs_card(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(p + g.camera.xyz * v.m0.w, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = g.camera.xyz;
    o.world = p;
    o.tint = v.tint;
    o.extra = vec4<f32>(v.m2.w, 0.0, 0.0, 1.0);
    return o;
}

// What was drawn flat: its corners already in the scene, pushed toward the camera by m0.w as a
// card; extra.x how it was drawn (0 plain, 1 premultiplied, 2 a silhouette).
@vertex
fn vs_loose(v: VertexIn) -> VertexOut {
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(v.position + g.camera.xyz * v.m0.w, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.n = g.camera.xyz;
    o.world = v.position;
    o.tint = v.tint;
    o.extra = v.extra;
    return o;
}

// A lit pane: the quad placed as a card (no push), its picture in `extra`, its strength in the
// tint's alpha.
@vertex
fn vs_pane(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(p, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = g.camera.xyz;
    o.world = p;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// How lit point `p` is by the sun (1 = lit, 0 = in shadow): nine filtered comparisons.
fn lit_at(p: vec3<f32>) -> f32 {
    if (g.sun.w < 0.5) {
        return 1.0;
    }
    let q = g.light * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || q.z >= 1.0) {
        return 1.0;
    }
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(ShadowMap, ShadowSampler, uv + vec2<f32>(f32(x), f32(y)) * g.shade.w, q.z - g.shade.z);
        }
    }
    return s / 9.0;
}

// The light map's glow at `d` (0 its middle, 1 its edge): `lighting::LightPass`'s picture.
fn glow(d: f32) -> f32 {
    let a = clamp((1.0 - d) * 1.8, 0.0, 1.0);
    return a * a * (3.0 - 2.0 * a);
}

// How much of window patch `j`'s light lies on ground point `q` (0..1): inside its parallelogram,
// its edges soft (as `interior::patch_picture`).
fn patch_cover(j: u32, q: vec2<f32>) -> f32 {
    let a = g.patches[3u * j];
    let b = g.patches[3u * j + 1u];
    let d = q - a.xy;
    let det = a.z * b.y - a.w * b.x;
    if (abs(det) < 0.0001) {
        return 0.0;
    }
    let s = (d.x * b.y - d.y * b.x) / det;
    let t = (a.z * d.y - a.w * d.x) / det;
    let soft = max(b.z, 0.001);
    return smoothstep(0.0, soft, s) * smoothstep(0.0, soft, 1.0 - s) * smoothstep(0.0, soft, t) * smoothstep(0.0, soft, 1.0 - t);
}

// How lit point `p` (its surface turned `n`) is by caster `k` (1 lit, 0 in its shadow): its part
// of the shadow map, nine filtered comparisons; a lamp's camera in perspective.
fn caster_seen(k: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let base = 6u * k;
    let m = mat4x4<f32>(g.casters[base], g.casters[base + 1u], g.casters[base + 2u], g.casters[base + 3u]);
    let at = g.casters[base + 4u];
    let q = m * vec4<f32>(p + n * 2.0, 1.0);
    if (q.w <= 0.0001) {
        return 1.0;
    }
    let c = q.xyz / q.w;
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || c.z >= 1.0 || c.z <= 0.0) {
        return 1.0;
    }
    let a = vec2<f32>(at.x + uv.x * at.y, uv.y * at.y);
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(ShadowMap, ShadowSampler, a + vec2<f32>(f32(x), f32(y)) * at.z, c.z - at.w);
        }
    }
    return s / 9.0;
}

// How lit `p` is by light `index` of kind `kind` (1 a lamp, 2 a patch): its caster's, else 1.
fn shade_of(kind: f32, index: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let count = u32(g.indoor.y);
    for (var k = 0u; k < count; k++) {
        let w = g.casters[6u * k + 5u];
        if (abs(w.x - kind) < 0.5 && u32(w.y + 0.5) == index) {
            return caster_seen(k, p, n);
        }
    }
    return 1.0;
}

// The lamps on a surface turned `n` at world point `p`, seen at the picture's pixel `f`: what it
// is multiplied with so that the light map (the ambient and the lamps' circles, laid over the
// screen later) lights it from the lamps' sides: a little brighter than the circles where it
// faces a lamp, toward the ambient where it faces away; the circles' reach stays. Inside a
// building the windows' patches come before the lamps, as the light map lays them, and the
// lights that cast shadows take their light away where `p` is in their shadow. Where none of the
// lamps listed here reaches, the light map lights it as the ground beside it (the factor is 1),
// however dark the ambient: the map holds the lamps past the list too. `ground`: the floor, which isn't lit from the sides (only the shadows change it).
fn lamps(p: vec3<f32>, n: vec3<f32>, f: vec2<f32>, ground: bool) -> vec3<f32> {
    let count = u32(g.ambient.w);
    let patches = u32(g.indoor.x);
    if ((count == 0u && patches == 0u) || (ground && g.indoor.y < 0.5)) {
        return vec3<f32>(1.0);
    }
    let q = g.to_ground[0].xy + g.to_ground[0].zw * f.x + g.to_ground[1].xy * f.y;
    var flat = g.ambient.rgb;
    var lit = g.ambient.rgb;
    for (var j = 0u; j < patches; j++) {
        let c = g.patches[3u * j + 2u];
        let here = c.a * patch_cover(j, q);
        if (here > 0.0) {
            flat = mix(flat, c.rgb, here);
            lit = mix(lit, c.rgb, here * shade_of(2.0, j, p, n));
        }
    }
    for (var k = 0u; k < count; k++) {
        let a = g.lamps[3u * k];
        let c = g.lamps[3u * k + 1u];
        let m = g.lamps[3u * k + 2u];
        // (The light pass blends each circle over what is there, at its strength.)
        let s = c.a;
        let col = c.rgb;
        let here = s * glow(length(q - m.xy) / a.z);
        flat = mix(flat, col, here);
        // (Its circle's reach, turned: a quarter more where the surface faces the lamp, a little
        // over half where it faces away, so that a figure with a torch behind it still reads; the
        // lamp itself, the torch or the lantern it hangs in, as its circle lights it.)
        let to = vec3<f32>(a.x, a.w, a.y) - p;
        let l = normalize(to + vec3<f32>(0.0, 0.001, 0.0));
        var facing = mix(mix(0.55, 1.25, dot(n, l) * 0.5 + 0.5), 1.0, 1.0 - smoothstep(10.0, 28.0, length(to)));
        facing = mix(1.0, facing, m.z);
        if (ground) {
            facing = 1.0;
        }
        var seen = 1.0;
        if (here > 0.0) {
            seen = shade_of(1.0, k, p, n);
        }
        lit = mix(lit, col, min(here * facing * seen, 1.0));
    }
    // (Less light than `least` known here is filled up on both sides: with an ambient of black and
    // no lamp of the list near, 0 / 0 is 1, not black.)
    let least = vec3<f32>(0.02);
    return clamp((lit + max(least - flat, vec3<f32>(0.0))) / max(flat, least), vec3<f32>(0.0), vec3<f32>(1.6));
}

// A mesh's colour `c` lit: a block's picture painted lit already with its shade per face, a
// model's by the key light over the ambient; both with the sun's shadow and the lamps' sides.
fn solid_light(i: VertexOut, c: vec3<f32>) -> vec3<f32> {
    return solid_lit(i, c) * lamps(i.world, normalize(i.n), i.clip.xy, false);
}

fn solid_lit(i: VertexOut, c: vec3<f32>) -> vec3<f32> {
    let n = normalize(i.n);
    if (i.extra.y > 0.5) {
        // (`iso::draw_block`: the top 0.62, the east face 0.68, the south 0.92.)
        var face = 0.92;
        if (n.y > 0.5) {
            face = 0.62;
        } else if (abs(n.x) > 0.5) {
            face = 0.68;
        }
        let dark = 1.0 - g.shade.y * (1.0 - lit_at(i.world + n * 1.5));
        return c * i.tint.rgb * face * dark;
    }
    let key = max(dot(n, g.key.xyz), 0.0);
    let up = n.y * 0.5 + 0.5;
    let ambient = mix(g.earth.rgb, g.sky.rgb, up);
    var near = 1.0;
    if (i.extra.x > 0.5) {
        near = 1.0 - 0.45 * (1.0 - smoothstep(0.0, 10.0, i.world.y));
    }
    // (Looked up off the surface, further where the sun grazes it: no shadow acne.)
    // (As strong as the sun's shadows are: the moon's faint one takes only part of the key light.)
    let lit = 1.0 - g.key.w * (1.0 - lit_at(i.world + n * (1.5 + 4.0 * (1.0 - max(dot(n, g.sun.xyz), 0.0)))));
    let light = ambient * near + g.key_color.rgb * key * lit * mix(1.0, near, 0.5);
    return c * light * i.tint.rgb;
}

// What glows at the fragment (its emissive texture, the instance's tint on it): glTF's emissive,
// added after the light, so the sun's shade, the night and the lamps' sides don't dim it.
fn emitted(i: VertexOut) -> vec3<f32> {
    return textureSample(Emissive, EmissiveSampler, i.uv).rgb * i.tint.rgb;
}

// A chasm's wall (`render/chasm.rs`; `extra.w`: minus its floor's kind, `tint.a` its depth): its
// rock (the picture laid on the wall from the side it faces, x or z, and a second, larger copy
// mixed in by slow noise, so a long wall doesn't show its repeat), lit, and faded with depth toward
// its floor: into black over a dark floor, toward a glow over lava, a dark green over water.
// `gx` / `gy`: the world point's screen derivatives (taken where the flow is uniform).
fn chasm_wall(i: VertexOut, gx: vec3<f32>, gy: vec3<f32>) -> vec3<f32> {
    let p = i.world;
    let n = abs(normalize(i.n));
    let wz = n.z / max(n.x + n.z, 1e-3);
    let k = 1.0 / 256.0;
    let a = vec2<f32>(p.x, -p.y) * k;
    let b = vec2<f32>(p.z, -p.y) * k;
    let ga = vec2<f32>(gx.x, -gx.y) * k;
    let ha = vec2<f32>(gy.x, -gy.y) * k;
    let gb = vec2<f32>(gx.z, -gx.y) * k;
    let hb = vec2<f32>(gy.z, -gy.y) * k;
    let s1 = mix(textureSampleGrad(Texture, TextureSampler, b, gb, hb), textureSampleGrad(Texture, TextureSampler, a, ga, ha), wz).rgb;
    let r = 0.41;
    let s2 = mix(textureSampleGrad(Texture, TextureSampler, b.yx * r + vec2<f32>(0.37, 0.71), gb.yx * r, hb.yx * r), textureSampleGrad(Texture, TextureSampler, a.yx * r + vec2<f32>(0.13, 0.52), ga.yx * r, ha.yx * r), wz).rgb;
    let m = smoothstep(-0.18, 0.18, noise(p.xz / 230.0 + vec2<f32>(p.y / 310.0, 0.0)).x);
    let rock = mix(s1, s2, m) * (1.0 + noise(p.xz / 120.0 - vec2<f32>(0.0, p.y / 95.0)).y * 0.35);
    let lit = solid_light(i, rock);
    let kind = -i.extra.w;
    let depth = max(abs(i.tint.a), 1.0);
    // (How far down: by the share of the depth, and by the pixels from the rim, so a deep chasm,
    // whose floor is never seen, still fades into its dark.)
    let f = clamp(-p.y / depth, 0.0, 1.0);
    let y = max(-p.y, 0.0);
    let deep = clamp(depth / 320.0, 0.0, 1.0);
    if (kind < 1.5) {
        let d = max(1.0 - exp(-y / mix(260.0, 110.0, deep)), smoothstep(0.3, 1.0, f));
        return mix(lit, vec3<f32>(0.012, 0.012, 0.018), d * 0.97);
    }
    if (kind < 2.5) {
        let warm = vec3<f32>(1.0, 0.42, 0.12) * pow(f, 2.2) * 0.9;
        return mix(lit, lit * 0.3, smoothstep(0.0, 0.8, f)) + warm;
    }
    let d = max(1.0 - exp(-y / mix(320.0, 160.0, deep)), smoothstep(0.1, 1.0, f));
    return mix(lit, vec3<f32>(0.02, 0.06, 0.07), d * 0.85);
}

@fragment
fn fs_solid(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let e = emitted(i);
    let gx = dpdx(i.world);
    let gy = dpdy(i.world);
    let wall = i.extra.w < -0.5;
    // (A chasm's wall is never left out edge on: its rough faces would open holes.)
    let edge = edge_on(i.world) && !wall;
    if (c.a < 0.5 || edge || cut_off(i) || mirror_cut(i.world)) {
        discard;
    }
    if (wall && g.time.w < 0.5) {
        if (chasm_past_edge(i.world)) {
            discard;
        }
        return vec4<f32>(chasm_wall(i, gx, gy), 1.0);
    }
    // (The pictures a sketch is made from, `Still`: its colours, normals or depth.)
    if (g.time.w > 0.5) {
        if (g.time.w < 1.5) {
            return vec4<f32>(c.rgb, 1.0);
        }
        if (g.time.w < 2.5) {
            return vec4<f32>(normalize(i.n) * 0.5 + vec3<f32>(0.5), 1.0);
        }
        let z = clamp(i.clip.z, 0.0, 1.0);
        return vec4<f32>(z, fract(z * 255.0), 0.0, 1.0);
    }
    return vec4<f32>(submerge(i.world, normalize(i.n), solid_light(i, c.rgb) + e), 1.0);
}

// A see-through mesh's depth (no colour is written).
@fragment
fn fs_cut(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let edge = edge_on(i.world);
    if (c.a < 0.5 || edge || cut_off(i)) {
        discard;
    }
    return vec4<f32>(0.0);
}

// A see-through mesh: its nearest surface (its depth is there already) at the tint's alpha; a
// figure's hit flash (extra.w) in the tint's colour over its own surface.
@fragment
fn fs_faded(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let e = emitted(i);
    let edge = edge_on(i.world);
    if (c.a < 0.5 || edge || cut_off(i) || mirror_cut(i.world)) {
        discard;
    }
    let a = clamp(i.tint.a, 0.0, 1.0);
    if (i.extra.w > 0.5) {
        return vec4<f32>(i.tint.rgb * a, a);
    }
    return vec4<f32>(submerge(i.world, normalize(i.n), solid_light(i, c.rgb) + e) * a, a);
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    let a = g.shade.x * (1.0 - lit_at(i.world));
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@fragment
fn fs_card(i: VertexOut) -> @location(0) vec4<f32> {
    var c = textureSample(Texture, TextureSampler, i.uv);
    if (i.extra.x > 0.5) {
        c = vec4<f32>(c.rgb * c.a, c.a);
    }
    c = c * i.tint;
    if (c.a < 0.02 || mirror_cut(i.world)) {
        discard;
    }
    // (Looked up a little toward the sun: the card doesn't shade itself.)
    let lit = lit_at(i.world + g.sun.xyz * 14.0);
    let dark = 1.0 - g.shade.y * (1.0 - lit);
    return vec4<f32>(c.rgb * dark, c.a);
}

// What was drawn flat, as it was drawn (premultiplied out).
@fragment
fn fs_loose(i: VertexOut) -> @location(0) vec4<f32> {
    let t = textureSample(Texture, TextureSampler, i.uv);
    var c: vec4<f32>;
    if (i.extra.x > 1.5) {
        let a = t.a * i.color.a;
        c = vec4<f32>(i.color.rgb * a, a);
    } else if (i.extra.x > 0.5) {
        c = t * i.color;
    } else {
        let s = t * i.color;
        c = vec4<f32>(s.rgb * s.a, s.a);
    }
    if (c.a < 0.004) {
        discard;
    }
    return c;
}

// The ground: a chunk's materials (`extra`: its corner, the atlas's size; its texture the
// chunk's cells) with what lies on them (the flats' layer, premultiplied, at the same pixel) over
// them, shaded where the sun's shadow falls. Not blended: what it gives is the picture there.
@fragment
fn fs_terrain(i: VertexOut) -> @location(0) vec4<f32> {
    u.Origin = i.extra.xy;
    u.AtlasPx = i.extra.zw;
    u._Time = vec4<f32>(g.time.x, 0.0, 0.0, 0.0);
    let dark = 1.0 - g.shade.x * (1.0 - lit_at(i.world));
    frag = i.clip.xy;
    ground_dark = dark;
    // (World pixels a screen pixel, taken before anything branches: a chasm's floor.)
    let fw = sqrt(length(dpdx(i.world.xz)) * length(dpdy(i.world.xz)));
    let local = i.world.xz - i.extra.xy;
    let ground = ground_at(local);
    let flats = textureSampleLevel(Flats, FlatsSampler, i.clip.xy * g.time.yz, 0.0);
    let c = flats + vec4<f32>(ground.rgb * ground.a, ground.a) * (1.0 - flats.a);
    if (i.tint.w < -0.5) {
        return chasm_floor(i, fw, dark);
    }
    // (On a map with chasms: the ground has holes where they are, `render/chasm.rs`.)
    if (i.tint.w > 1.5 && chasm_mask(local) > 0.5) {
        discard;
    }
    // (Inside, the shadows of the nearest lamps and windows on the floor.)
    return vec4<f32>(c.rgb * dark * lamps(i.world, vec3<f32>(0.0, 1.0, 0.0), i.clip.xy, true), c.a);
}

// Whether point `p` below the ground is seen only past the map's edge (the view's ray to it comes
// through the ground's level outside the map: under the map, where nothing hides it), and is not
// the skirt that closes a chasm at the south or east edge (`render/chasm.rs`): nothing below the
// ground shows there. Only on a map with chasms (`g.earth.w`, `g.key_color.w`: its size).
fn chasm_past_edge(p: vec3<f32>) -> bool {
    let size = vec2<f32>(g.earth.w, g.key_color.w);
    if (size.x <= 0.0 || p.y > -0.25) {
        return false;
    }
    let b = normalize(g.camera.xyz);
    let at = p.xz + b.xz * (-p.y / max(b.y, 1e-3));
    if (all(at >= vec2<f32>(-0.5)) && all(at <= size + vec2<f32>(0.5))) {
        return false;
    }
    return abs(p.x - size.x) > 0.75 && abs(p.z - size.y) > 0.75;
}

// Chasms (`render/chasm.rs`): whether the cell at chunk cell `c` is a chasm's (info row 13).
fn chasm_flag(c: vec2<f32>) -> f32 {
    return select(0.0, 1.0, info(cellAt(c), 13.0).r > 0.5);
}

// The share of chasm cells round chunk point `local` (bilinear between the cells' middles: the
// walls follow its half line).
fn chasm_mask(local: vec2<f32>) -> f32 {
    let q = local / CELL - 0.5;
    let f = floor(q);
    let t = q - f;
    let a = mix(chasm_flag(f), chasm_flag(f + vec2<f32>(1.0, 0.0)), t.x);
    let b = mix(chasm_flag(f + vec2<f32>(0.0, 1.0)), chasm_flag(f + vec2<f32>(1.0, 1.0)), t.x);
    return mix(a, b, t.y);
}

// Whether a chasm's floor of material `v` is drawn at chunk point `local`: within two cells of one
// of its cells, so it reaches under its walls where their rock stands back from the rim (at most a
// cell: `RECESS` in `render/chasm.rs`; the chunk's cells reach two cells past it).
fn chasm_floor_here(local: vec2<f32>, v: f32) -> bool {
    let c = floor(local / CELL);
    if (cellAt(c) == v) {
        return true;
    }
    for (var dy = -2.0; dy < 2.5; dy += 1.0) {
        for (var dx = -2.0; dx < 2.5; dx += 1.0) {
            if (cellAt(c + vec2<f32>(dx, dy)) == v) {
                return true;
            }
        }
    }
    return false;
}

// A chasm's floor (`tint`: its cell value, its depth, its floor's kind; drawn with its chunk's
// cells): only under its own cells and their walls (`chasm_floor_here`); darkness, its own picture
// glowing (lava: the glow is added after the light map, `fs_glow`), or the water's look without
// what the ground's surface mirrors.
fn chasm_floor(i: VertexOut, fw: f32, dark: f32) -> vec4<f32> {
    let v = i.tint.x;
    if (!chasm_floor_here(i.world.xz - i.extra.xy, v) || chasm_past_edge(i.world)) {
        discard;
    }
    let kind = i.tint.z;
    let lamp = lamps(i.world, vec3<f32>(0.0, 1.0, 0.0), i.clip.xy, true);
    if (kind > 2.5) {
        sunk = true;
        let w = surface(v, i.world.xz, fw, 0.0);
        return vec4<f32>(w.rgb * dark * lamp, 1.0);
    }
    let own = texel(v, i.world.xz, fw).rgb;
    if (kind > 1.5) {
        return vec4<f32>(own * mix(dark, 1.0, 0.7), 1.0);
    }
    let deep = clamp(i.tint.y / 320.0, 0.0, 1.0);
    return vec4<f32>(mix(own * 0.35, vec3<f32>(0.02, 0.02, 0.025), deep) * dark * lamp, 1.0);
}

// A lit pane's mark: its strength where its picture is.
@fragment
fn fs_pane(i: VertexOut) -> @location(0) vec4<f32> {
    let a = textureSample(Texture, TextureSampler, i.uv).a * i.tint.a;
    if (a < 0.004) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@vertex
fn vs_shadow(v: VertexIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var o: VertexOut;
    o.clip = g.light * vec4<f32>(swayed((m * vec4<f32>(v.position, 1.0)).xyz, v.skin, v.m3.xyz), 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = vec3<f32>(0.0);
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// A card casts its picture turned square to the sun about its anchor's vertical.
@vertex
fn vs_shadow_card(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    let a = v.m2.xyz;
    let d = p - a;
    let along = dot(d, normalize(v.m0.xyz));
    // (From a lamp, `sun` holds where it shines from (w 2): square to the way to it.)
    var flat = vec3<f32>(-g.sun.z, 0.0, g.sun.x);
    if (g.sun.w > 1.5) {
        flat = vec3<f32>(-(a.z - g.sun.z), 0.0, a.x - g.sun.x);
    }
    var side = normalize(v.m0.xyz);
    if (length(flat) > 0.001) {
        side = normalize(flat);
    }
    let q = a + side * along + vec3<f32>(0.0, d.y, 0.0);
    var o: VertexOut;
    o.clip = g.light * vec4<f32>(q, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = q;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// A thing outlined, into the outline's mask: where its picture is, the channels its tint marks
// (the whole of it: a figure below its cut too, what is faded drawn as solid).
@fragment
fn fs_outline(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5) {
        discard;
    }
    return vec4<f32>(i.tint.rgb, 1.0);
}

// An upright picture outlined: its opaque shape.
@fragment
fn fs_outline_card(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv);
    if (c.a < 0.35) {
        discard;
    }
    return vec4<f32>(i.tint.rgb, 1.0);
}

// The ordered dither's threshold (4 x 4 Bayer, 0..1) at shadow-map texel `p`.
fn bayer(p: vec2<f32>) -> f32 {
    let x = u32(p.x);
    let y = u32(p.y);
    let lo = ((x ^ y) & 1u) * 2u + (y & 1u);
    let hi = (((x >> 1u) ^ (y >> 1u)) & 1u) * 2u + ((y >> 1u) & 1u);
    return (f32(lo * 4u + hi) + 0.5) / 16.0;
}

// What casts: where its picture is; something see-through (faded over the hero) in that share
// of the map's texels, so the filtered lookups find its shadow as strong as it is drawn.
@fragment
fn fs_shadow(i: VertexOut) {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5 || cut_off(i) || (i.tint.a < 0.999 && i.tint.a <= bayer(i.clip.xy))) {
        discard;
    }
}
