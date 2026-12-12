use serde_json::json;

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

#[test]
fn belt_spiral_with_second_unused_slot_matches_native() {
    super::compare_project(
        "belt-spiral-two-configured-slots",
        with_slots(&copies(true, None, &[]), 2),
    );
}

#[test]
fn belt_spiral_with_two_unused_slots_matches_native() {
    super::compare_project(
        "belt-spiral-three-configured-slots",
        with_slots(&copies(true, None, &[]), 3),
    );
}

fn with_slots(input: &[u8], slots: usize) -> Vec<u8> {
    super::rewrite_project(input, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        super::multi_filament::configure_filaments(&mut config, slots);
        serde_json::to_vec(&config).unwrap()
    })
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
