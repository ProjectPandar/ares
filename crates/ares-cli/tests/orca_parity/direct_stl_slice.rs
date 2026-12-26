#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::Value;

use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

#[path = "direct_stl_slice/amf_import.rs"]
mod amf_import;
#[path = "direct_stl_slice/cli_repair_non_stl.rs"]
mod cli_repair_non_stl;
#[path = "direct_stl_slice/drc_import.rs"]
mod drc_import;
#[path = "direct_stl_slice/empty_first_slice_raft.rs"]
mod empty_first_slice_raft;
#[path = "direct_stl_slice/empty_layer_series_thin_raft.rs"]
mod empty_layer_series_thin_raft;
#[path = "direct_stl_slice/empty_print.rs"]
mod empty_print;
#[path = "direct_stl_slice/machine_preheating.rs"]
mod machine_preheating;
#[path = "direct_stl_slice/merged_plates.rs"]
mod merged_plates;
#[path = "direct_stl_slice/obj.rs"]
mod obj;
#[path = "direct_stl_slice/obj_import.rs"]
mod obj_import;
#[path = "direct_stl_slice/obj_placement.rs"]
mod obj_placement;
#[path = "direct_stl_slice/obj_selection.rs"]
mod obj_selection;
#[path = "direct_stl_slice/ordered_archives.rs"]
mod ordered_archives;
#[path = "direct_stl_slice/ordered_meshes.rs"]
mod ordered_meshes;
#[path = "direct_stl_slice/organic_first_layer_area.rs"]
mod organic_first_layer_area;
#[path = "direct_stl_slice/positional.rs"]
mod positional;
#[path = "direct_stl_slice/positional_saved.rs"]
mod positional_saved;
#[path = "direct_stl_slice/preset_overlay.rs"]
mod preset_overlay;
#[path = "direct_stl_slice/progress_pipe.rs"]
mod progress_pipe;
#[path = "direct_stl_slice/project_progress_pipe.rs"]
mod project_progress_pipe;
#[path = "direct_stl_slice/repeated_load_settings.rs"]
mod repeated_load_settings;
#[path = "direct_stl_slice/repetitions.rs"]
mod repetitions;
#[path = "direct_stl_slice/rotation_advice.rs"]
mod rotation_advice;
#[path = "direct_stl_slice/route_progress_pipe.rs"]
mod route_progress_pipe;
#[path = "direct_stl_slice/slicedata_admission.rs"]
mod slicedata_admission;
#[path = "direct_stl_slice/slicing_log.rs"]
mod slicing_log;
#[path = "direct_stl_slice/stock.rs"]
mod stock;
#[path = "direct_stl_slice/unported_import.rs"]
mod unported_import;
#[path = "direct_stl_slice/validation_log.rs"]
mod validation_log;

const INVALID_PARAMS_EXIT: i32 = 254;

#[test]
fn cli_direct_stl_selects_one_plate() {
    compare_slice("1", 1, None, false);
}

#[test]
fn cli_direct_stl_selects_all_plates() {
    compare_slice("0", 1, None, false);
}

#[test]
fn cli_direct_stl_rejects_negative_slice_selector() {
    compare_slice_with_exit(("-1", None), 1, None, false, INVALID_PARAMS_EXIT);
}

#[test]
fn cli_direct_stl_slices_two_objects_on_selected_plate() {
    compare_slice("1", 2, Some("0"), false);
}

#[test]
fn cli_direct_stl_slices_two_objects_in_all_plates_mode() {
    compare_slice("0", 2, Some("0"), false);
}

#[test]
fn cli_direct_stl_missing_input_leaves_only_report() {
    compare_slice("1", 1, None, true);
}

pub(super) fn compare_slice(selection: &str, count: usize, arrange: Option<&str>, missing: bool) {
    let expected_exit = if missing { 253 } else { 0 };
    compare_slice_with_exit((selection, None), count, arrange, missing, expected_exit);
}

