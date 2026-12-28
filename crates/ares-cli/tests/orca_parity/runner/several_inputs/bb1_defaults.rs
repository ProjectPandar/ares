//! Retained system printer/process defaults when a saved BBL 3MF is followed by
//! a second positional input (`OrcaSlicer.cpp:1740,1820-1895,2778,2793,3167-3200`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, native_wall_clock::result_comparison_bytes, orca_job_appdir, runner::repo_root,
};

const H2C: &[u8] = include_bytes!("../../../../../../tests/parity/h2c-startup-hotend.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const MACHINE_REL: &str = "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab H2C 0.4 nozzle.json";
const PROCESS_REL: &str = "OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL H2C.json";
const FILAMENT_REL: &str =
    "OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL H2C.json";

fn patched_h2c(authored_process: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(H2C)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&data).unwrap();
            config["different_settings_to_system"] = json!([authored_process, "", ""]);
            config["wall_loops"] = json!("3");
            config["raft_first_layer_expansion"] = json!("7");
            config["machine_max_jerk_e"] = json!(vec!["9"; 10]);
            config["filament_density"] = json!(["1.99"]);
            data = serde_json::to_vec(&config).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn installed_ares(root: &Path) -> PathBuf {
    let install = root.join("install");
    fs::create_dir_all(install.join("bin")).unwrap();
    symlink(
        repo_root().join("OrcaSlicer/resources"),
        install.join("resources"),
    )
    .unwrap();
    let bin = install.join("bin/ares");
    fs::copy(env!("CARGO_BIN_EXE_ares"), &bin).unwrap();
    bin
}

fn run_side(
    bin: &Path,
    job: &Path,
    cwd: &Path,
    args: &[String],
    inputs: &[PathBuf],
) -> (Option<i32>, String, String) {
    fs::create_dir_all(cwd.join("out")).unwrap();
    let mut command = Command::new(bin);
    command
        .current_dir(cwd)
        .env("ORCA_JOB_APPDIR", job)
        .env("ORCA_250_JOB_APPDIR", job)
        .args(args)
        .args(inputs);
    let output = crate::runner::native_command::output(&mut command);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn config_block_value(gcode: &str, key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
}

fn run_slice_case(
    label: &str,
    authored_process: &str,
    extra: &[String],
    expected: &[(&str, &str)],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("bb1-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs_dir = root.join("in");
    fs::create_dir(&inputs_dir).unwrap();
    let saved = inputs_dir.join("s.3mf");
    let stl = inputs_dir.join("a.stl");
    fs::write(&saved, patched_h2c(authored_process)).unwrap();
    fs::write(&stl, STL).unwrap();
    let inputs = vec![saved, stl];
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let ares_bin = installed_ares(&root);
    let mut args = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    args.extend(extra.iter().cloned());

    let native_cwd = root.join("native");
    let ares_cwd = root.join("ares");
    let (native_rc, _, native_err) = run_side(runner.bin(), &job, &native_cwd, &args, &inputs);
    let (ares_rc, _, ares_err) = run_side(&ares_bin, &job, &ares_cwd, &args, &inputs);
    assert_eq!(
        native_rc,
        Some(0),
        "{label}: Native failed ({native_err}) in {root:?}"
    );
    assert_eq!(
        ares_rc, native_rc,
        "{label}: Ares exit mismatch ({ares_err}) in {root:?}"
    );

    let read_result = |cwd: &Path| -> Value {
        let bytes = fs::read(cwd.join("out/result.json")).unwrap();
        serde_json::from_slice(&result_comparison_bytes(&bytes)).unwrap()
    };
    assert_eq!(
        read_result(&ares_cwd),
        read_result(&native_cwd),
        "{label}: result.json mismatch in {root:?}"
    );

    let native_gcode = fs::read_to_string(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(ares_cwd.join("out/plate_1.gcode")).unwrap();
    for &(key, want) in expected {
        let native_val = config_block_value(&native_gcode, key);
        let ares_val = config_block_value(&ares_gcode, key);
        assert_eq!(
            native_val.as_deref(),
            Some(want),
            "{label}: Native {key} unexpected in {root:?}"
        );
        assert_eq!(
            ares_val, native_val,
            "{label}: Ares {key} diverged from Native in {root:?}"
        );
    }
}

fn run_export_settings_case(
    label: &str,
    authored_process: &str,
    extra: &[String],
    expected: &[(&str, Value)],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("bb1-es-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs_dir = root.join("in");
    fs::create_dir(&inputs_dir).unwrap();
    let saved = inputs_dir.join("s.3mf");
    let stl = inputs_dir.join("a.stl");
    fs::write(&saved, patched_h2c(authored_process)).unwrap();
    fs::write(&stl, STL).unwrap();
    let inputs = vec![saved, stl];
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let ares_bin = installed_ares(&root);
    let mut args = vec!["--export-settings".to_owned(), "out/o.json".to_owned()];
    args.extend(extra.iter().cloned());

    let native_cwd = root.join("native");
    let ares_cwd = root.join("ares");
    let (native_rc, _, native_err) = run_side(runner.bin(), &job, &native_cwd, &args, &inputs);
    let (ares_rc, _, ares_err) = run_side(&ares_bin, &job, &ares_cwd, &args, &inputs);
    assert_eq!(
        native_rc,
        Some(0),
        "{label}: Native failed ({native_err}) in {root:?}"
    );
    assert_eq!(
        ares_rc, native_rc,
        "{label}: Ares exit mismatch ({ares_err}) in {root:?}"
    );

    let native_json: Value =
        serde_json::from_slice(&fs::read(native_cwd.join("out/o.json")).unwrap()).unwrap();
    let ares_json: Value =
        serde_json::from_slice(&fs::read(ares_cwd.join("out/o.json")).unwrap()).unwrap();
    for (key, want) in expected {
        assert_eq!(
            native_json.get(*key),
            Some(want),
            "{label}: Native {key} unexpected in {root:?}"
        );
        assert_eq!(
            ares_json.get(*key),
            native_json.get(*key),
            "{label}: Ares {key} diverged from Native in {root:?}"
        );
    }
    assert_eq!(
        ares_json, native_json,
        "{label}: full exported settings mismatch in {root:?}"
    );
}

#[test]
fn slice_followed_bbl_with_load_settings_process_fills_retained_printer() {
    let process = repo_root().join(PROCESS_REL).display().to_string();
    run_slice_case(
        "slice-proc",
        "wall_loops",
        &["--load-settings".to_owned(), process],
        &[
            ("machine_max_jerk_e", "2.5,2.5,2.5,2.5"),
            ("filament_density", "1.99"),
        ],
    );
}

#[test]
fn slice_followed_bbl_with_load_settings_machine_fills_retained_process() {
    let machine = repo_root().join(MACHINE_REL).display().to_string();
    run_slice_case(
        "slice-mach",
        "wall_loops",
        &["--load-settings".to_owned(), machine],
        &[
            ("raft_first_layer_expansion", "2"),
            ("wall_loops", "3"),
            ("filament_density", "1.99"),
        ],
    );
}

#[test]
fn slice_followed_bbl_with_load_filaments_fills_retained_printer_and_process() {
    let filament = repo_root().join(FILAMENT_REL).display().to_string();
    run_slice_case(
        "slice-fila",
        "wall_loops",
        &["--load-filaments".to_owned(), filament],
        &[
            ("machine_max_jerk_e", "2.5,2.5,2.5,2.5"),
            ("raft_first_layer_expansion", "2"),
            ("wall_loops", "3"),
        ],
    );
}

#[test]
fn slice_followed_bbl_with_process_and_filament_fills_retained_printer() {
    let process = repo_root().join(PROCESS_REL).display().to_string();
    let filament = repo_root().join(FILAMENT_REL).display().to_string();
    run_slice_case(
        "slice-proc-fila",
        "wall_loops",
        &[
            "--load-settings".to_owned(),
            process,
            "--load-filaments".to_owned(),
            filament,
        ],
        &[("machine_max_jerk_e", "2.5,2.5,2.5,2.5")],
    );
}

#[test]
fn export_settings_followed_bbl_fills_retained_defaults_without_refreshing_filaments() {
    let machine = repo_root().join(MACHINE_REL).display().to_string();
    let process = repo_root().join(PROCESS_REL).display().to_string();
    let filament = repo_root().join(FILAMENT_REL).display().to_string();
    let jerk = json!(vec!["2.5"; 10]);

    run_export_settings_case(
        "proc",
        "wall_loops",
        &["--load-settings".to_owned(), process.clone()],
        &[
            ("machine_max_jerk_e", jerk.clone()),
            ("filament_density", json!(["1.99"])),
        ],
    );
    run_export_settings_case(
        "uptodate-proc",
        "",
        &[
            "--uptodate".to_owned(),
            "--load-settings".to_owned(),
            process,
        ],
        &[
            ("machine_max_jerk_e", jerk.clone()),
            ("filament_density", json!(["1.99"])),
        ],
    );
    run_export_settings_case(
        "mach",
        "wall_loops",
        &["--load-settings".to_owned(), machine],
        &[
            ("raft_first_layer_expansion", json!("2")),
            ("wall_loops", json!("3")),
            ("filament_density", json!(["1.99"])),
        ],
    );
    run_export_settings_case(
        "fila",
        "wall_loops",
        &["--load-filaments".to_owned(), filament],
        &[
            ("machine_max_jerk_e", jerk),
            ("raft_first_layer_expansion", json!("2")),
            ("wall_loops", json!("3")),
        ],
    );
}
