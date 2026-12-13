//! Belt purge option handling with one configured filament (`BeltPurge.cpp`).

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn enabled_purge_without_marked_object_matches_native() {
    let project = super::project(
        true,
        false,
        &[("enable_belt_purge_tower", json!("1"))],
        false,
    );
    super::compare_project_with_native("enabled-without-prism", project, |native| {
        assert_prints_without_purge(native);
        assert!(!native.contains(";TYPE:Brim\n"));
    });
}

#[test]
fn marked_objects_suppress_belt_brim_with_either_purge_setting() {
    for (name, enabled, marker) in [
        ("disabled-unmarked", "0", None),
        ("disabled-marked", "0", Some("1")),
        ("enabled-unmarked", "1", None),
        ("enabled-marked", "1", Some("1")),
    ] {
        compare(
            name,
            "45",
            marker,
            &[("enable_belt_purge_tower", json!(enabled))],
            marker.is_none(),
        );
    }
}

#[test]
fn explicit_object_marker_overrides_inherited_process_marker() {
    let settings = [("belt_purge_tower_object", json!("1"))];
    compare("inherited-marker", "45", None, &settings, false);
    compare("cleared-marker", "45", Some("0"), &settings, true);
}

#[test]
fn supplied_prism_mesh_matches_native_at_different_width_settings() {
    for (name, width) in [("width-narrow", "10"), ("width-wide", "60")] {
        compare(
            name,
            "45",
            Some("1"),
            &[
                ("enable_belt_purge_tower", json!("1")),
                ("belt_purge_tower_width", json!(width)),
            ],
            false,
        );
    }
}

#[test]
fn purge_marker_preserves_the_belt_brim_tilt_window() {
    for (angle_name, angle, in_brim_window) in [
        ("0p5", "0.5", false),
        ("1", "1", true),
        ("85", "85", true),
        ("86", "86", false),
        ("neg45", "-45", true),
    ] {
        for (label, marker) in [("unmarked", None), ("marked", Some("1"))] {
            compare(
                &format!("{angle_name}-{label}"),
                angle,
                marker,
                &[],
                in_brim_window && marker.is_none(),
            );
        }
    }
}

#[test]
fn belt_does_not_emit_a_classic_prime_tower_when_enabled() {
    // Smooth timelapse would activate a classic tower even with only one
    // filament on a Cartesian printer (`Print::has_wipe_tower`).
    compare(
        "no-classic-tower",
        "45",
        None,
        &[
            ("enable_belt_purge_tower", json!("1")),
            ("enable_prime_tower", json!("1")),
            ("timelapse_type", json!("1")),
        ],
        true,
    );
}

#[test]
fn enabled_purge_with_support_matches_native() {
    let project = super::project(
        true,
        false,
        &[
            ("enable_belt_purge_tower", json!("1")),
            ("enable_support", json!("1")),
        ],
        false,
    );
    super::compare_project_with_native(
        "enabled-with-support",
        project,
        assert_prints_without_purge,
    );
}

