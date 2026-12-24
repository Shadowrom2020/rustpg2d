fn surface(v: f32, world: vec2<f32>, fw: f32, d: f32) -> vec4<f32> {
    return shore(v, texel(v, world, fw), d);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = ground_at(in.uv * CELLS * CELL);
    if (c.a <= 0.0) {
        discard;
    }
    return c * in.color;
}
