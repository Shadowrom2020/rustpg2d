//! The engine's shaders (`render/shaders/*.wgsl`) read and validate as they are put together, without a graphics device.

use gfx::material::{check_material, check_wgsl};
use gfx::prelude::*;

/// Every file of the folder is part of a shader checked here, and every shader reads and validates: a material's with the
/// uniforms and textures its `load_material` declares, the scene's whole.
#[test]
fn every_shader_file_validates() {
    use UniformType::{Float1, Float2, Float4};
    let material = |uniforms: &[(&str, UniformType)], textures: &[&str]| MaterialParams {
        uniforms: uniforms.iter().map(|(n, t)| UniformDesc::new(n, *t)).collect(),
        textures: textures.iter().map(|t| t.to_string()).collect(),
        ..Default::default()
    };
    let materials = [
        ("grade", include_str!("shaders/grade.wgsl"), material(&[("Aspect", Float1)], &[])),
        ("ground", super::ground::SHADER, material(&[("Origin", Float2), ("AtlasPx", Float2)], &["Atlas", "Info", "Noise"])),
        (
            "map_ink",
            include_str!("shaders/map_ink.wgsl"),
            material(&[("Ink", Float4), ("Origin", Float2), ("Span", Float2), ("Scale", Float1), ("Shown", Float1), ("Detail", Float1), ("PerTile", Float1)], &["MaskB", "MaskC"]),
        ),
        ("map_fog", include_str!("shaders/map_fog.wgsl"), material(&[("Ink", Float4), ("MapTiles", Float2), ("PaperTiles", Float2), ("PaperUv", Float4)], &["Paper"])),
        ("outline", include_str!("shaders/outline.wgsl"), material(&[("Texel", Float4), ("ColorA", Float4), ("ColorB", Float4), ("ColorC", Float4)], &[])),
        ("white", include_str!("shaders/white.wgsl"), material(&[], &[])),
    ];
    for (name, source, params) in &materials {
        check_material(source, params).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    check_wgsl(super::scene3d::SHADER).unwrap_or_else(|e| panic!("scene: {e}"));
    assert!(check_wgsl("fn broken() -> f32 { return 1u; }").is_err(), "a wrong shader is refused");

    let mut files = 0;
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/render/shaders")).unwrap().flatten() {
        let text = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
        assert!(super::scene3d::SHADER.contains(&text) || materials.iter().any(|(_, source, _)| source.contains(&text)), "{} is in no shader checked here", f.path().display());
        files += 1;
    }
    assert!(files >= 10, "the shaders are found: {files}");
}