fn compare_slice_with_exit(
    (selection, repetitions): (&str, Option<&str>),
    count: usize,
    arrange: Option<&str>,
    missing: bool,
    expected_exit: i32,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-slice-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    let inputs = (0..count)
        .map(|i| {
            let input = root.join(format!("block-{i}.stl"));
            if !missing {
                fs::write(&input, block_stl(108.0 + 24.0 * i as f32)).unwrap();
            }
            input
        })
        .collect::<Vec<_>>();
    let run = |bin: &Path, name: &str| {
        let cwd = root.join(name);
        let dir = cwd.join("out");
        fs::create_dir_all(&dir).unwrap();
        let temp = cwd.join("tmp");
        fs::create_dir(&temp).unwrap();
        let mut command = Command::new(bin);
        command
            .env("TMPDIR", temp)
            .current_dir(&cwd)
            .args(["--slice", selection, "--outputdir", "out"])
            .args(["--load-settings", &settings, "--load-filaments", &filaments]);
        if let Some(arrange) = arrange {
            command.args(["--arrange", arrange]);
        }
        if let Some(repetitions) = repetitions {
            command.args(["--repetitions", repetitions]);
        }
        command.args(&inputs);
        let output = if crate::runner::native_command::is_native(bin) {
            crate::runner::native_command::run(&mut command, &cwd.with_extension("capture"))
        } else {
            command.output().unwrap()
        };
        fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        (dir, output)
    };
    let (native_dir, native) = run(runner.bin(), "native");
    let expected_files = if expected_exit == 0 {
        &["plate_1.gcode", "result.json"][..]
    } else {
        &["result.json"][..]
    };
    assert_eq!(native.status.code(), Some(expected_exit), "{root:?}");
    assert_eq!(inventory(&native_dir), expected_files, "{root:?}");
    let (ares_dir, ares) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert!(ares.stderr == native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_dir), expected_files, "{root:?}");
    if expected_exit == INVALID_PARAMS_EXIT {
        let mut ares = read_report(&ares_dir);
        let mut native = read_report(&native_dir);
        let ares = ares.as_object_mut().unwrap();
        let native = native.as_object_mut().unwrap();
        // OrcaSlicer.cpp:258-259 leaves both timings uninitialized on this exit.
        for field in ["prepare_time", "export_time"] {
            assert_eq!(
                ares.remove(field).and_then(|value| value.as_u64()),
                Some(0),
                "{field}: {root:?}"
            );
            let _ = native.remove(field);
        }
        assert_eq!(ares, native, "{root:?}");
    } else {
        assert_eq!(
            normalized_report(&ares_dir),
            normalized_report(&native_dir),
            "{root:?}"
        );
    }
    if expected_exit == 0 {
        assert!(
            normalized_gcode(&ares_dir.join("plate_1.gcode"))
                == normalized_gcode(&native_dir.join("plate_1.gcode")),
            "G-code differs at {root:?}"
        );
    }
}

pub(super) fn inventory(dir: &Path) -> Vec<String> {
    let mut files = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    files.sort_unstable();
    files
}

pub(super) fn normalized_gcode(path: &Path) -> Vec<u8> {
    fs::read(path)
        .unwrap()
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"; generated by "))
        .flatten()
        .copied()
        .collect()
}

fn read_report(dir: &Path) -> Value {
    serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap()
}

pub(super) fn normalized_report(dir: &Path) -> Value {
    report_without_slice_timing(dir)
}

fn report_without_slice_timing(dir: &Path) -> Value {
    let mut result = read_report(dir);
    // OrcaSlicer.cpp:6293–6294 and :8127 compute the wall-clock values serialized at :555–556.
    for field in ["prepare_time", "export_time"] {
        zero_timing(&mut result, field, dir);
    }
    // OrcaSlicer.cpp:7194,7260–7261 computes the elapsed times serialized at :564–565.
    if let Some(plates) = result.get_mut("sliced_plates") {
        for plate in plates.as_array_mut().unwrap() {
            zero_timing(plate, "sliced_time", dir);
            zero_timing(plate, "sliced_time_with_cache", dir);
        }
    }
    result
}

fn zero_timing(object: &mut Value, key: &str, dir: &Path) {
    assert!(object[key].is_u64(), "{key} at {dir:?}");
    object[key] = Value::from(0);
}

pub(super) fn block_stl(x: f32) -> Vec<u8> {
    square_stl([x, 122.0], 10.0, 10.0)
}

pub(super) fn square_stl([x, y]: [f32; 2], edge: f32, height: f32) -> Vec<u8> {
    let vertices = [
        [x, y, 0.0],
        [x + edge, y, 0.0],
        [x + edge, y + edge, 0.0],
        [x, y + edge, 0.0],
        [x, y, height],
        [x + edge, y, height],
        [x + edge, y + edge, height],
        [x, y + edge, height],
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
    bytes.extend(12_u32.to_le_bytes());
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
