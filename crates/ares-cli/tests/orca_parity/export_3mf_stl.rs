use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;

use super::{
    direct_stl_slice::square_stl, export_3mf::archive_members,
    export_3mf_sliced::compare_sliced_archives,
};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes};

#[path = "export_3mf_stl/ascii_terminators.rs"]
mod ascii_terminators;
#[cfg(target_os = "linux")]
#[path = "export_3mf_stl/model_load_status.rs"]
mod model_load_status;
#[path = "export_3mf_stl/nearby_unconnected.rs"]
mod nearby_unconnected;
#[cfg(target_os = "linux")]
#[path = "export_3mf_stl/repeated_corners.rs"]
mod stl_repeated_corners;
#[cfg(target_os = "linux")]
#[path = "export_3mf_stl/shared_vertices.rs"]
mod stl_shared_vertices;

const ARCHIVE: &str = "out.3mf";
const MACHINE: &str = r#"{"name":"Synthetic machine","type":"machine","from":"system","instantiation":"true","before_layer_change_gcode":"G92 E0"}"#;

#[test]
fn cli_top_level_stl_exports_unsliced_with_default_settings() {
    compare_unsliced(&[], 10.0, |_| {});
}

#[test]
fn cli_top_level_stl_exports_unsliced_without_arranging() {
    compare_unsliced(&["--arrange", "0"], 10.0, |members| {
        assert!(
            text_member(members, "3D/3dmodel.model")
                .contains(r#"transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1""#)
        );
    });
}

#[test]
fn cli_top_level_stl_import_preserves_the_closed_cube() {
    compare_imported_cube(&cube_stl(10.0));
}

#[test]
fn cli_top_level_stl_import_removes_the_detached_facet() {
    let mut stl = cube_stl(10.0);
    stl[80..84].copy_from_slice(&13_u32.to_le_bytes());
    stl.extend([0; 12]);
    for coordinate in [
        [60.0_f32, 60.0, 15.0],
        [80.0, 60.0, 15.0],
        [60.0, 80.0, 15.0],
    ]
    .into_iter()
    .flatten()
    {
        stl.extend(coordinate.to_le_bytes());
    }
    stl.extend([0; 2]);
    compare_imported_cube(&stl);
}

#[test]
fn cli_top_level_stl_exports_unsliced_with_forced_arrangement() {
    compare_unsliced(&["--arrange", "1"], 10.0, |members| {
        assert!(
            text_member(members, "3D/3dmodel.model")
                .contains(r#"transform="1 0 0 0 1 0 0 0 1 95 95 0" printable="1""#)
        );
    });
}

#[test]
fn cli_top_level_stl_exports_unsliced_with_partial_settings() {
    compare_unsliced(&["--load-settings", "machine.json"], 10.0, |members| {
        let config: Value =
            serde_json::from_str(text_member(members, "Metadata/project_settings.config")).unwrap();
        assert_eq!(config["before_layer_change_gcode"], "G92 E0");
    });
}

#[test]
fn cli_top_level_stl_converts_units_before_arranging() {
    for (edge, source_unit) in [
        (1.0, Some("source_in_inches")),
        (0.01, Some("source_in_meters")),
        (10.0, None),
    ] {
        compare_unsliced(&["--convert-unit", "--arrange", "1"], edge, |members| {
            let settings = text_member(members, "Metadata/model_settings.config");
            for unit in ["source_in_inches", "source_in_meters"] {
                assert_eq!(settings.contains(unit), source_unit == Some(unit));
            }
        });
    }
}

#[test]
fn cli_top_level_stl_exports_all_sliced_plates() {
    compare_sliced(&["--slice", "0"], 10.0);
}

#[test]
fn cli_top_level_stl_exports_selected_sliced_plate() {
    compare_sliced(&["--slice", "1"], 10.0);
}

#[test]
fn cli_top_level_stl_slices_and_exports_the_converted_model() {
    compare_sliced(&["--convert-unit", "--arrange", "1", "--slice", "0"], 0.01);
}

#[test]
fn cli_top_level_stl_export_writes_native_sidecars() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("direct-stl-sidecars");
    fs::create_dir(&root).unwrap();
    for (label, argv, sliced) in [
        (
            "debug0",
            &[
                "--debug",
                "0",
                "--logfile",
                "run.log",
                "--export-3mf",
                ARCHIVE,
                "model.stl",
            ] as &[&str],
            false,
        ),
        (
            "debug2",
            &[
                "--debug",
                "2",
                "--logfile",
                "run.log",
                "--export-3mf",
                ARCHIVE,
                "model.stl",
            ],
            false,
        ),
        (
            "sliced",
            &[
                "--debug",
                "2",
                "--logfile",
                "run.log",
                "--load-settings",
                "machine.json",
                "--slice",
                "1",
                "--export-3mf",
                ARCHIVE,
                "model.stl",
            ],
            true,
        ),
    ] {
        let native = root.join(format!("native-{label}"));
        let ares = root.join(format!("ares-{label}"));
        for dir in [&native, &ares] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join("model.stl"), cube_stl(10.0)).unwrap();
            fs::write(dir.join("machine.json"), MACHINE).unwrap();
        }
        run_export(runner.bin(), &native, argv);
        run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, argv);
        if sliced {
            compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
        } else {
            assert_eq!(
                archive_members(&native.join(ARCHIVE)),
                archive_members(&ares.join(ARCHIVE))
            );
        }
        assert_eq!(
            fs::read(native.join("stdout.log")).unwrap(),
            fs::read(ares.join("stdout.log")).unwrap()
        );
        assert_eq!(
            fs::read(native.join("stderr.log")).unwrap(),
            fs::read(ares.join("stderr.log")).unwrap()
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(native.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(ares.join("result.json")).unwrap()),
            "result.json differs for {label}"
        );
        let result: Value =
            serde_json::from_slice(&fs::read(native.join("result.json")).unwrap()).unwrap();
        assert_eq!(result["return_code"], 0);
        assert_eq!(result["plate_index"], if sliced { 1 } else { 0 });
        if sliced {
            assert!((result["layer_height"].as_f64().unwrap() - 0.2).abs() < 1e-6);
            assert_eq!(result["wall_loops"], 2);
            assert_eq!(result["sparse_infill_density"], 20.0);
            assert_eq!(result["sliced_plates"].as_array().unwrap().len(), 1);
        } else {
            assert!(result.get("sliced_plates").is_none());
        }
        assert_eq!(native.join("run.log").is_file(), label != "debug0");
        assert_eq!(ares.join("run.log").is_file(), label != "debug0");
        if label != "debug0" {
            let first_record = |dir: &Path| {
                fs::read_to_string(dir.join("run.log"))
                    .unwrap()
                    .split_once('\n')
                    .map_or_else(String::new, |(line, _)| format!("{line}\n"))
            };
            assert_eq!(
                first_record(&native),
                "cli mode, Current OrcaSlicer Version 2.5.0\n"
            );
            assert_eq!(first_record(&ares), first_record(&native));
        }
        for dir in [&native, &ares] {
            assert!(!fs::read_dir(dir).unwrap().any(|entry| {
                entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".gcode")
            }));
        }
    }
}

