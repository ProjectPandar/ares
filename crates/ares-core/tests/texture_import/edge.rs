use ares_core::texture_import::{load_glb_textured_mesh, load_obj_textured_mesh_with_resources};
use serde_json::Value;

use super::{ROOT, probe, resolver};

fn check_glb(name: &str) {
    let dir = format!("{ROOT}glb-edge/");
    let input = std::fs::read(format!("{dir}{name}.glb")).unwrap();
    let mesh = load_glb_textured_mesh(&input).unwrap();
    let probe: Value =
        serde_json::from_slice(&std::fs::read(format!("{dir}{name}-probe.json")).unwrap()).unwrap();
    let expected = &probe["texture_mesh"];
    assert_eq!(
        mesh.material_ids.len(),
        expected["material_ids"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.material_ids,
        expected["material_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap() as i32)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        mesh.material_texture_map,
        expected["material_texture_map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap() as i32)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        mesh.material_colors.len(),
        expected["material_colors"].as_array().unwrap().len()
    );
    for (index, color) in mesh.material_colors.iter().enumerate() {
        for channel in 0..4 {
            assert_eq!(
                color[channel].to_bits(),
                (expected["material_colors"][index][channel]
                    .as_f64()
                    .unwrap() as f32)
                    .to_bits(),
                "{name}: material {index}.{channel}"
            );
        }
    }
    assert_eq!(
        mesh.textures.len(),
        expected["textures"].as_array().unwrap().len()
    );
    for (index, texture) in mesh.textures.iter().enumerate() {
        assert_eq!(
            texture.data.len(),
            expected["textures"][index]["size"].as_u64().unwrap() as usize,
            "{name}: texture {index}"
        );
    }
    assert_eq!(
        mesh.vertices.len(),
        expected["vertices"].as_array().unwrap().len()
    );
    for (index, vertex) in mesh.vertices.iter().enumerate() {
        for axis in 0..3 {
            assert_eq!(
                vertex[axis].to_bits(),
                (expected["vertices"][index][axis].as_f64().unwrap() as f32).to_bits(),
                "{name}: vertex {index}.{axis}"
            );
        }
    }
    assert_eq!(
        mesh.indices.len(),
        expected["indices"].as_array().unwrap().len()
    );
    for (index, face) in mesh.indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                expected["indices"][index][corner].as_u64().unwrap() as u32,
                "{name}: index {index}.{corner}"
            );
        }
    }
    assert_eq!(mesh.uvs.len(), expected["uvs"].as_array().unwrap().len());
    for (index, uv) in mesh.uvs.iter().enumerate() {
        for axis in 0..2 {
            assert_eq!(
                uv[axis].to_bits(),
                (expected["uvs"][index][axis].as_f64().unwrap() as f32).to_bits(),
                "{name}: uv {index}.{axis}"
            );
        }
    }
}

#[test]
fn glb_material_order_matches_assimp() {
    check_glb("material_order");
}
#[test]
fn glb_primitive_without_material_uses_the_assimp_default() {
    check_glb("no_material");
}
#[test]
fn glb_nested_float_transform_matches_assimp() {
    check_glb("nested_transform");
}
#[test]
fn glb_mirrored_node_flips_the_faces() {
    check_glb("mirrored");
}
#[test]
fn glb_mesh_used_by_two_nodes_is_instanced() {
    check_glb("instanced");
}
#[test]
fn glb_untrusted_inputs_return_errors() {
    let dir = format!("{ROOT}glb-edge/");
    for name in ["accessor_too_large", "node_cycle", "draco_required"] {
        let input = std::fs::read(format!("{dir}{name}.glb")).unwrap();
        let error = load_glb_textured_mesh(&input).unwrap_err();
        assert!(!error.to_string().is_empty(), "{name}");
    }
}

#[test]
fn textured_obj_face_without_uv_index_matches_the_probe() {
    let dir = ROOT;
    let input = std::fs::read(format!("{dir}textured_missing_vt.obj")).unwrap();
    let mtl = std::fs::read(format!("{dir}textured_missing_vt.mtl")).unwrap();
    let png = std::fs::read(format!("{dir}two_color.png")).unwrap();
    let files = [("textured_missing_vt.mtl", mtl.as_slice())];
    let mesh = load_obj_textured_mesh_with_resources(
        &input,
        "textured_missing_vt.obj",
        &resolver(&files),
        &|_, name| (name == "two_color.png").then(|| png.clone()),
    )
    .unwrap()
    .unwrap();
    let load = probe("textured_missing_vt-load");
    let expected = &load["texture_mesh"];
    assert_eq!(
        mesh.vertices.len(),
        expected["vertices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.indices.len(),
        expected["indices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.uv_coords.len(),
        expected["uv_coords"].as_array().unwrap().len()
    );
    for (index, uv) in mesh.uv_coords.iter().enumerate() {
        for axis in 0..2 {
            assert_eq!(
                uv[axis].to_bits(),
                (expected["uv_coords"][index][axis].as_f64().unwrap() as f32).to_bits(),
                "uv {index}.{axis}"
            );
        }
    }
    assert_eq!(
        mesh.uv_indices.len(),
        expected["uv_indices"].as_array().unwrap().len()
    );
    for (index, face) in mesh.uv_indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                expected["uv_indices"][index][corner].as_u64().unwrap() as u32
            );
        }
    }
    assert_eq!(
        mesh.material_ids,
        expected["material_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap() as i32)
            .collect::<Vec<_>>()
    );
}
