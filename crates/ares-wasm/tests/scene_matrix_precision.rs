//! Scene matrix serialization preserves full `f64` precision of `Transform3d::to_column_major`
//! (`Geometry.hpp:477`) instead of losing mantissa bits to `transform_point(axis) - origin`.

use ares_core::{ConfigOverrides, PlaterSession};

const PAUSE_PROJECT: &[u8] = include_bytes!(
    "../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-custom-gcode-pause.3mf"
);

#[test]
fn scene_instance_matrix_matches_exact_column_major_bits_at_bed_offset() {
    let mut session = PlaterSession::load(PAUSE_PROJECT.to_vec()).unwrap();
    session.rotate_instance(0, 0, [0.0, 0.0, 0.5]).unwrap();
    session.mirror(0, 0, 0).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    let expected = reloaded.instance_transform(0, 0).unwrap().to_column_major();

    let scene = ares_wasm::scene_from_bytes(&saved).unwrap();
    let metadata: serde_json::Value = serde_json::from_str(&scene.metadata()).unwrap();
    let actual: Vec<f64> = metadata["objects"][0]["instances"][0]["matrix"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect();
    assert_eq!(actual.len(), 16);
    for (index, (&got, &want)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "matrix[{index}] lost precision: got={got:?} want={want:?}"
        );
    }
}
