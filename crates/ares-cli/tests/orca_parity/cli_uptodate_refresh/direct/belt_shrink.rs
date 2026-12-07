use std::fs;

use serde_json::{Value, json};

use super::super::gcodes_support::repack_file;
use super::{artifact_dir, assert_pair_succeeded, direct_args, run_pair};
use crate::{golden::compare_ordered_bytes_generator_only, runner::OrcaRunner};

const SOURCE: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");

#[test]
fn equal_belt_bed_preserves_placement_with_saved_tower_enabled() {
    compare(250, "1", false);
}

#[test]
fn equal_belt_bed_preserves_placement_with_saved_tower_disabled() {
    compare(250, "0", false);
}

#[test]
fn smaller_belt_bed_recenters_placement_with_saved_tower_enabled() {
    compare(270, "1", false);
}

#[test]
fn smaller_belt_bed_recenters_placement_with_saved_tower_disabled() {
    compare(270, "0", false);
}

#[test]
fn larger_belt_bed_recenters_placement_with_saved_tower_enabled() {
    compare(230, "1", false);
}

#[test]
fn larger_belt_bed_recenters_placement_with_saved_tower_disabled() {
    compare(230, "0", false);
}

#[test]
fn equal_belt_exclusion_recenters_placement_with_saved_tower_enabled() {
    compare(250, "1", true);
}

#[test]
fn equal_belt_exclusion_recenters_placement_with_saved_tower_disabled() {
    compare(250, "0", true);
}

fn compare(saved_width: u32, tower: &str, changed_exclusion: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    let model = root.join("retained.3mf");
    repack_file(SOURCE, &model, |settings| {
        assert_eq!(settings["belt_printer"], "1");
        assert_eq!(settings["wipe_tower_x"], json!(["15"]));
        assert_eq!(settings["wipe_tower_y"], json!(["220"]));
        settings.insert(
            "printable_area".into(),
            json!([
                "0x0",
                format!("{saved_width}x0"),
                format!("{saved_width}x2000"),
                "0x2000"
            ]),
        );
        settings.insert("enable_prime_tower".into(), json!(tower));
        if changed_exclusion {
            settings.insert(
                "bed_exclude_area".into(),
                json!(["0x0", "20x0", "20x20", "0x20"]),
            );
        }
        settings.insert(
            "different_settings_to_system".into(),
            json!(["enable_prime_tower", "", ""]),
        );
    });
    let native_root = root.join("native");
    let ares_root = root.join("ares");
    for dir in [&native_root, &ares_root] {
        fs::create_dir(dir).unwrap();
        fs::copy(&model, dir.join("retained.3mf")).unwrap();
    }
    let argv = direct_args(1, "out", &["--debug", "3", "--uptodate"]);
    let (native, ares) = run_pair(&runner, &native_root, &ares_root, &argv);
    for (dir, output) in [(&native_root, &native), (&ares_root, &ares)] {
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
    }
    assert_pair_succeeded(&native, &ares, &root);
    let [expected, actual] = [native_root, ares_root].map(|dir| {
        let report: Value =
            serde_json::from_slice(&fs::read(dir.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], 0, "{dir:?}");
        assert_eq!(report["plate_index"], 1, "{dir:?}");
        let gcode = fs::read(dir.join("out/plate_1.gcode")).unwrap();
        let text = std::str::from_utf8(&gcode).unwrap();
        assert!(text.contains("; belt_printer = 1\n"), "{dir:?}");
        assert!(
            text.contains("; printable_area = 0x0,250x0,250x2000,0x2000\n"),
            "{dir:?}"
        );
        assert!(!text.contains(";TYPE:Prime tower\n"), "{dir:?}");
        gcode
    });
    compare_ordered_bytes_generator_only(&expected, &actual)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}
