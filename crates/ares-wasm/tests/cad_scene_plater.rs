use ares_core::CadImportOptions;
use ares_wasm::{PlaterSession, cad_triangle_count_bytes, scene_from_bytes};

const THREE_MF: &[u8] = include_bytes!("../../../tests/parity/summary/time-cost.3mf");
const STEP_BOX: &[u8] =
    include_bytes!("../../ares-core/tests/fixtures/cad/step/security_classification.step");
const STEP_CONE: &[u8] =
    include_bytes!("../../ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step");
const STEP_MULTI: &[u8] =
    include_bytes!("../../ares-core/tests/fixtures/cad/step/utf8_part_names.step");
const ASCII_STL: &[u8] = b"solid pyramid\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 10 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 10 0\nvertex 0 0 10\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 0 10\nvertex 10 0 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 10 0 0\nvertex 0 0 10\nvertex 0 10 0\nendloop\nendfacet\nendsolid pyramid";

#[test]
fn scene_from_bytes_disambiguates_3mf_step_and_stl() {
    // 3MF: ZIP container with project settings.
    let mut three_mf = scene_from_bytes(THREE_MF).expect("3MF scene");
    let meta: serde_json::Value = serde_json::from_str(&three_mf.metadata()).unwrap();
    assert_eq!(meta["format"], "3mf");
    assert!(meta["settings"].is_object());
    assert!(!three_mf.take_positions().is_empty());
    assert!(!three_mf.take_indices().is_empty());

    // STEP: ISO-10303-21 text, preserving multi-part volumes.
    let mut step = scene_from_bytes(STEP_MULTI).expect("STEP scene");
    let meta: serde_json::Value = serde_json::from_str(&step.metadata()).unwrap();
    assert_eq!(meta["format"], "step");
    assert!(meta["settings"].is_null());
    assert_eq!(meta["objects"].as_array().unwrap().len(), 1);
    assert!(meta["objects"][0]["volumes"].as_array().unwrap().len() > 1);
    assert!(!step.take_positions().is_empty());
    assert!(!step.take_indices().is_empty());

    // STL: ASCII STL.
    let mut stl = scene_from_bytes(ASCII_STL).expect("STL scene");
    let meta: serde_json::Value = serde_json::from_str(&stl.metadata()).unwrap();
    assert_eq!(meta["format"], "stl");
    assert!(meta["settings"].is_null());
    assert!(!stl.take_positions().is_empty());
    assert!(!stl.take_indices().is_empty());
}

#[test]
fn plater_session_loads_3mf_and_step_cleanly() {
    let three_mf = PlaterSession::from_bytes(THREE_MF.to_vec(), "time-cost.3mf".to_owned())
        .expect("3MF plater session");
    let mut three_mf_scene = three_mf.scene().unwrap();
    assert!(!three_mf_scene.take_positions().is_empty());

    let step = PlaterSession::from_bytes(STEP_BOX.to_vec(), "bracket.step".to_owned())
        .expect("STEP plater session");
    let mut step_scene = step.scene().unwrap();
    let step_meta: serde_json::Value = serde_json::from_str(&step_scene.metadata()).unwrap();
    assert_eq!(step_meta["objects"][0]["name"], "bracket.step");
    assert_eq!(step_meta["plates"].as_array().unwrap().len(), 1);
    assert!(!step_scene.take_positions().is_empty());
    assert!(!step_scene.take_indices().is_empty());
}

#[test]
fn cad_triangle_count_previews_step_and_rejects_non_step() {
    let step_tris = cad_triangle_count_bytes(STEP_BOX, None, None).expect("STEP triangle count");
    let mut step_scene = scene_from_bytes(STEP_BOX).expect("STEP scene");
    assert!(step_tris > 0);
    assert_eq!(step_tris, step_scene.take_indices().len() / 3);

    assert!(cad_triangle_count_bytes(THREE_MF, None, None).is_err());
    assert!(cad_triangle_count_bytes(ASCII_STL, None, None).is_err());
}

