use std::fs;

use serde_json::{Map, Value, json};

use super::independent_heads::{STANDARD, add_mixed_slot};
use crate::object_emission_cases::belt_print::{self, rewrite_project, run_ares};

const TWO_SLOT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);
const MESH: &str = "3D/Objects/cube10.stl_1.model";

#[test]
fn short_flush_table_does_not_panic() {
    let input = rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        add_mixed_slot(&mut config);
        config.insert(
            "flush_volumes_matrix".into(),
            json!(["0", "280", "280", "280", "0", "280", "280", "280", "0"]),
        );
        config.insert("flush_multiplier".into(), json!(["0.3"]));
        serde_json::to_vec(&config).unwrap()
    });
    let work = tempfile::Builder::new()
        .prefix("short-flush-belt-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::create_dir(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let result = run_ares(&work);
    assert!(
        result.status.success(),
        "Ares exited {:?} in {work:?}: {}",
        result.status.code(),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!String::from_utf8_lossy(&result.stderr).contains("panicked"));
    assert!(fs::metadata(work.join("out/plate_1.gcode")).unwrap().len() > 0);
}

#[test]
fn painted_filaments_on_the_tilted_belt_match_native() {
    for (name, code) in [
        ("belt-painted-filament-two", "8"),
        ("belt-painted-filament-one", "4"),
    ] {
        let input = paint_triangle(code);
        belt_print::compare_project_with_native(name, input, |native| {
            if code == "8" {
                assert!(native.lines().any(|line| line == "; filament: 1,2"));
                assert!(native.lines().any(|line| line == "T1"));
            }
        });
    }
}

fn paint_triangle(code: &str) -> Vec<u8> {
    rewrite_project(TWO_SLOT, |member, bytes| {
        if member != MESH {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let triangle = r#"<triangle v1="0" v2="2" v3="1"/>"#;
        assert_eq!(xml.matches(triangle).count(), 1);
        xml.replacen(
            triangle,
            &format!(r#"<triangle paint_color="{code}" v1="0" v2="2" v3="1"/>"#),
            1,
        )
        .into_bytes()
    })
}
