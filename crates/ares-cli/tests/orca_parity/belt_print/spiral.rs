use crate::{OrcaRunner, golden, runner::stages};
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn belt_spiral_vase_with_unused_second_slot_matches_native() {
    compare_multi_slot(
        "belt-spiral-two-slot1-vase",
        multi_slot_project("two-slot1", true),
    )
    .await;
}

#[tokio::test]
async fn belt_spiral_vase_with_selected_second_slot_matches_native() {
    compare_multi_slot(
        "belt-spiral-two-slot2-vase",
        multi_slot_project("two-slot2", true),
    )
    .await;
}

#[tokio::test]
async fn belt_spiral_vase_with_selected_third_slot_matches_native() {
    compare_multi_slot(
        "belt-spiral-three-slot3-vase",
        multi_slot_project("three-slot3", true),
    )
    .await;
}

#[tokio::test]
async fn belt_spiral_vase_with_unused_slots_and_selected_first_matches_native() {
    compare_multi_slot(
        "belt-spiral-four-slot1-vase",
        multi_slot_project("four-slot1", true),
    )
    .await;
}

#[tokio::test]
async fn belt_spiral_vase_with_selected_fourth_slot_matches_native() {
    compare_multi_slot(
        "belt-spiral-four-slot4-vase",
        multi_slot_project("four-slot4", true),
    )
    .await;
}

#[tokio::test]
async fn multi_slot_spiral_disabled_controls_match_native() {
    for (name, fixture) in [
        ("two-slot1", "belt-spiral-two-slot1-control"),
        ("two-slot2", "belt-spiral-two-slot2-control"),
        ("three-slot3", "belt-spiral-three-slot3-control"),
        ("four-slot1", "belt-spiral-four-slot1-control"),
        ("four-slot4", "belt-spiral-four-slot4-control"),
    ] {
        compare_multi_slot(fixture, multi_slot_project(name, false)).await;
    }
}

async fn compare_multi_slot(name: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt spiral multi-slot parity requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        super::ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = super::run_ares(&work);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}: {}",
        result.status,
        String::from_utf8_lossy(&result.stderr),
    );
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

fn multi_slot_project(name: &str, spiral: bool) -> Vec<u8> {
    const FIXTURES: &[(&str, &[u8])] = &[
        (
            "two-slot1",
            include_bytes!(
                "../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
            ),
        ),
        (
            "two-slot2",
            include_bytes!(
                "../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots-slot2.3mf"
            ),
        ),
        (
            "three-slot3",
            include_bytes!(
                "../../../../../tests/parity/belt-placement/ir3-v2-single-part-three-slots-slot3.3mf"
            ),
        ),
        (
            "four-slot1",
            include_bytes!(
                "../../../../../tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot1.3mf"
            ),
        ),
        (
            "four-slot4",
            include_bytes!(
                "../../../../../tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot4.3mf"
            ),
        ),
    ];
    let (_, fixture) = FIXTURES.iter().find(|(key, _)| *key == name).unwrap();
    super::rewrite_project(fixture, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config = String::from_utf8(bytes).unwrap();
        for (key, value) in [
            ("spiral_mode", if spiral { "1" } else { "0" }),
            ("wall_loops", "1"),
            ("bottom_shell_layers", "2"),
            ("top_shell_layers", "0"),
            ("sparse_infill_density", "0%"),
            ("enable_support", "0"),
            ("enforce_support_layers", "0"),
            ("detect_thin_wall", "0"),
            ("overhang_reverse", "0"),
            ("timelapse_type", "0"),
            ("enable_wrapping_detection", "0"),
            ("skirt_loops", "0"),
            ("skirt_height", "0"),
            ("enable_prime_tower", "0"),
            ("enable_belt_purge_tower", "0"),
            ("brim_type", "no_brim"),
            ("brim_width", "0"),
            ("leading_brim_length", "0"),
            ("extra_brim_width", "0"),
        ] {
            config = replace_setting(&config, key, value);
        }
        config.into_bytes()
    })
}

fn replace_setting(config: &str, key: &str, value: &str) -> String {
    let marker = format!("\"{key}\":");
    let Some(marker_start) = config.find(&marker) else {
        let end = config.rfind('}').unwrap();
        return format!("{},\"{key}\":\"{value}\"{}", &config[..end], &config[end..]);
    };
    let start = marker_start + marker.len();
    let value_start = start + config[start..].len() - config[start..].trim_start().len();
    assert_eq!(&config[value_start..value_start + 1], "\"");
    let value_end = config[value_start + 1..].find('\"').unwrap() + value_start + 1;
    format!(
        "{}\"{}\"{}",
        &config[..value_start],
        value,
        &config[value_end + 1..]
    )
}

fn settings(angle: &str, skirt_height: &str) -> Vec<(&'static str, serde_json::Value)> {
    vec![
        ("belt_slice_rotation_angle", json!(angle)),
        ("spiral_mode", json!("1")),
        ("wall_loops", json!("1")),
        ("bottom_shell_layers", json!("2")),
        ("top_shell_layers", json!("0")),
        ("sparse_infill_density", json!("0%")),
        ("skirt_loops", json!("0")),
        ("skirt_height", json!(skirt_height)),
        ("enable_support", json!("0")),
    ]
}

#[test]
fn belt_spiral_x90_matches_native() {
    let edits = settings("90", "0");
    super::compare_output("spiral-x90", true, false, &edits, |_| {});
}

