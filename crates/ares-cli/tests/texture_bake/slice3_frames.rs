use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    BuildTextureDisplacementRequest, TextureDisplacementFacetsData, TextureDisplacementLayer,
    TextureDisplacementOptions, TextureProjectionMethod, Transform3d, build_texture_displacement,
    texture_displacement_bake_frame, texture_displacement_patch_frame,
    texture_displacement_vertex_normals, texture_displacement_volume_to_world,
};

fn push_vec3(out: &mut Vec<u8>, v: [f32; 3]) {
    for x in v {
        push_f32(out, x);
    }
}

fn push_matrix(out: &mut Vec<u8>, m: &[[f64; 4]; 4]) {
    for row in m {
        for value in row {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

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

fn mesh_input(out: &mut Vec<u8>, mesh: &IndexedTriangleSet) {
    mesh_bytes(out, mesh);
}

fn matrix_transform(m: &[[f64; 4]; 4]) -> Transform3d {
    Transform3d { matrix: *m }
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

fn cylinder_mesh(radius: f32, height: f32, segments: usize) -> IndexedTriangleSet {
    let mut vertices = Vec::new();
    for i in 0..segments {
        let a = std::f32::consts::TAU * i as f32 / segments as f32;
        vertices.push([radius * a.cos(), radius * a.sin(), 0.0]);
        vertices.push([radius * a.cos(), radius * a.sin(), height]);
    }
    vertices.push([0.0, 0.0, 0.0]);
    vertices.push([0.0, 0.0, height]);
    let bottom = (segments * 2) as u32;
    let top = bottom + 1;
    let mut indices = Vec::new();
    for i in 0..segments {
        let j = (i + 1) % segments;
        let (b0, t0, b1, t1) = (
            (i * 2) as u32,
            (i * 2 + 1) as u32,
            (j * 2) as u32,
            (j * 2 + 1) as u32,
        );
        indices.push([b0, b1, t1]);
        indices.push([b0, t1, t0]);
        indices.push([bottom, b1, b0]);
        indices.push([top, t0, t1]);
    }
    IndexedTriangleSet { vertices, indices }
}

type FrameCase<'a> = (
    &'a Transform3d,
    Option<[f64; 3]>,
    Option<Transform3d>,
    &'a Transform3d,
    usize,
);

fn verify_frame_case(probe: &Path, case: FrameCase<'_>) {
    let (volume_to_world, anchor, instance, local, ti) = case;
    let mut input = Vec::new();
    push_matrix(&mut input, &volume_to_world.matrix);
    push_u32(&mut input, u32::from(anchor.is_some()));
    let a: [f64; 3] = anchor.unwrap_or([0.0; 3]);
    for value in a {
        input.extend_from_slice(&value.to_le_bytes());
    }
    push_matrix(&mut input, &local.matrix);
    push_u32(&mut input, u32::from(instance.is_some()));
    let inst = instance.unwrap_or(Transform3d::identity());
    push_matrix(&mut input, &inst.matrix);
    let expected = run_probe(probe, &["s4_frames".into()], &input);
    let frame = texture_displacement_bake_frame(volume_to_world, anchor);
    let vol_world = texture_displacement_volume_to_world(local, instance.as_ref());
    let mut actual = Vec::new();
    for t in [frame, vol_world] {
        push_matrix(&mut actual, &t.matrix);
    }
    assert_eq!(
        actual,
        expected,
        "frames {ti} anchor {anchor:?} instance {}",
        instance.is_some()
    );
}

#[test]
fn slice3_normals_and_frames_match_probe() {
    let Some(probe) = probe() else { return };
    let meshes = [box_mesh(10.0), cylinder_mesh(5.0, 12.0, 12)];
    for (index, mesh) in meshes.iter().enumerate() {
        let mut input = Vec::new();
        mesh_input(&mut input, mesh);
        let expected = run_probe(&probe, &["s4_normals".into()], &input);
        let normals = texture_displacement_vertex_normals(mesh);
        let mut actual = Vec::new();
        push_u32(&mut actual, normals.len() as u32);
        for &n in &normals {
            push_vec3(&mut actual, n);
        }
        assert_eq!(actual, expected, "normals {index}");

        for normals_len in [normals.len(), normals.len().saturating_sub(2)] {
            let mut input = Vec::new();
            mesh_input(&mut input, mesh);
            push_u32(&mut input, normals_len as u32);
            for &n in normals.iter().take(normals_len) {
                push_vec3(&mut input, n);
            }
            let expected = run_probe(&probe, &["s4_patch_frame".into()], &input);
            let (center, axis, avg) =
                texture_displacement_patch_frame(mesh, &normals[..normals_len]);
            let mut actual = Vec::new();
            for v in [center, axis, avg] {
                push_vec3(&mut actual, v);
            }
            assert_eq!(
                actual, expected,
                "patch frame {index} normals {normals_len}"
            );
        }
    }

    let transforms = [
        Transform3d::identity(),
        matrix_transform(&[
            [2.0, 0.0, 0.0, 5.0],
            [0.0, 3.0, 0.0, -4.0],
            [0.0, 0.0, 4.0, 7.0],
            [0.0, 0.0, 0.0, 1.0],
        ]),
        matrix_transform(&[
            [0.6, -0.8, 0.0, 1.5],
            [0.8, 0.6, 0.0, -2.5],
            [0.0, 0.0, 1.5, 3.0],
            [0.0, 0.0, 0.0, 1.0],
        ]),
    ];
    for (ti, volume_to_world) in transforms.iter().enumerate() {
        for anchor in [None, Some([11.0, -7.0, 2.5])] {
            for (instance, local) in [
                (None, Transform3d::identity()),
                (Some(transforms[1]), transforms[2]),
            ] {
                verify_frame_case(&probe, (volume_to_world, anchor, instance, &local, ti));
            }
        }
    }
}

#[test]
fn slice3_build_matches_probe() {
    let Some(probe) = probe() else { return };
    let texture = make_texture(8, 8, false);
    let box_mesh = box_mesh(80.0);
    let box_layer = TextureDisplacementLayer {
        slot: 0,
        image_data: Some(texture.clone()),
        depth_mm: 2.0,
        tiling_scale: 40.0,
        projection_method: TextureProjectionMethod::Triplanar,
        ..Default::default()
    };
    let cylinder = cylinder_mesh(25.0, 50.0, 20);
    let add_layer = TextureDisplacementLayer {
        slot: 0,
        image_data: Some(texture.clone()),
        depth_mm: 1.5,
        tiling_scale: 35.0,
        projection_method: TextureProjectionMethod::Cylindrical,
        ..Default::default()
    };
    let mul_layer = TextureDisplacementLayer {
        slot: 1,
        image_data: Some(make_texture(8, 8, false)),
        depth_mm: 1.0,
        tiling_scale: 50.0,
        projection_method: TextureProjectionMethod::Triplanar,
        blend_mode: ares_core::texture_displacement::TextureBlendMode::Multiply,
        ..Default::default()
    };
    let cases: Vec<(&str, IndexedTriangleSet, Vec<TextureDisplacementLayer>)> = vec![
        ("box", box_mesh, vec![box_layer]),
        ("cylinder", cylinder, vec![add_layer, mul_layer]),
    ];
    for (name, mesh, layers) in cases {
        let mut facets = TextureDisplacementFacetsData::default();
        for layer in &layers {
            facets.painted[layer.slot as usize] = (0..mesh.indices.len() as u32).collect();
        }
        let options = TextureDisplacementOptions {
            pipeline_v2: true,
            v2_refine_mm: 6.0,
            v2_max_triangles_k: 0,
            ..Default::default()
        };
        let mut input = Vec::new();
        mesh_input(&mut input, &mesh);
        push_u32(&mut input, layers.len() as u32);
        for layer in &layers {
            let Some(png) = layer.image_data.as_ref() else {
                panic!("layer image")
            };
            push_u32(&mut input, png.len() as u32);
            input.extend_from_slice(png);
            push_i32(&mut input, layer.slot);
            push_f32(&mut input, layer.depth_mm);
            push_f32(&mut input, layer.midlevel);
            push_u32(&mut input, u32::from(layer.invert));
            push_f32(&mut input, layer.tiling_scale);
            push_f32(&mut input, layer.rotation_deg);
            push_f32(&mut input, layer.offset[0]);
            push_f32(&mut input, layer.offset[1]);
            push_u32(&mut input, u32::from(layer.tile_enabled));
            push_u32(&mut input, layer.tile_method as u32);
            push_u32(&mut input, layer.projection_method as u32);
            for v in layer.view_project_right {
                push_f32(&mut input, v);
            }
            for v in layer.view_project_up {
                push_f32(&mut input, v);
            }
            push_u32(&mut input, u32::from(layer.view_project_projective));
            for m in layer.view_project_matrix {
                push_f32(&mut input, m);
            }
            push_u32(&mut input, layer.blend_mode as u32);
            push_f32(&mut input, layer.smoothing);
            push_f32(&mut input, layer.preview_adjust.brightness);
            push_f32(&mut input, layer.preview_adjust.contrast);
            push_f32(&mut input, layer.preview_adjust.sharpness);
            push_f32(&mut input, layer.preview_adjust.blur);
            push_f32(&mut input, layer.preview_adjust.hue_deg);
        }
        push_u32(&mut input, u32::from(options.v2_regularize));
        push_u32(&mut input, u32::from(options.v2_relocate));
        push_u32(&mut input, u32::from(options.v2_flip_edges));
        push_f32(&mut input, options.v2_refine_mm);
        push_i32(&mut input, options.v2_max_triangles_k);
        push_f32(&mut input, 0.0);
        push_matrix(&mut input, &Transform3d::identity().matrix);
        let expected = run_probe(&probe, &["s4_build".into()], &input);
        let request = BuildTextureDisplacementRequest {
            mesh: &mesh,
            layers: &layers,
            facets: &facets,
            options: &options,
            volume_to_world: &Transform3d::identity(),
            resting_drop: 0.0,
            anchor: None,
        };
        let result = build_texture_displacement(&request);
        let mut actual = Vec::new();
        mesh_bytes(&mut actual, &result);
        assert_eq!(actual, expected, "build {name}");
    }
}
