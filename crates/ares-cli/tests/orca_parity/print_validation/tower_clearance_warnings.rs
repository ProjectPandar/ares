#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::{Command, Output},
};

use serde_json::json;

const R1: &[u8] = include_bytes!("../../../../../tests/parity/semm-ramming/R1.3mf");
const OBJECT_WARNING: &str =
    "got warnings: Prime tower is too close to others, and collisions may be caused.\n\n";
const ESTIMATED_WRAPPING_WARNING: &str = "got warnings: Prime tower is too close to the clumping detection area. There may be collisions when printing.\n\n";
const ESTIMATED_EXCLUSION_WARNING: &str = "got warnings: Prime tower is too close to an exclusion area. There may be collisions when printing.\n\n";
const EXCLUSION_HARD: &str =
    "Prime tower is too close to an exclusion area, and collisions will be caused.\n\n";
const WRAPPING_HARD: &str =
    "Prime tower is too close to the clumping detection area, and collisions will be caused.\n\n";

#[test]
fn tower_object_proximity_warning_matches_native_log() {
    compare(
        "tower-object-warning",
        &patched(|config| {
            assert_eq!(config["wipe_tower_x"], json!(["150"]));
            assert_eq!(config["wipe_tower_y"], json!(["150"]));
            config["wipe_tower_x"] = json!(["80"]);
            config["wipe_tower_y"] = json!(["120"]);
        }),
        OBJECT_WARNING,
        155,
    );
}

#[test]
fn estimated_wrapping_warning_matches_native_log() {
    compare(
        "tower-estimated-wrap-warning",
        &patched(|config| {
            assert_eq!(config["prime_tower_brim_width"], "3");
            config["prime_tower_brim_width"] = json!("-1");
            config["enable_wrapping_detection"] = json!("1");
            config["wrapping_exclude_area"] =
                json!(["182.5x160", "182.8x160", "182.8x170", "182.5x170"]);
        }),
        ESTIMATED_WRAPPING_WARNING,
        0,
    );
}

#[test]
fn estimated_exclusion_warning_matches_native_log() {
    compare(
        "tower-estimated-exclusion-warning",
        &patched(|config| {
            assert_eq!(config["prime_tower_brim_width"], "3");
            config["prime_tower_brim_width"] = json!("-1");
            config["bed_exclude_area"] =
                json!(["182.5x160", "182.8x160", "182.8x170", "182.5x170"]);
        }),
        ESTIMATED_EXCLUSION_WARNING,
        0,
    );
}

#[test]
fn hard_exclusion_guard_matches_native() {
    compare_error(
        "tower-hard-exclusion",
        &patched(|config| {
            config["bed_exclude_area"] = json!(["160x160", "170x160", "170x170", "160x170"]);
        }),
        EXCLUSION_HARD,
    );
}

#[test]
fn hard_wrapping_guard_matches_native() {
    compare_error(
        "tower-hard-wrapping",
        &patched(|config| {
            config["enable_wrapping_detection"] = json!("1");
            config["wrapping_exclude_area"] = json!(["160x160", "170x160", "170x170", "160x170"]);
        }),
        WRAPPING_HARD,
    );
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

fn compare(label: &str, input: &[u8], warning: &str, expected_code: i32) {
    let (root, native, ares) = run_pair(label, input);
    let native_log = fs::read_to_string(root.join("native/cwd/00000.log")).unwrap();
    assert!(
        native_log.contains(warning),
        "Native warning missing: {root:?}"
    );
    assert_eq!(native.status.code(), Some(expected_code), "{root:?}");
    assert!(native.stderr.is_empty(), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    let ares_log = fs::read_to_string(root.join("ares/cwd/00000.log")).unwrap();
    let suffix = |log: &str| {
        log.find("got warnings:")
            .map(|index| log[index..].to_owned())
            .unwrap_or_default()
    };
    assert_eq!(
        suffix(&ares_log),
        suffix(&native_log),
        "warning and following bytes differ: {root:?}"
    );
    use crate::native_wall_clock::result_comparison_bytes;
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/out/result.json")).unwrap()),
        "result differs: {root:?}"
    );
    let native_gcode = root.join("native/cwd/out/plate_1.gcode");
    let ares_gcode = root.join("ares/cwd/out/plate_1.gcode");
    if expected_code == 0 {
        let native_gcode = fs::read(native_gcode).unwrap();
        let ares_gcode = fs::read(ares_gcode).unwrap();
        crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
    } else {
        assert!(!native_gcode.exists(), "{root:?}");
        assert!(!ares_gcode.exists(), "{root:?}");
    }
}

fn compare_error(label: &str, input: &[u8], message: &str) {
    let (root, native, ares) = run_pair(label, input);
    let native_log = fs::read_to_string(root.join("native/cwd/00000.log")).unwrap();
    let expected_error = format!("got error when validate: {}", message.trim_end());
    assert!(
        native_log.contains(&expected_error),
        "Native error missing: {root:?}"
    );
    assert_eq!(native.status.code(), Some(192), "{root:?}");
    assert_eq!(
        String::from_utf8(native.stdout.clone()).unwrap(),
        "run found error, return -64, exit...\n"
    );
    assert_eq!(String::from_utf8(native.stderr.clone()).unwrap(), message);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    let ares_log = fs::read_to_string(root.join("ares/cwd/00000.log")).unwrap();
    let suffix = |log: &str| {
        log.find("got error when validate:")
            .map(|index| log[index..].to_owned())
            .unwrap_or_default()
    };
    assert_eq!(
        suffix(&ares_log),
        suffix(&native_log),
        "error and following bytes differ: {root:?}"
    );
    assert!(
        !root.join("native/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );
    assert!(
        !root.join("ares/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );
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

fn patched(mut change: impl FnMut(&mut serde_json::Value)) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(R1)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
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
