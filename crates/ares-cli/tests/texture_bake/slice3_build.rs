use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    BuildTextureDisplacementRequest, FacetsAnnotation, LayerImage, TextureBlendMode,
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    TextureProjectionMethod, Transform3d, build_texture_displacement,
};

fn transform_rows(rows: [[f64; 4]; 4]) -> Transform3d {
    Transform3d::from_column_major(std::array::from_fn(|index| rows[index % 4][index / 4]))
}

const BRUSH_CIRCLE_80: &str = include_str!("brush-circle-80.json");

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
        image_data: Some(LayerImage::new(make_texture(8, 8, false))),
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
    for (name, fast) in [("i", true), ("j", false)] {
        let mut view = case_a();
        view.name = name;
        view.volume_to_world = rotated_scaled();
        let mut layer = gray_layer(0);
        layer.projection_method = TextureProjectionMethod::ViewProjected;
        layer.view_project_right = [0.8, 0.6, 0.0];
        layer.view_project_up = [-0.6, 0.8, 0.0];
        layer.tile_enabled = false;
        view.layers = vec![layer];
        if fast {
            view.options.v2_max_triangles_k = 0;
        } else {
            view.options.v2_max_triangles_k = 5;
        }
        result.push(view);
    }
    result
}

#[test]
fn slice3_build_matches_probe() {
    let Some(probe) = probe() else { return };
    for case in cases() {
        let input = probe_input(&ProbeInput {
            mesh: &case.mesh,
            paint: &case.paint,
            layers: &case.layers,
            options: &case.options,
            volume_to_world: &case.volume_to_world,
            anchor: case.anchor,
            resting_drop: case.resting_drop,
            color: None,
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
        write_mesh(&mut actual, &result);
        assert!(
            actual == expected,
            "build {}: mesh differs (actual {} bytes, expected {} bytes)",
            case.name,
            actual.len(),
            expected.len()
        );
    }
}
