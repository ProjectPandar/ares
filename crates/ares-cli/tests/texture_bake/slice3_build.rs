use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    BuildTextureDisplacementRequest, FacetsAnnotation, TextureBlendMode,
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    TextureProjectionMethod, Transform3d, build_texture_displacement,
};

fn transform_rows(rows: [[f64; 4]; 4]) -> Transform3d {
    Transform3d::from_column_major(std::array::from_fn(|index| rows[index % 4][index / 4]))
}

const BRUSH_CIRCLE_80: &str = include_str!("brush-circle-80.json");

fn mesh_bytes(out: &mut Vec<u8>, mesh: &IndexedTriangleSet) {
    push_u32(out, mesh.vertices.len() as u32);
    for v in &mesh.vertices {
        for x in v {
            push_f32(out, *x);
        }
    }
    push_u32(out, mesh.indices.len() as u32);
    for t in &mesh.indices {
        for x in t {
            push_u32(out, *x);
        }
    }
}

fn push_matrix(out: &mut Vec<u8>, matrix: &Transform3d) {
    let column_major = matrix.to_column_major();
    for row in 0..4 {
        for column in 0..4 {
            out.extend_from_slice(&column_major[column * 4 + row].to_le_bytes());
        }
    }
}

fn box_mesh(size: f32) -> IndexedTriangleSet {
    let s = size;
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [s, 0.0, 0.0],
        [s, s, 0.0],
        [0.0, s, 0.0],
        [0.0, 0.0, s],
        [s, 0.0, s],
        [s, s, s],
        [0.0, s, s],
    ];
    let indices = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    IndexedTriangleSet { vertices, indices }
}

fn gray_layer(slot: i32) -> TextureDisplacementLayer {
    TextureDisplacementLayer {
        slot,
        image_data: Some(make_texture(8, 8, false)),
        depth_mm: 2.0,
        tiling_scale: 40.0,
        projection_method: TextureProjectionMethod::Triplanar,
        ..Default::default()
    }
}

fn options() -> TextureDisplacementOptions {
    TextureDisplacementOptions {
        pipeline_v2: true,
        v2_refine_mm: 6.0,
        v2_max_triangles_k: 0,
        ..Default::default()
    }
}

fn facets_from_paint(paint: &[Vec<(u32, String)>; 8]) -> TextureDisplacementFacetsData {
    TextureDisplacementFacetsData {
        slots: std::array::from_fn(|slot| {
            FacetsAnnotation::from_triangle_strings(
                paint[slot]
                    .iter()
                    .map(|(triangle, text)| (*triangle as usize, text.clone())),
            )
        }),
    }
}

fn write_layer(out: &mut Vec<u8>, layer: &TextureDisplacementLayer) {
    let png = layer.image_data.as_ref().expect("layer image");
    push_u32(out, png.len() as u32);
    out.extend_from_slice(png);
    push_i32(out, layer.slot);
    push_f32(out, layer.depth_mm);
    push_f32(out, layer.midlevel);
    push_u32(out, u32::from(layer.invert));
    push_f32(out, layer.tiling_scale);
    push_f32(out, layer.rotation_deg);
    push_f32(out, layer.offset[0]);
    push_f32(out, layer.offset[1]);
    push_u32(out, u32::from(layer.tile_enabled));
    push_u32(out, layer.tile_method as u32);
    push_u32(out, layer.projection_method as u32);
    for v in layer.view_project_right {
        push_f32(out, v);
    }
    for v in layer.view_project_up {
        push_f32(out, v);
    }
    push_u32(out, u32::from(layer.view_project_projective));
    for m in layer.view_project_matrix {
        push_f32(out, m);
    }
    push_u32(out, layer.blend_mode as u32);
    push_u32(out, u32::from(layer.color_enabled));
    push_f32(out, layer.smoothing);
    push_f32(out, layer.preview_adjust.brightness);
    push_f32(out, layer.preview_adjust.contrast);
    push_f32(out, layer.preview_adjust.sharpness);
    push_f32(out, layer.preview_adjust.blur);
    push_f32(out, layer.preview_adjust.hue_deg);
}

#[derive(Clone, Copy)]
struct ProbeCase<'a> {
    mesh: &'a IndexedTriangleSet,
    paint: &'a [Vec<(u32, String)>; 8],
    layers: &'a [TextureDisplacementLayer],
    options: &'a TextureDisplacementOptions,
    volume_to_world: &'a Transform3d,
    anchor: Option<[f64; 3]>,
    resting_drop: f32,
}

