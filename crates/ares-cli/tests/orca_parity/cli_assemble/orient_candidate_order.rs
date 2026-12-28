use std::fs;

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn scaled_open_cube(scale: f32) -> Vec<u8> {
    let source = fs::read(parity_fixture("cli-info/cube10-open.stl")).unwrap();
    let mut out = source[..84].to_vec();
    let facets = u32::from_le_bytes(source[80..84].try_into().unwrap()) as usize;
    for index in 0..facets {
        let start = 84 + index * 50;
        let facet = &source[start..start + 50];
        out.extend_from_slice(&facet[..12]);
        for bytes in facet[12..48].as_chunks::<4>().0 {
            let value = f32::from_le_bytes(*bytes) * scale;
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&facet[48..]);
    }
    out
}

#[test]
fn orientation_candidates_match_native_before_placement() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("orient-candidate-order-")
        .tempdir()
        .unwrap();
    let bytes = scaled_open_cube(0.002);
    for (label, args) in [
        ("slice", vec!["--orient", "1", "--slice", "0", "hole_m.stl"]),
        ("info", vec!["--orient", "1", "--info", "hole_m.stl"]),
    ] {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("hole_m.stl"), &bytes).unwrap();
        }
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_equal_outputs(label, &native, &ares);
    }
}
