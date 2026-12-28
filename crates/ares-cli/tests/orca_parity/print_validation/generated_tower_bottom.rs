#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};

const R1: &[u8] = include_bytes!("../../../../../tests/parity/semm-ramming/R1.3mf");
const OUTSIDE_PRINTABLE: &[u8] =
    b"Prime tower is partially outside the printable area, and it cannot be printed.\n\n";
const RESULT_MESSAGE: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";

#[test]
fn rectangle_auto_brim_generated_bottom_rejects_like_native() {
    rejects_like_native(
        "generated-bottom-rectangle",
        &patched(|config| rotated_auto_brim(config, "rectangle", "159.5")),
    );
}

#[test]
fn cone_auto_brim_generated_bottom_rejects_like_native() {
    rejects_like_native(
        "generated-bottom-cone",
        &patched(|config| rotated_auto_brim(config, "cone", "159.5")),
    );
}

#[test]
fn rib_auto_brim_generated_bottom_matches_native() {
    matches_native(
        "generated-bottom-rib",
        &patched(|config| rotated_auto_brim(config, "rib", "159.5")),
    );
}

#[test]
fn cone_auto_brim_lowered_control_matches_native() {
    matches_native(
        "generated-bottom-cone-control",
        &patched(|config| rotated_auto_brim(config, "cone", "150")),
    );
}

fn rotated_auto_brim(config: &mut Value, wall: &str, y: &str) {
    assert_eq!(config["prime_tower_brim_width"], "3");
    assert_eq!(config["wipe_tower_rotation_angle"], "0");
    assert_eq!(config["wipe_tower_x"], json!(["150"]));
    assert_eq!(config["wipe_tower_y"], json!(["150"]));
    config["wipe_tower_wall_type"] = json!(wall);
    config["prime_tower_brim_width"] = json!("-1");
    config["wipe_tower_rotation_angle"] = json!("90");
    config["wipe_tower_x"] = json!(["80"]);
    config["wipe_tower_y"] = json!([y]);
}

fn rejects_like_native(label: &str, input: &[u8]) {
    let (root, native, ares) = run_pair(label, input);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -100, exit...\n",
        "{root:?}"
    );
    assert_eq!(native.stderr, OUTSIDE_PRINTABLE, "{root:?}");
    let native_result_path = root.join("native/cwd/out/result.json");
    let native_result: Value =
        serde_json::from_slice(&fs::read(&native_result_path).unwrap()).unwrap();
    assert_eq!(native_result["return_code"], -100, "{root:?}");
    assert_eq!(native_result["error_string"], RESULT_MESSAGE, "{root:?}");
    let native_gcode = root.join("native/cwd/out/plate_1.gcode");
    assert!(!native_gcode.exists(), "{root:?}");

    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    use crate::native_wall_clock::result_comparison_bytes;
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_result_path).unwrap()),
        "result differs: {root:?}"
    );
    assert!(
        !root.join("ares/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );
}

fn matches_native(label: &str, input: &[u8]) {
    let (root, native, ares) = run_pair(label, input);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    use crate::native_wall_clock::result_comparison_bytes;
    let native_result = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "result differs: {root:?}"
    );
    let native_gcode = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    assert!(!native_gcode.is_empty(), "{root:?}");
    crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn run_pair(label: &str, input: &[u8]) -> (std::path::PathBuf, Output, Output) {
    let runner = crate::runner::OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let path = root.join("input.3mf");
    fs::write(&path, input).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "2",
        "--slice",
        "1",
        "--outputdir",
        "out",
        path.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(
        runner.bin(),
        &root,
        "native",
        crate::runner::application::native_arguments(
            argv.iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        )
        .unwrap()
        .into_iter()
        .map(OsString::from)
        .collect(),
    );
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        argv.clone(),
    );
    (root, native, ares)
}

fn run(bin: &Path, root: &Path, engine: &str, argv: Vec<OsString>) -> Output {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    let tmp = work.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(&argv),
    );
    fs::write(work.join("stdout"), &output.stdout).unwrap();
    fs::write(work.join("stderr"), &output.stderr).unwrap();
    output
}

fn inventory(cwd: &Path) -> Vec<String> {
    fn visit(cwd: &Path, dir: &Path, paths: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path.strip_prefix(cwd).unwrap().to_str().unwrap();
            if entry.file_type().unwrap().is_dir() {
                paths.push(format!("{relative}/"));
                visit(cwd, &path, paths);
            } else {
                paths.push(relative.to_owned());
            }
        }
    }
    let mut paths = Vec::new();
    visit(cwd, cwd, &mut paths);
    paths.sort_unstable();
    paths
}

fn patched(mut change: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(R1)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            change(&mut config);
            bytes = serde_json::to_vec(&config).unwrap();
            changed = true;
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert!(changed);
    output.finish().unwrap().into_inner()
}
