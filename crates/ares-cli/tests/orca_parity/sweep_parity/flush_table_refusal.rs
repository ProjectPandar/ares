use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::{compare_slice, normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn flush_table_float_cast_rounding_matches_native() {
    let raw1 = "607.1428482151825";
    let raw2 = "607.1428571428572";
    let matrix: Vec<Value> = (0..18)
        .map(|index| {
            let row = (index % 9) / 3;
            let column = index % 3;
            let value = if row == column {
                "0"
            } else if index < 9 && matches!((row, column), (0, 1) | (1, 0)) {
                raw1
            } else {
                raw2
            };
            Value::String(value.to_owned())
        })
        .collect();
    let project = patched_project(
        "filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf",
        &[
            ("flush_volumes_matrix", Value::Array(matrix)),
            ("flush_multiplier", json!(["0.7", "1"])),
        ],
    );
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("flush-table-rounding-");
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv: Vec<OsString> = [
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input.into_os_string(),
    ]
    .into_iter()
    .collect();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn flush_table_one_value_type1_tower_matches_native() {
    let project = patched_project(
        "sweep-parity/a1-timelapse-toolchange.3mf",
        &[("flush_volumes_matrix", json!(["0"]))],
    );
    compare_case("flush-one-type1", &project, &["--slice", "0"], Some(156));
}

#[test]
fn flush_table_empty_type1_tower_matches_native() {
    let project = patched_project(
        "sweep-parity/a1-timelapse-toolchange.3mf",
        &[("flush_volumes_matrix", json!([]))],
    );
    compare_case("flush-empty-type1", &project, &["--slice", "0"], Some(156));
}

#[test]
fn flush_table_one_and_short_type2_tower_match_native() {
    for (label, matrix) in [
        ("flush-one-type2", json!(["0"])),
        ("flush-short-type2", json!(["0", "100", "200"])),
    ] {
        let project = patched_project(
            "timelapse-type2-tower-keepout/mytoolchanger-away.3mf",
            &[("flush_volumes_matrix", matrix)],
        );
        compare_case(label, &project, &["--slice", "0"], Some(156));
    }
}

#[test]
fn flush_table_empty_support_interface_matches_native() {
    let project = patched_project(
        "bbl-type1-tower/support-caps-change-filament-next-extruder.3mf",
        &[("flush_volumes_matrix", json!([]))],
    );
    compare_case(
        "flush-empty-support-interface",
        &project,
        &["--slice", "0"],
        Some(156),
    );
}

#[test]
fn non_bambu_custom_template_failure_precedes_flush_matrix_refusal() {
    for (label, fixture) in [
        (
            "flush-template-neutral-nearest",
            "saved-precise-seam-volumes/neutral-nearest.3mf",
        ),
        (
            "flush-template-blocked",
            "belt-placement/two-part-precise-blocked.3mf",
        ),
    ] {
        for (suffix, key) in [
            ("layer-change", "layer_change_gcode"),
            ("machine-start", "machine_start_gcode"),
            ("change-filament", "change_filament_gcode"),
        ] {
            let project = patched_project(
                fixture,
                &[
                    ("flush_volumes_matrix", json!(["0", "100"])),
                    (key, json!("{nonexistent_name}")),
                ],
            );
            compare_case(
                &format!("{label}-{suffix}"),
                &project,
                &["--slice", "0"],
                None,
            );
        }
    }
}

#[test]
fn non_bambu_flush_matrix_refusal_precedes_machine_end_template_failure() {
    let project = patched_project(
        "saved-precise-seam-volumes/neutral-nearest.3mf",
        &[
            ("flush_volumes_matrix", json!(["0", "100"])),
            ("machine_end_gcode", json!("{nonexistent_name}")),
        ],
    );
    compare_case(
        "flush-template-machine-end",
        &project,
        &["--slice", "0"],
        Some(156),
    );
}

#[test]
fn slice_all_repetitions_validates_config_before_refusal() {
    for (label, fixture) in [
        (
            "repetitions-config-firmware-wipe",
            "cli-upward-invalid-values/firmware-wipe.3mf",
        ),
        (
            "repetitions-config-h2c-dual",
            "h2c-stock-nozzles/04-06-dual.3mf",
        ),
    ] {
        let project = fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
        compare_case(
            label,
            &project,
            &["--slice", "0", "--repetitions", "2"],
            Some(238),
        );
    }
}

fn patched_project(fixture: &str, changes: &[(&str, Value)]) -> Vec<u8> {
    let source = fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut output);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let compression = entry.compression();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "Metadata/project_settings.config" {
                bytes = patch_config(&bytes, changes);
            }
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default().compression_method(compression),
                )
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    output.into_inner()
}

fn patch_config(bytes: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut config: Value = serde_json::from_slice(bytes).unwrap();
    for (key, value) in changes {
        config[*key] = value.clone();
    }
    serde_json::to_vec(&config).unwrap()
}

fn compare_case(label: &str, project: &[u8], args: &[&str], expected: Option<i32>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("flush-table-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv: Vec<OsString> = args
        .iter()
        .map(OsString::from)
        .chain([
            OsString::from("--outputdir"),
            OsString::from("out"),
            input.into_os_string(),
        ])
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    if let Some(code) = expected {
        assert_eq!(native.status.code(), Some(code), "{root:?}");
    } else {
        assert!(!native.status.success(), "{root:?}");
    }
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_out = native_cwd.join("out");
    let ares_out = ares_cwd.join("out");
    assert_eq!(inventory(&ares_out), inventory(&native_out), "{root:?}");
    let native_report = native_out.join("result.json");
    let ares_report = ares_out.join("result.json");
    assert_eq!(ares_report.exists(), native_report.exists(), "{root:?}");
    if native_report.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_report).unwrap()),
            result_comparison_bytes(&fs::read(&native_report).unwrap()),
            "complete report differs at {root:?}"
        );
    }
    let native_gcode = native_out.join("plate_1.gcode");
    let ares_gcode = ares_out.join("plate_1.gcode");
    assert_eq!(ares_gcode.exists(), native_gcode.exists(), "{root:?}");
    if native_gcode.exists() {
        assert_eq!(
            normal_gcode(&ares_gcode),
            normal_gcode(&native_gcode),
            "complete G-code differs at {root:?}"
        );
    }
}