#[test]
fn lone_marked_prism_without_tool_changes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("lone belt purge prism requires Native OrcaSlicer");
        return;
    };
    let input =
        super::multi_filament::project(2, 1, true, &[], &[("enable_belt_purge_tower", json!("1"))]);
    super::compare_project_with_native("lone-marked-prism", input.clone(), |native| {
        assert_prints_without_purge(native);
        assert!(!native.contains(";TYPE:Brim\n"));
        assert!(native.lines().any(super::multi_filament::extrudes));
        let tools = native
            .lines()
            .filter_map(|line| {
                line.strip_prefix('T')?
                    .split_ascii_whitespace()
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .collect::<Vec<_>>();
        assert_eq!(tools, [0]);
        assert!(!native.lines().any(|line| line.starts_with("; swap ")));
    });
    NativeCase::slice_live(&runner, &input, "belt-lone-prism-")
        .compare(ares_core::GenerationMetadata::default());
}

#[test]
fn prints_a_marked_multi_slot_purge_prism_with_toolchange_events() {
    // The event-bearing prism plans its toolchanges like any other object.
    let input = super::multi_filament::project(
        2,
        1,
        true,
        super::multi_filament::SWITCHES,
        &[("enable_belt_purge_tower", json!("1"))],
    );
    super::compare_project_with_native("marked-prism-toolchange-events", input, |native| {
        assert!(
            native.lines().any(|line| line == ";TYPE:Outer wall"),
            "expected prism walls in the reference output"
        );
    });
}

const ACROSS: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
const DISTINCT: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/distinct.3mf");

#[test]
fn enabled_purge_prints_unmarked_belt_copies_with_one_slot() {
    let input = inactive_purge_plate(ACROSS, "1", None);
    super::compare_project_with_native("unmarked-copies", input, assert_prints_without_purge);
}

#[test]
fn disabled_purge_prints_both_copies_of_a_marked_belt_model() {
    let input = inactive_purge_plate(ACROSS, "0", Some(2));
    super::compare_project_with_native(
        "disabled-marked-copies",
        input,
        assert_prints_without_purge,
    );
}

#[test]
fn enabled_purge_prints_one_marked_and_one_unmarked_model_with_one_slot() {
    let input = inactive_purge_plate(DISTINCT, "1", Some(4));
    super::compare_project_with_native("one-marked-placement", input, assert_prints_without_purge);
}

#[cfg(target_os = "linux")]
#[test]
fn rejects_two_printable_copies_of_a_managed_belt_purge_model() {
    use crate::{native_wall_clock::result_comparison_bytes, runner::stages};
    use std::{fs, path::Path};

    const DETAIL: &str = "The project contains multiple managed belt purge towers. Reload the plate or toggle the belt purge tower off and on to regenerate it.";
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "managed belt purge validation requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let out = work.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(
        work.join("input.3mf"),
        inactive_purge_plate(ACROSS, "1", Some(2)),
    )
    .unwrap();
    let native = stages::run(
        runner.bin(),
        super::ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(205), "{work:?}");
    let assert_diagnostic = |stderr: &[u8]| {
        assert!(
            String::from_utf8_lossy(stderr)
                .lines()
                .any(|line| line == DETAIL),
            "{work:?}"
        );
    };
    let report = |folder: &Path| {
        assert!(!folder.join("plate_1.gcode").exists(), "{work:?}");
        let bytes = fs::read(folder.join("result.json")).unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["return_code"], -51, "{work:?}");
        result_comparison_bytes(&bytes)
    };
    assert_diagnostic(&native.stderr);
    let native_report = report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = super::run_ares(work);
    assert_eq!(actual.status.code(), native.code, "{work:?}");
    assert_diagnostic(&actual.stderr);
    assert!(
        report(&out) == native_report,
        "validation report differs in {work:?}"
    );
}

fn inactive_purge_plate(input: &[u8], enabled: &str, marked: Option<u32>) -> Vec<u8> {
    super::rewrite_project(input, |name, bytes| match (name, marked) {
        ("Metadata/project_settings.config", _) => {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["enable_belt_purge_tower"] = json!(enabled);
            serde_json::to_vec(&config).unwrap()
        }
        ("Metadata/model_settings.config", Some(id)) => {
            let config = std::str::from_utf8(&bytes).unwrap();
            let object = format!("<object id=\"{id}\">");
            assert_eq!(config.matches(&object).count(), 1);
            config
                .replace(
                    &object,
                    &format!(
                        "{object}\n    <metadata key=\"belt_purge_tower_object\" value=\"1\"/>"
                    ),
                )
                .into_bytes()
        }
        _ => bytes,
    })
}

fn compare(
    label: &str,
    angle: &str,
    object_marker: Option<&str>,
    edits: &[(&str, Value)],
    has_brim: bool,
) {
    let mut settings = vec![
        ("belt_slice_rotation_angle", json!(angle)),
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("5")),
    ];
    settings.extend_from_slice(edits);
    let input = super::project_with(true, false, &settings, false, |name, bytes| {
        if let Some(marker) = object_marker.filter(|_| name == "Metadata/model_settings.config") {
            let config = std::str::from_utf8(&bytes).unwrap();
            let object_setting = "<metadata key=\"extruder\" value=\"1\"/>";
            assert_eq!(config.matches(object_setting).count(), 1);
            return config
                .replace(
                    object_setting,
                    &format!(
                        "{object_setting}\n    <metadata key=\"belt_purge_tower_object\" value=\"{marker}\"/>"
                    ),
                )
                .into_bytes();
        }
        bytes
    });
    super::compare_project_with_native(label, input, |native| {
        assert_prints_without_purge(native);
        assert_eq!(native.contains(";TYPE:Brim\n"), has_brim, "{label}");
    });
}

fn assert_prints_without_purge(native: &str) {
    assert!(native.contains(";TYPE:Outer wall\n"));
    assert!(!native.contains(";TYPE:Prime tower\n"));
    assert!(!native.contains("; WIPE_TOWER_START\n"));
    assert!(!native.contains("; PURGING FINISHED\n"));
}
