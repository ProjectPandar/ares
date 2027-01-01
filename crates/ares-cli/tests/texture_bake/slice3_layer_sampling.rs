use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_displacement::{
    DecodedHeightTexture, LayerImage, LayerPoint, TextureAdjustments, TextureDisplacementLayer,
    TextureProjectionMethod, TextureTileMethod, UvTransform, decode_height_texture,
    sample_layer_color, sample_layer_height,
};

fn write_v3(out: &mut Vec<u8>, v: [f32; 3]) {
    for x in v {
        push_f32(out, x);
    }
}

#[derive(Clone, Copy)]
struct Query {
    p: [f32; 3],
    n: [f32; 3],
    c: [f32; 3],
    a: [f32; 3],
    lscm: Option<[f32; 2]>,
}

fn queries() -> Vec<Query> {
    let base = [
        ([1.0, 2.0, 3.0], [0.2, -0.8, 0.3]),
        ([-2.0, 5.0, -1.0], [1.0, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ([3.0, -4.0, 0.0], [0.0, -1.0, -1.0]),
        ([-0.5, 0.25, -5.0], [0.0, 0.0, -1.0]),
        ([6.0, 1.0, 2.5], [1.0, 0.2, 0.2]),
        ([20.0, -10.0, 4.0], [-0.3, 0.1, -0.9]),
    ];
    base.iter()
        .map(|&(p, n)| Query {
            p,
            n,
            c: [1.0, 2.0, 3.0],
            a: [0.0, 0.0, 1.0],
            lscm: None,
        })
        .collect()
}

fn layer_input(layer: &TextureDisplacementLayer, png: &[u8], queries: &[Query]) -> Vec<u8> {
    let mut input = Vec::new();
    push_u32(&mut input, png.len() as u32);
    input.extend_from_slice(png);
    push_f32(&mut input, layer.tiling_scale);
    push_f32(&mut input, layer.rotation_deg);
    push_f32(&mut input, layer.offset[0]);
    push_f32(&mut input, layer.offset[1]);
    push_u32(&mut input, u32::from(layer.tile_enabled));
    push_u32(&mut input, layer.tile_method as u32);
    push_u32(&mut input, layer.projection_method as u32);
    write_v3(&mut input, layer.view_project_right);
    write_v3(&mut input, layer.view_project_up);
    push_u32(&mut input, u32::from(layer.view_project_projective));
    for m in layer.view_project_matrix {
        push_f32(&mut input, m);
    }
    push_f32(&mut input, layer.smoothing);
    push_f32(&mut input, layer.preview_adjust.brightness);
    push_f32(&mut input, layer.preview_adjust.contrast);
    push_f32(&mut input, layer.preview_adjust.sharpness);
    push_f32(&mut input, layer.preview_adjust.blur);
    push_f32(&mut input, layer.preview_adjust.hue_deg);
    push_u32(&mut input, queries.len() as u32);
    for q in queries {
        write_v3(&mut input, q.p);
        write_v3(&mut input, q.n);
        write_v3(&mut input, q.c);
        write_v3(&mut input, q.a);
        push_u32(&mut input, u32::from(q.lscm.is_some()));
        let uv = q.lscm.unwrap_or([0.0, 0.0]);
        push_f32(&mut input, uv[0]);
        push_f32(&mut input, uv[1]);
    }
    input
}

fn layer_sample_bytes(
    tex: &DecodedHeightTexture,
    layer: &TextureDisplacementLayer,
    queries: &[Query],
) -> Vec<u8> {
    let mut actual = Vec::new();
    for q in queries {
        let point = LayerPoint {
            position: q.p,
            normal: q.n,
            patch_center: q.c,
            patch_axis: q.a,
            lscm_uv: q.lscm,
        };
        let aspect = if tex.height > 0 {
            tex.width as f32 / tex.height as f32
        } else {
            1.0
        };
        let normalized_uv =
            layer.projection_method == TextureProjectionMethod::ModelUv && q.lscm.is_some();
        let xf = UvTransform::new(layer, aspect, normalized_uv);
        let height = sample_layer_height(tex, layer, &xf, &point);
        push_f32(&mut actual, height);
        let color = sample_layer_color(tex, layer, &xf, &point);
        push_u32(&mut actual, u32::from(color.is_some()));
        write_v3(&mut actual, color.unwrap_or([0.0; 3]));
    }
    actual
}

#[test]
fn slice3_layer_sampling_matches_probe() {
    let Some(probe) = probe() else { return };
    let color = make_texture(37, 53, true);
    let gray = make_texture(37, 53, false);
    let mut matrix = [0.0f32; 12];
    matrix[0] = 1.0;
    matrix[3] = 0.2;
    matrix[5] = 1.0;
    matrix[7] = 0.3;
    matrix[10] = 0.2;
    matrix[11] = 0.8;
    let configs = vec![
        (color.clone(), TextureDisplacementLayer::default()),
        (
            color.clone(),
            TextureDisplacementLayer {
                tile_method: TextureTileMethod::MirroredRepeat,
                tiling_scale: 7.25,
                rotation_deg: 30.0,
                offset: [0.2, -0.1],
                smoothing: 0.3,
                preview_adjust: TextureAdjustments {
                    brightness: 0.1,
                    contrast: 0.05,
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                tile_enabled: false,
                projection_method: TextureProjectionMethod::Triplanar,
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::Cylindrical,
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::Spherical,
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::ModelUv,
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::ViewProjected,
                view_project_projective: false,
                tile_enabled: false,
                ..Default::default()
            },
        ),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::ViewProjected,
                view_project_projective: true,
                view_project_matrix: matrix,
                ..Default::default()
            },
        ),
        (gray.clone(), TextureDisplacementLayer::default()),
        (
            color.clone(),
            TextureDisplacementLayer {
                projection_method: TextureProjectionMethod::Lscm,
                ..Default::default()
            },
        ),
    ];
    let mut all_queries = queries();
    all_queries[1].lscm = Some([0.1, 0.2]);
    all_queries[2].lscm = Some([1.2, -0.1]);
    for (index, (png, layer)) in configs.into_iter().enumerate() {
        let mut layer = layer;
        layer.image_data = Some(LayerImage::new(png.clone()));
        let input = layer_input(&layer, &png, &all_queries);
        let expected = run_probe(&probe, &["s3_layer_sample".into()], &input);
        let tex = decode_height_texture(&layer);
        let actual = layer_sample_bytes(&tex, &layer, &all_queries);
        assert_eq!(actual, expected, "layer sample config {index}");
    }
}