#[test]
fn belt_spiral_x45_matches_native() {
    let edits = settings("45", "0");
    super::compare_output("spiral-x45", true, false, &edits, |_| {});
}

#[test]
fn belt_spiral_skirt_height_delays_spiralization() {
    let zero = settings("90", "0");
    super::compare_output("spiral-skirt-height-zero", true, false, &zero, |_| {});
    let four = settings("90", "4");
    super::compare_output("spiral-skirt-height-four", true, false, &four, |_| {});
}

#[test]
fn belt_spiral_identity_remap_matches_native() {
    let mut edits = settings("90", "0");
    edits.extend([
        ("gcode_remap_x", json!("pos_x")),
        ("gcode_remap_y", json!("pos_y")),
        ("gcode_remap_z", json!("pos_z")),
    ]);
    super::compare_output("spiral-identity-remap", true, false, &edits, |_| {});
}

#[test]
fn belt_spiral_layer_travel_uses_z_speed_and_comment() {
    // The printed layers start at id 388; the first ones stay below the skirt height.
    let mut edits = settings("45", "395");
    edits.extend([
        ("travel_speed_z", json!(["12"])),
        ("gcode_comments", json!("1")),
    ]);
    super::compare_output("spiral-layer-travel", true, false, &edits, |_| {});
}

#[test]
fn flat_bed_spiral_output_matches_native() {
    let edits = settings("90", "0");
    super::compare_output("spiral-flat-bed", false, false, &edits, |_| {});
}

#[test]
fn belt_spiral_prints_the_single_printable_copy() {
    super::compare_project("belt-spiral-disabled-copy", copies(true, Some(false), &[]));
}

#[test]
fn flat_bed_spiral_prints_the_single_printable_copy() {
    super::compare_project("flat-spiral-disabled-copy", copies(false, Some(false), &[]));
}

#[test]
fn belt_spiral_prints_a_single_copy() {
    super::compare_project("belt-spiral-one-copy", copies(true, None, &[]));
}

fn copies(belt: bool, second_copy: Option<bool>, extra: &[(&str, serde_json::Value)]) -> Vec<u8> {
    const ACROSS: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
    super::rewrite_project(ACROSS, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            config.insert("belt_printer".into(), json!(if belt { "1" } else { "0" }));
            config.extend(
                settings("45", "0")
                    .into_iter()
                    .chain(extra.iter().cloned())
                    .map(|(key, value)| (key.to_owned(), value)),
            );
            serde_json::to_vec(&config).unwrap()
        }
        "3D/3dmodel.model" => {
            let model = String::from_utf8(bytes).unwrap();
            let second = model
                .split_inclusive('\n')
                .find(|line| line.contains("65 100 0\" printable=\"1\""))
                .unwrap();
            match second_copy {
                Some(true) => model,
                Some(false) => model.replacen(
                    second,
                    &second.replace("printable=\"1\"", "printable=\"0\""),
                    1,
                ),
                None => model.replacen(second, "", 1),
            }
            .into_bytes()
        }
        _ => bytes,
    })
}

#[cfg(target_os = "linux")]
const BRIM_DETAIL: &str =
    "Brim is not compatible with spiral vase mode on a belt printer. Disable one of them.";
#[cfg(target_os = "linux")]
const COPY_DETAIL: &str =
    "Please select \"By object\" print sequence to print multiple objects in spiral vase mode.";

#[cfg(target_os = "linux")]
fn brim_settings() -> [(&'static str, serde_json::Value); 2] {
    [
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("2")),
    ]
}

#[cfg(target_os = "linux")]
#[test]
fn rejects_belt_spiral_with_active_brim() {
    let mut edits = settings("45", "0");
    edits.extend(brim_settings());
    rejects(
        "spiral-active-brim",
        super::project(true, false, &edits, false),
        BRIM_DETAIL,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn rejects_belt_spiral_with_two_printable_copies_by_layer() {
    rejects(
        "spiral-two-copies",
        copies(true, Some(true), &[]),
        COPY_DETAIL,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn belt_spiral_rejects_active_brim_before_checking_copy_count() {
    rejects(
        "spiral-two-copies-active-brim",
        copies(true, Some(true), &brim_settings()),
        BRIM_DETAIL,
    );
}

#[cfg(target_os = "linux")]
fn rejects(name: &str, input: Vec<u8>, detail: &str) {
    use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::stages};
    use serde_json::Value;
    use std::{fs, path::Path};

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt spiral rejection requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        super::ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(205), "{work:?}");
    let check_diagnostic = |stderr: &[u8]| {
        let stderr = String::from_utf8_lossy(stderr);
        assert!(stderr.lines().any(|line| line == detail), "{work:?}");
        if detail == BRIM_DETAIL {
            assert!(!stderr.lines().any(|line| line == COPY_DETAIL), "{work:?}");
        }
    };
    check_diagnostic(&native.stderr);
    let report = |folder: &Path| {
        assert!(!folder.join("plate_1.gcode").exists(), "{folder:?}");
        let bytes = fs::read(folder.join("result.json")).unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["return_code"], -51, "{folder:?}");
        result_comparison_bytes(&bytes)
    };
    let native_report = report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = super::run_ares(&work);
    assert_eq!(actual.status.code(), native.code, "{work:?}");
    check_diagnostic(&actual.stderr);
    assert_eq!(report(&out), native_report, "{work:?}: validation report");
}
