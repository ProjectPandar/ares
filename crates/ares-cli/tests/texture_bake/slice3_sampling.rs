use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_displacement::{
    LayerImage, TextureBlendMode, TextureDisplacementLayer, TextureTileMethod, UvTransform,
    apply_uv_transform, blend_displacement, box_projection_axes, decode_height_texture,
    project_cylindrical, project_planar, project_spherical, triplanar_weights,
};

fn write_v3(out: &mut Vec<u8>, v: [f32; 3]) {
    for x in v {
        push_f32(out, x);
    }
}

fn texture_queries(uvs: &[(f32, f32)]) -> Vec<(f32, f32, bool, TextureTileMethod)> {
    let mut out = Vec::new();
    for &(u, v) in uvs {
        for tile in [true, false] {
            out.extend(
                [TextureTileMethod::Repeat, TextureTileMethod::MirroredRepeat]
                    .into_iter()
                    .map(|method| (u, v, tile, method)),
            );
        }
    }
    out
}

fn encode_texture_query(
    tex: &ares_core::texture_displacement::DecodedHeightTexture,
    uv: [f32; 2],
    tile: bool,
    method: TextureTileMethod,
    out: &mut Vec<u8>,
) {
    let tap = tex.texel_tap(uv, tile, method);
    push_u32(out, u32::from(tap.is_some()));
    let t = tap.unwrap_or_default();
    push_i32(out, t.x0);
    push_i32(out, t.y0);
    push_i32(out, t.x1);
    push_i32(out, t.y1);
    push_f32(out, t.tx);
    push_f32(out, t.ty);
    push_f32(out, tex.sample(uv, tile, method));
    write_v3(out, tex.sample_color(uv, tile, method));
}

#[test]
fn slice3_texture_sampling_matches_probe() {
    let Some(probe) = probe() else { return };
    let query_uvs: &[(f32, f32)] = &[
        (-1.3, -0.2),
        (-0.2, 0.1),
        (0.0, 0.0),
        (0.25, 0.5),
        (0.999, 0.001),
        (1.0, 1.0),
        (1.7, 2.4),
        (3.1, -2.7),
    ];
    for (name, png) in [
        ("4x4", make_texture(4, 4, true)),
        ("37x53", make_texture(37, 53, true)),
        ("gray", make_texture(37, 53, false)),
    ] {
        let layer = TextureDisplacementLayer {
            image_data: Some(LayerImage::new(png.clone())),
            ..Default::default()
        };
        let tex = decode_height_texture(&layer);
        let queries = texture_queries(query_uvs);
        let mut input = Vec::new();
        push_u32(&mut input, png.len() as u32);
        input.extend_from_slice(&png);
        push_u32(&mut input, queries.len() as u32);
        let mut actual = Vec::new();
        for &(u, v, tile, method) in &queries {
            push_f32(&mut input, u);
            push_f32(&mut input, v);
            push_u32(&mut input, u32::from(tile));
            push_u32(&mut input, method as u32);
            encode_texture_query(&tex, [u, v], tile, method, &mut actual);
        }
        let expected = run_probe(&probe, &["s3_texture_sample".into()], &input);
        assert_eq!(actual, expected, "texture sample {name}");
    }
}