fn probe_input(case: &ProbeCase<'_>) -> Vec<u8> {
    let ProbeCase {
        mesh,
        paint,
        layers,
        options,
        volume_to_world,
        anchor,
        resting_drop,
    } = *case;
    let mut out = Vec::new();
    mesh_bytes(&mut out, mesh);
    for entries in paint {
        push_u32(&mut out, entries.len() as u32);
        for (triangle, text) in entries {
            push_u32(&mut out, *triangle);
            push_u32(&mut out, text.len() as u32);
            out.extend_from_slice(text.as_bytes());
        }
    }
    push_u32(&mut out, layers.len() as u32);
    for layer in layers {
        write_layer(&mut out, layer);
    }
    push_u32(&mut out, u32::from(options.v2_regularize));
    push_u32(&mut out, u32::from(options.v2_relocate));
    push_u32(&mut out, u32::from(options.v2_flip_edges));
    push_f32(&mut out, options.v2_refine_mm);
    push_i32(&mut out, options.v2_max_triangles_k);
    push_f32(&mut out, resting_drop);
    push_matrix(&mut out, volume_to_world);
    push_u32(&mut out, u32::from(anchor.is_some()));
    let anchor = anchor.unwrap_or([0.0; 3]);
    for v in anchor {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

struct Case {
    name: &'static str,
    mesh: IndexedTriangleSet,
    paint: [Vec<(u32, String)>; 8],
    layers: Vec<TextureDisplacementLayer>,
    options: TextureDisplacementOptions,
    volume_to_world: Transform3d,
    anchor: Option<[f64; 3]>,
    resting_drop: f32,
}

fn paint_entries(entries: &[(u32, &str)]) -> Vec<(u32, String)> {
    entries.iter().map(|(t, s)| (*t, (*s).to_owned())).collect()
}

fn case_a() -> Case {
    let mut paint: [Vec<(u32, String)>; 8] = std::array::from_fn(|_| Vec::new());
    paint[0] = paint_entries(&[(2, "4"), (3, "4")]);
    Case {
        name: "a",
        mesh: box_mesh(80.0),
        paint,
        layers: vec![gray_layer(0)],
        options: options(),
        volume_to_world: Transform3d::IDENTITY,
        anchor: None,
        resting_drop: 0.0,
    }
}

fn json_paint(value: serde_json::Value, slot: usize, paint: &mut [Vec<(u32, String)>; 8]) {
    let mut entries: Vec<(u32, String)> = value
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.parse().unwrap(), v.as_str().unwrap().to_owned()))
        .collect();
    entries.sort_by_key(|(t, _)| *t);
    paint[slot] = entries;
}

fn rotated_scaled() -> Transform3d {
    let c = 30f64.to_radians().cos();
    let s = 30f64.to_radians().sin();
    transform_rows([
        [c * 1.5, -s, 0.0, 20.0],
        [s * 1.5, c, 0.0, -10.0],
        [0.0, 0.0, 1.0, 5.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn cases() -> Vec<Case> {
    let mut result = vec![case_a()];
    let mut b = case_a();
    b.name = "b";
    b.paint = std::array::from_fn(|_| Vec::new());
    json_paint(
        serde_json::from_str(BRUSH_CIRCLE_80).unwrap(),
        0,
        &mut b.paint,
    );
    result.push(b);
    let mut c = case_a();
    c.name = "c";
    c.paint[1] = paint_entries(&[(0, "4"), (1, "4")]);
    result.push(c);
    let mut d = case_a();
    d.name = "d";
    let mut mul = gray_layer(1);
    mul.blend_mode = TextureBlendMode::Multiply;
    d.layers.push(mul);
    d.paint[1] = paint_entries(&[(2, "4")]);
    result.push(d);
    let mut e = case_a();
    e.name = "e";
    e.volume_to_world = rotated_scaled();
    e.anchor = Some([10.0, -5.0, 3.0]);
    result.push(e);
    let mut f = case_a();
    f.name = "f";
    f.volume_to_world = transform_rows([
        [-1.0, 0.0, 0.0, 80.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);
    result.push(f);
    let mut g = case_a();
    g.name = "g";
    g.options = TextureDisplacementOptions {
        pipeline_v2: true,
        v2_refine_mm: 0.0,
        v2_max_triangles_k: -1,
        ..Default::default()
    };
    result.push(g);
    let mut h = case_a();
    h.name = "h";
    let mut layer = gray_layer(0);
    layer.invert = true;
    layer.depth_mm = 8.0;
    h.layers = vec![layer];
    h.paint[0] = paint_entries(&[
        (4, "4"),
        (5, "4"),
        (6, "4"),
        (7, "4"),
        (8, "4"),
        (9, "4"),
        (10, "4"),
        (11, "4"),
    ]);
    h.resting_drop = 5.0;
    result.push(h);
    result
}

#[test]
fn slice3_build_matches_probe() {
    let Some(probe) = probe() else { return };
    for case in cases() {
        let input = probe_input(&ProbeCase {
            mesh: &case.mesh,
            paint: &case.paint,
            layers: &case.layers,
            options: &case.options,
            volume_to_world: &case.volume_to_world,
            anchor: case.anchor,
            resting_drop: case.resting_drop,
        });
        let expected = run_probe(&probe, &["s4_build".into()], &input);
        let facets = facets_from_paint(&case.paint);
        let mut request = BuildTextureDisplacementRequest {
            mesh: &case.mesh,
            layers: &case.layers,
            facets: &facets,
            options: &case.options,
            volume_to_world: &case.volume_to_world,
            resting_drop: case.resting_drop,
            anchor: case.anchor,
            color: None,
            stats: None,
            progress: None,
        };
        let result = build_texture_displacement(&mut request);
        let mut actual = Vec::new();
        mesh_bytes(&mut actual, &result);
        assert!(
            actual == expected,
            "build {}: mesh differs (actual {} bytes, expected {} bytes)",
            case.name,
            actual.len(),
            expected.len()
        );
    }
}
