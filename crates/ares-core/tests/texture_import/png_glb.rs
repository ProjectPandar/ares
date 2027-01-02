use ares_core::texture_import::{
    load_glb_textured_mesh, load_obj_textured_mesh_with_resources, texture_to_painting,
};
use serde_json::Value;

use super::{ROOT, colors, probe, resolver, settings};

fn check_painted(actual: &ares_core::texture_import::PaintedMesh, expected: &Value) {
    assert_eq!(colors(&expected["cluster_colors"]), actual.cluster_colors);
    assert_eq!(colors(&expected["face_colors"]), actual.face_colors);
    assert_eq!(
        actual.indices.len(),
        expected["indices"].as_array().unwrap().len()
    );
    assert_eq!(
        actual.vertices.len(),
        expected["vertices"].as_array().unwrap().len()
    );
    for (index, face) in actual.indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                expected["indices"][index][corner].as_u64().unwrap() as u32,
                "index {index}.{corner}"
            );
        }
    }
    for (index, vertex) in actual.vertices.iter().enumerate() {
        let expected_vertex = [
            expected["vertices"][index][0].as_f64().unwrap() as f32,
            expected["vertices"][index][1].as_f64().unwrap() as f32,
            expected["vertices"][index][2].as_f64().unwrap() as f32,
        ];
        assert_eq!(*vertex, expected_vertex, "vertex {index}");
    }
}

#[test]
fn png_textured_obj_paints_like_the_probe() {
    let obj = std::fs::read(format!("{ROOT}textured_png.obj")).unwrap();
    let mtl = std::fs::read(format!("{ROOT}textured_png.mtl")).unwrap();
    let png = std::fs::read(format!("{ROOT}two_color.png")).unwrap();
    let files = [("textured_png.mtl", mtl.as_slice())];
    let mesh = load_obj_textured_mesh_with_resources(
        &obj,
        "textured_png.obj",
        &resolver(&files),
        &|_, name| (name == "two_color.png").then(|| png.clone()),
    )
    .unwrap()
    .unwrap();
    let load = probe("textured_png-load");
    let expected_mesh = &load["texture_mesh"];
    assert_eq!(
        mesh.vertices.len(),
        expected_mesh["vertices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.indices.len(),
        expected_mesh["indices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.uv_coords.len(),
        expected_mesh["uv_coords"].as_array().unwrap().len()
    );
    for (index, uv) in mesh.uv_coords.iter().enumerate() {
        for axis in 0..2 {
            assert_eq!(
                uv[axis].to_bits(),
                (expected_mesh["uv_coords"][index][axis].as_f64().unwrap() as f32).to_bits()
            );
        }
    }
    assert_eq!(
        mesh.material_ids.len(),
        expected_mesh["material_ids"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.material_texture_map
            .iter()
            .map(|&value| value as i64)
            .collect::<Vec<_>>(),
        expected_mesh["material_texture_map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect::<Vec<_>>()
    );
    let painted = texture_to_painting(&mesh, &settings()).unwrap();
    let probe = probe("textured_png-paint");
    let expected = &probe["painted"];
    assert_eq!(colors(&expected["cluster_colors"]), painted.cluster_colors);
    assert_eq!(colors(&expected["face_colors"]), painted.face_colors);
    check_painted(&painted, expected);
}

#[test]
fn glb_textured_model_loads_and_paints_like_the_probe() {
    let bytes = std::fs::read(format!("{ROOT}two_color_png.glb")).unwrap();
    let mesh = load_glb_textured_mesh(&bytes).unwrap();
    let load = probe("two_color_png-load");
    let expected = &load["texture_mesh"];
    assert_eq!(
        mesh.vertices.len(),
        expected["vertices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.indices.len(),
        expected["indices"].as_array().unwrap().len()
    );
    assert_eq!(mesh.uvs.len(), expected["uvs"].as_array().unwrap().len());
    assert_eq!(
        mesh.material_ids.len(),
        expected["material_ids"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.material_texture_map
            .iter()
            .map(|&value| value as i64)
            .collect::<Vec<_>>(),
        expected["material_texture_map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        mesh.textures.len(),
        expected["textures"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.textures[0].data.len(),
        expected["textures"][0]["size"].as_u64().unwrap() as usize
    );
    for (index, vertex) in mesh.vertices.iter().enumerate() {
        for axis in 0..3 {
            assert_eq!(
                vertex[axis].to_bits(),
                (expected["vertices"][index][axis].as_f64().unwrap() as f32).to_bits(),
                "vertex {index}.{axis}"
            );
        }
    }
    for (index, face) in mesh.indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                expected["indices"][index][corner].as_u64().unwrap() as u32,
                "index {index}.{corner}"
            );
        }
    }
    for (index, uv) in mesh.uvs.iter().enumerate() {
        for axis in 0..2 {
            assert_eq!(
                uv[axis].to_bits(),
                (expected["uvs"][index][axis].as_f64().unwrap() as f32).to_bits(),
                "uv {index}.{axis}"
            );
        }
    }
    let painted = texture_to_painting(&mesh, &settings()).unwrap();
    let probe = probe("two_color_png-paint");
    check_painted(&painted, &probe["painted"]);
}
