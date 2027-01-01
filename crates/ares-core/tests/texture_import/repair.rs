use ares_core::texture_import::{
    MeshRepairDecision, TexturePaintingSettings, face_colors_to_painting, load_obj_textured_mesh,
};
use serde_json::Value;

use super::{ROOT, colors, probe, resolver};

fn repair_settings() -> TexturePaintingSettings {
    TexturePaintingSettings {
        target_colors_num: 0,
        smooth_weight: 0.5,
        mesh_repair_decision: MeshRepairDecision::RepairAndImport,
        ..TexturePaintingSettings::default()
    }
}

fn check_mesh(actual: &ares_core::texture_import::PaintedMesh, expected: &Value) {
    let vertices = expected["vertices"].as_array().unwrap();
    assert_eq!(actual.vertices.len(), vertices.len());
    for (index, vertex) in actual.vertices.iter().enumerate() {
        for axis in 0..3 {
            assert_eq!(
                vertex[axis].to_bits(),
                (vertices[index][axis].as_f64().unwrap() as f32).to_bits()
            );
        }
    }
    let indices = expected["indices"].as_array().unwrap();
    assert_eq!(actual.indices.len(), indices.len());
    for (index, face) in actual.indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                indices[index][corner].as_u64().unwrap() as u32
            );
        }
    }
    assert_eq!(actual.face_colors, colors(&expected["face_colors"]));
    assert_eq!(actual.cluster_colors, colors(&expected["cluster_colors"]));
}

#[test]
fn open_mesh_repair_matches_the_probe() {
    let obj = std::fs::read(format!("{ROOT}open_mesh.obj")).unwrap();
    let mtl = std::fs::read(format!("{ROOT}open_mesh.mtl")).unwrap();
    let files = [("open_mesh.mtl", mtl.as_slice())];
    let mesh = load_obj_textured_mesh(&obj, "open_mesh.obj", &resolver(&files))
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &repair_settings()).unwrap();
    let expected = probe("open_mesh-paint-repair");
    check_mesh(&painted, &expected["painted"]);
}