#[test]
fn slice3_projections_uv_blend_match_probe() {
    let Some(probe) = probe() else { return };
    let records = [
        (
            [1.0, 2.0, 3.0],
            [0.2, -0.8, 0.3],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ),
        (
            [-2.0, 5.0, -1.0],
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 3.0],
            [0.0, 1.0, 0.0],
        ),
        (
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.5, -0.5, 0.25],
            [0.0, 0.0, 0.0],
        ),
        (
            [3.0, -4.0, 0.0],
            [0.0, -1.0, -1.0],
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 0.0],
        ),
        (
            [-0.5, 0.25, 5.0],
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ),
    ];
    let mut input = Vec::new();
    let mut actual = Vec::new();
    push_u32(&mut input, records.len() as u32);
    for &(p, n, c, a) in &records {
        for v in [p, n, c, a] {
            write_v3(&mut input, v);
        }
        let mut out = Vec::new();
        for v in project_planar(p, n) {
            push_f32(&mut out, v);
        }
        for v in project_cylindrical(p, c, a) {
            push_f32(&mut out, v);
        }
        for v in project_spherical(p, c) {
            push_f32(&mut out, v);
        }
        write_v3(&mut out, triplanar_weights(n));
        let (u, v) = box_projection_axes(n);
        write_v3(&mut out, u);
        write_v3(&mut out, v);
        actual.extend_from_slice(&out);
    }
    let expected = run_probe(&probe, &["s3_projections".into()], &input);
    assert_eq!(actual, expected, "projections");

    let uv_configs = [
        (12.5f32, 0.0f32, [0.0f32, 0.0f32], 1.0f32, false),
        (7.25, 30.0, [0.2, -0.1], 37.0 / 53.0, false),
        (12.5, -45.0, [-0.3, 0.7], 1.0, true),
        (0.0, 15.0, [0.1, 0.2], 0.5, false),
    ];
    for &(tiling, rotation, offset, aspect, normalized) in &uv_configs {
        let layer = TextureDisplacementLayer {
            tiling_scale: tiling,
            rotation_deg: rotation,
            offset,
            ..Default::default()
        };
        let mut input = Vec::new();
        let mut actual = Vec::new();
        push_f32(&mut input, tiling);
        push_f32(&mut input, rotation);
        push_f32(&mut input, offset[0]);
        push_f32(&mut input, offset[1]);
        push_f32(&mut input, aspect);
        push_u32(&mut input, u32::from(normalized));
        push_u32(&mut input, uv_queries().len() as u32);
        for &(u, v) in uv_queries() {
            push_f32(&mut input, u);
            push_f32(&mut input, v);
            let r = apply_uv_transform([u, v], &layer, aspect, normalized);
            let t = UvTransform::new(&layer, aspect, normalized).apply([u, v]);
            assert_eq!(
                r.map(f32::to_bits),
                t.map(f32::to_bits),
                "UvTransform vs apply_uv_transform"
            );
            push_f32(&mut actual, r[0]);
            push_f32(&mut actual, r[1]);
        }
        let expected = run_probe(&probe, &["s3_uv".into()], &input);
        assert_eq!(
            actual, expected,
            "uv transform {tiling} {rotation} {aspect} {normalized}"
        );
    }

    let blend_cases: &[(f32, f32, TextureBlendMode)] = &[
        (0.5, 0.25, TextureBlendMode::Add),
        (0.5, 0.25, TextureBlendMode::Subtract),
        (0.5, 0.25, TextureBlendMode::Multiply),
        (0.5, 0.25, TextureBlendMode::Divide),
        (0.5, 0.0, TextureBlendMode::Divide),
        (0.5, 0.001, TextureBlendMode::Divide),
        (0.5, -0.001, TextureBlendMode::Divide),
        (0.5, -0.2, TextureBlendMode::Divide),
        (0.5, 1.5, TextureBlendMode::Divide),
        (0.5, 0.25, TextureBlendMode::Override),
        (-0.345678, 2.5, TextureBlendMode::Multiply),
    ];
    let mut input = Vec::new();
    let mut actual = Vec::new();
    push_u32(&mut input, blend_cases.len() as u32);
    for &(acc, value, mode) in blend_cases {
        push_f32(&mut input, acc);
        push_f32(&mut input, value);
        push_u32(&mut input, mode as u32);
        push_f32(&mut actual, blend_displacement(acc, value, mode));
    }
    let expected = run_probe(&probe, &["s3_blend".into()], &input);
    assert_eq!(actual, expected, "blend");
}

fn uv_queries() -> &'static [(f32, f32)] {
    &[
        (-1.3, -0.2),
        (0.0, 0.0),
        (0.25, 0.5),
        (1.0, 1.0),
        (2.7, -3.1),
        (10.25, 7.5),
    ]
}