#[test]
fn malformed_inputs_return_clear_errors() {
    for bad in [
        &b""[..],
        b"not a valid model",
        b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;",
    ] {
        assert!(scene_from_bytes(bad).is_err());
        assert!(PlaterSession::from_bytes(bad.to_vec(), "bad.step".to_owned()).is_err());
    }
}

#[test]
fn plater_session_from_step_honors_deflection_and_matches_preview_count() {
    let coarse = CadImportOptions {
        linear_deflection: 0.1,
        angle_deflection: 1.0,
        split_compound: false,
    };
    let fine = CadImportOptions {
        linear_deflection: 0.001,
        angle_deflection: 0.1,
        split_compound: false,
    };

    let coarse_preview = cad_triangle_count_bytes(
        STEP_CONE,
        Some(coarse.linear_deflection),
        Some(coarse.angle_deflection),
    )
    .expect("coarse preview count");
    let fine_preview = cad_triangle_count_bytes(
        STEP_CONE,
        Some(fine.linear_deflection),
        Some(fine.angle_deflection),
    )
    .expect("fine preview count");
    assert!(
        coarse_preview < fine_preview,
        "expected coarse ({coarse_preview}) < fine ({fine_preview})"
    );

    let coarse_session = PlaterSession::from_step_bytes(STEP_CONE, "cone.step".to_owned(), coarse)
        .expect("coarse STEP session");
    let fine_session = PlaterSession::from_step_bytes(STEP_CONE, "cone.step".to_owned(), fine)
        .expect("fine STEP session");

    assert_eq!(
        coarse_session.scene().unwrap().take_indices().len() / 3,
        coarse_preview
    );
    assert_eq!(
        fine_session.scene().unwrap().take_indices().len() / 3,
        fine_preview
    );

    // JSON wire shape mirrors `StepMeshDialog` (`filename`, `linearDeflection`, `angleDeflection`, `splitCompound`).
    let json_session = PlaterSession::from_step_json(
        STEP_CONE,
        r#"{"filename":"cone.step","linearDeflection":0.1,"angleDeflection":1.0,"splitCompound":true}"#,
    )
    .expect("STEP session from JSON options");
    assert_eq!(
        json_session.scene().unwrap().take_indices().len() / 3,
        coarse_preview
    );

    // Reject unknown JSON fields and invalid deflections.
    assert!(
        PlaterSession::from_step_json(
            STEP_CONE,
            r#"{"filename":"cone.step","linearDeflection":0.1,"angleDeflection":1.0,"splitCompound":false,"extra":1}"#,
        )
        .is_err()
    );
    for invalid in [
        CadImportOptions {
            linear_deflection: 0.0,
            ..coarse
        },
        CadImportOptions {
            angle_deflection: -0.5,
            ..coarse
        },
        CadImportOptions {
            linear_deflection: f64::NAN,
            ..coarse
        },
    ] {
        assert!(
            PlaterSession::from_step_bytes(STEP_CONE, "cone.step".to_owned(), invalid).is_err()
        );
    }
}

#[test]
fn stl_scene_uses_indexed_mesh_positions() {
    let mut scene = scene_from_bytes(ASCII_STL).expect("STL scene");
    let meta: serde_json::Value = serde_json::from_str(&scene.metadata()).unwrap();
    let positions = scene.take_positions();
    let indices = scene.take_indices();
    let model = ares_core::load_model(ASCII_STL).unwrap();
    let soup_vertices = model.triangles().len() * 3;
    assert!(positions.len() / 3 < soup_vertices);
    assert_eq!(
        positions.len() / 3,
        meta["objects"][0]["volumes"][0]["vertexCount"]
    );
    assert_eq!(
        indices.len(),
        meta["objects"][0]["volumes"][0]["indexCount"]
    );
    assert_eq!(indices.len(), model.triangles().len() * 3);
    for (face, source) in indices.as_chunks::<3>().0.iter().zip(model.triangles()) {
        for (index, point) in face.iter().zip(source.vertices()) {
            let base = *index as usize * 3;
            assert_eq!(
                [positions[base], positions[base + 1], positions[base + 2]],
                [point.x, point.y, point.z]
            );
        }
    }
    assert_eq!(
        meta["objects"][0]["volumes"][0]["splittable"],
        model.is_splittable()
    );
}
