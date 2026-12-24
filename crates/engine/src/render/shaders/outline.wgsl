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

fn mask_at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(Texture, TextureSampler, uv, 0.0).rgb;
}

fn over(under: vec4<f32>, c: vec4<f32>, a: f32) -> vec4<f32> {
    let k = clamp(c.a * a, 0.0, 1.0);
    return vec4<f32>(c.rgb * k, k) + under * (1.0 - k);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let here = mask_at(in.uv);
    let w = u.Texel.z;
    var near = vec3<f32>(0.0);
    var far = vec3<f32>(0.0);
    for (var k = 0; k < 16; k = k + 1) {
        let a = f32(k) * 0.392699;
        let d = vec2<f32>(cos(a), sin(a)) * u.Texel.xy;
        near = max(near, mask_at(in.uv + d * w));
        near = max(near, mask_at(in.uv + d * (w * 0.5)));
        far = max(far, mask_at(in.uv + d * (w + 1.5 * u.Texel.w)));
    }
    let line = clamp(near - here, vec3<f32>(0.0), vec3<f32>(1.0));
    let inside = max(max(max(near.r, near.g), near.b), max(max(here.r, here.g), here.b));
    let rim = clamp(max(max(far.r, far.g), far.b) - inside, 0.0, 1.0);
    var c = vec4<f32>(0.0, 0.0, 0.0, rim * 0.55);
    c = over(c, u.ColorC, line.b);
    c = over(c, u.ColorB, line.g);
    c = over(c, u.ColorA, line.r);
    return c;
}