type Members = [(String, Vec<u8>)];

fn compare_imported_cube(stl: &[u8]) {
    let Some((runner, native, ares)) = prepare_pair(stl) else {
        return;
    };
    let argv = ["--arrange", "0", "--export-3mf", ARCHIVE, "model.stl"];
    run_export(runner.bin(), &native, &argv);
    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    let expected = archive_members(&native.join(ARCHIVE));
    let actual = archive_members(&ares.join(ARCHIVE));
    let object = "3D/Objects/model.stl_1.model";
    let native_mesh = text_member(&expected, object);
    assert_eq!(native_mesh.matches("<vertex ").count(), 8);
    assert_eq!(native_mesh.matches("<triangle ").count(), 12);
    for path in [object, "3D/3dmodel.model"] {
        let expected = text_member(&expected, path).as_bytes();
        let actual = text_member(&actual, path).as_bytes();
        let mismatch = expected.iter().zip(actual).position(|(a, b)| a != b);
        assert!(
            mismatch.is_none() && expected.len() == actual.len(),
            "{path} differs at byte {mismatch:?} ({} != {} bytes) in {}",
            expected.len(),
            actual.len(),
            runner.work_dir().display()
        );
    }
}

fn compare_unsliced(flags: &[&str], edge: f32, witness: impl FnOnce(&Members)) {
    let Some((runner, native, ares)) = prepare_pair(&square_stl([0.0, 0.0], edge, edge)) else {
        return;
    };
    let argv = [flags, &["--export-3mf", ARCHIVE, "model.stl"]].concat();
    run_export(runner.bin(), &native, &argv);
    let expected = archive_members(&native.join(ARCHIVE));
    witness(&expected);
    assert!(!expected.iter().any(|(name, _)| name.ends_with(".gcode")
        || name.ends_with(".gcode.md5")
        || name == "Metadata/plate_1.json"));
    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    let actual = archive_members(&ares.join(ARCHIVE));
    assert!(
        expected
            .iter()
            .map(|(name, _)| name)
            .eq(actual.iter().map(|(name, _)| name))
    );
    for ((name, expected), (_, actual)) in expected.iter().zip(&actual) {
        let mismatch = expected
            .iter()
            .zip(actual)
            .position(|(left, right)| left != right);
        assert!(
            mismatch.is_none() && expected.len() == actual.len(),
            "{name} differs at byte {mismatch:?} ({} != {} bytes) in {}",
            expected.len(),
            actual.len(),
            runner.work_dir().display()
        );
    }
}

