use ares_core::{
    Placement, ProfileSliceRequest, Transform3d, lay_on_face_planes, lay_on_face_rotation,
    profile_placed_project,
};
use serde_json::{Value, json};

#[test]
fn lay_on_face_rotation_preserves_eigen_quaternion_rounding() {
    let matrix = lay_on_face_rotation([1., 1., -4.], Transform3d::IDENTITY).to_column_major();
    // Eigen 5.0.1 Quaterniond::FromTwoVectors(normal.normalized(), -UnitZ()),
    // toRotationMatrix(), on x86-64 SSE2.
    let expected = [
        0x3fef_15be_eeff_7d33,
        0xbf9d_4822_2010_59a1,
        0xbfce_2b7d_ddfe_fa68,
        0xbf9d_4822_2010_59a1,
        0x3fef_15be_eeff_7d33,
        0xbfce_2b7d_ddfe_fa68,
        0x3fce_2b7d_ddfe_fa68,
        0x3fce_2b7d_ddfe_fa68,
        0x3fee_2b7d_ddfe_fa66,
    ];
    let bits = [0, 1, 2, 4, 5, 6, 8, 9, 10].map(|index| matrix[index].to_bits());
    assert_eq!(bits, expected);
}

fn catalog_parts() -> (Value, Value) {
    let machine = json!({
        "type": "machine", "name": "Acme A1 0.4 nozzle", "from": "system",
        "instantiation": "true", "printer_model": "A1", "printer_variant": "0.4",
        "nozzle_diameter": [0.4],
        "printable_area": ["0x0", "256x0", "256x256", "0x256"],
        "use_relative_e_distances": false
    });
    let process = json!({
        "type": "process", "name": "0.20mm Standard @A1", "from": "system",
        "instantiation": "true", "layer_height": "0.2"
    });
    let filament = json!({
        "type": "filament", "name": "Acme PLA", "from": "system",
        "instantiation": "true", "filament_diameter": [1.75]
    });
    let vendor = json!({
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "A1", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}]
        },
        "files": {
            "model.json": {"name": "A1", "nozzle_diameter": "0.4"},
            "machine.json": machine,
            "process.json": process,
            "filament.json": filament
        }
    });
    (
        json!({"vendors": [vendor], "imports": []}),
        json!({
            "machine": "Acme A1 0.4 nozzle",
            "process": "0.20mm Standard @A1",
            "filaments": ["Acme PLA"]
        }),
    )
}

fn tetrahedron() -> Vec<u8> {
    b"solid tetrahedron
facet normal 0 0 -1
 outer loop
  vertex 0 0 0
  vertex 0 8 0
  vertex 12 0 0
 endloop
endfacet
facet normal -1 0 0
 outer loop
  vertex 0 0 0
  vertex 0 0 5
  vertex 0 8 0
 endloop
endfacet
facet normal 0 -1 0
 outer loop
  vertex 0 0 0
  vertex 12 0 0
  vertex 0 0 5
 endloop
endfacet
facet normal 0.333 0.5 0.8
 outer loop
  vertex 12 0 0
  vertex 0 8 0
  vertex 0 0 5
 endloop
endfacet
endsolid tetrahedron"
        .to_vec()
}

#[tokio::test]
async fn lay_on_face_planes_preserve_upstream_candidate_order() {
    let (catalog, selection) = catalog_parts();
    let catalog_json = catalog.to_string();
    let selection_json = selection.to_string();
    let project = profile_placed_project(
        tetrahedron(),
        ProfileSliceRequest {
            filename: "tetrahedron.stl",
            catalog_json: &catalog_json,
            selection_json: &selection_json,
            plate: None,
            overrides: &ares_core::ConfigOverrides::default(),
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    let object = &project.objects()[0];
    let planes = lay_on_face_planes(object, object.instances()[0].transform());

    assert_eq!(planes.len(), 4);
    let areas: Vec<f32> = planes.iter().map(|plane| plane.area).collect();
    assert_eq!(areas, vec![60.033_325, 48.0, 30.0, 20.0]);
    assert!(planes.windows(2).all(|pair| pair[0].area >= pair[1].area));
    assert!(planes.iter().all(|plane| plane.outline.len() == 3));
    assert!(
        planes
            .iter()
            .all(|plane| plane.normal.iter().all(|value| value.is_finite()))
    );
}

#[tokio::test]
async fn lay_on_face_plane_center_matches_block_inverse_rounding() {
    let (catalog, selection) = catalog_parts();
    let catalog_json = catalog.to_string();
    let selection_json = selection.to_string();
    let project = profile_placed_project(
        include_bytes!("../../../tests/parity/irregular-tetrahedron.stl").to_vec(),
        ProfileSliceRequest {
            filename: "irregular-tetrahedron.stl",
            catalog_json: &catalog_json,
            selection_json: &selection_json,
            plate: None,
            overrides: &ares_core::ConfigOverrides::default(),
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    let object = &project.objects()[0];
    // The rotated instance matrix under a 180x180 loaded bed: the
    // align-to-Y rotation (quaternion form) with no offset, in 3MF order.
    let instance = Transform3d::parse_3mf(
        "-0.3264300351449396 0.9452213667471093 0 -0.9452213667471093 -0.3264300351449396 0 0 0 1 0 0 0",
    )
    .unwrap();
    let planes = lay_on_face_planes(object, instance);
    let plane = planes
        .iter()
        .find(|plane| (plane.normal[0] + 0.9906211495399475).abs() < 1e-15)
        .expect("tetrahedron side plane");
    // Native center z through Eigen's block-inverse normal matrix.
    assert_eq!(plane.center.z.to_bits(), 0x4023555555555557);
}
