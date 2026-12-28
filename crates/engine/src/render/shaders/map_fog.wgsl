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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let fog = textureSample(Texture, TextureSampler, in.uv).a;
    let tile = in.uv * u.MapTiles;
    let n = (vnoise(tile * 1.3) - 0.5) * 0.3 + (vnoise(tile * 4.1) - 0.5) * 0.12;
    let v = fog + n;
    let cover = smoothstep(0.45, 0.68, v);
    let smoke = clamp(1.0 - abs(v - 0.45) / 0.16, 0.0, 1.0);
    let puv = u.PaperUv.xy + fract(tile / u.PaperTiles) * u.PaperUv.zw;
    let paper = textureSample(Paper, PaperSampler, puv);
    let col = mix(paper.rgb, u.Ink.rgb, smoke * 0.28);
    return vec4<f32>(col, max(cover, smoke * 0.55));
}