fn compare_sliced(flags: &[&str], edge: f32) {
    let Some((runner, native, ares)) = prepare_pair(&square_stl([0.0, 0.0], edge, edge)) else {
        return;
    };
    let argv = [
        &["--load-settings", "machine.json"][..],
        flags,
        &["--export-3mf", ARCHIVE, "model.stl"],
    ]
    .concat();
    run_export(runner.bin(), &native, &argv);
    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
    for dir in [&native, &ares] {
        assert!(!dir.join("plate_1.gcode").exists());
    }
}

fn prepare_pair(stl: &[u8]) -> Option<(OrcaRunner, std::path::PathBuf, std::path::PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let native = runner.work_dir().join("native");
    let ares = runner.work_dir().join("ares");
    for dir in [&native, &ares] {
        fs::create_dir(dir).unwrap();
        fs::write(dir.join("machine.json"), MACHINE).unwrap();
        fs::write(dir.join("model.stl"), stl).unwrap();
    }
    Some((runner, native, ares))
}

fn run_export(bin: &Path, dir: &Path, argv: &[&str]) {
    let output = invoke_export(bin, dir, argv);
    assert!(
        output.status.success(),
        "{} {argv:?}: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn invoke_export(bin: &Path, dir: &Path, argv: &[&str]) -> Output {
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(argv),
    );
    fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
    fs::write(dir.join("stdout.log"), &output.stdout).unwrap();
    output
}

fn cube_stl(edge: f32) -> Vec<u8> {
    let vertices = [
        [0.0, 0.0, 0.0],
        [edge, 0.0, 0.0],
        [edge, edge, 0.0],
        [0.0, edge, 0.0],
        [0.0, 0.0, edge],
        [edge, 0.0, edge],
        [edge, edge, edge],
        [0.0, edge, edge],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend((faces.len() as u32).to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}

fn text_member<'a>(members: &'a Members, path: &str) -> &'a str {
    let (_, bytes) = members.iter().find(|(name, _)| name == path).unwrap();
    std::str::from_utf8(bytes).unwrap()
}
