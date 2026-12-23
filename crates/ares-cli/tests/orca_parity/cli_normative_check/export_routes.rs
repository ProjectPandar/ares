//! Embedded `post_process` admission on CLI export routes
//! (`OrcaSlicer.cpp:1800-1809`, before settings composition and every action).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use super::{CONTROL, project};
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const INPUT: &str = "input.3mf";
const SCRIPT: &str = "echo post-process-store-only";

struct Observed {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<PathBuf, Vec<u8>>,
}

fn run_engine(bin: &Path, cwd: &Path, tmp: &Path, argv: &[&str]) -> Observed {
    fs::create_dir_all(tmp).unwrap();
    let artifacts = cwd.parent().unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(artifacts.join("app"));
    let mut command = Command::new(bin);
    command
        .current_dir(cwd)
        .env("TMPDIR", tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(argv);
    let output = if crate::runner::native_command::is_native(bin) {
        crate::runner::native_command::run(&mut command, &artifacts.join("capture"))
    } else {
        command.output().unwrap()
    };
    let mut files = BTreeMap::new();
    collect_files(cwd, cwd, &mut files);
    Observed {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

fn collect_files(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            collect_files(root, &path, files);
        } else if path != root.join(INPUT) {
            files.insert(
                path.strip_prefix(root).unwrap().to_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
}

fn compare_bytes(native: &[u8], ares: &[u8], path: &Path) {
    let name = path.to_string_lossy();
    if name == "result.json" || name.ends_with("/result.json") {
        assert_eq!(
            result_comparison_bytes(ares),
            result_comparison_bytes(native),
            "result.json at {path:?}"
        );
    } else if name.ends_with(".gcode") {
        compare_ordered_bytes_generator_only(native, ares)
            .unwrap_or_else(|error| panic!("G-code at {path:?}: {error}"));
    } else if name.ends_with(".json") {
        let native: Value = serde_json::from_slice(native).unwrap();
        let ares: Value = serde_json::from_slice(ares).unwrap();
        assert_eq!(ares, native, "JSON at {path:?}");
    } else if !name.ends_with(".3mf") {
        assert_eq!(ares, native, "bytes at {path:?}");
    }
}

fn run_pair(
    case: &str,
    argv: &[&str],
    post_process: &[&str],
    precreate_out: bool,
) -> (Observed, Observed, PathBuf) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native parity environment is required for {case}");
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-postprocess-export-{case}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = project(CONTROL, post_process);
    let mut observed = Vec::new();
    for (engine, bin) in [
        ("native", runner.bin().clone()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares")).to_owned()),
    ] {
        let artifacts = root.join(engine);
        let cwd = artifacts.join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        if precreate_out {
            fs::create_dir_all(cwd.join("out")).unwrap();
        }
        fs::write(cwd.join(INPUT), &input).unwrap();
        let observed_engine = run_engine(&bin, &cwd, &artifacts.join("tmp"), argv);
        for (label, bytes) in [
            ("stdout", &observed_engine.stdout),
            ("stderr", &observed_engine.stderr),
        ] {
            fs::write(artifacts.join(format!("{label}.log")), bytes).unwrap();
        }
        observed.push(observed_engine);
    }
    let native = observed.remove(0);
    let ares = observed.remove(0);
    assert_eq!(ares.code, native.code, "{case}: exit code");
    assert_eq!(ares.stdout, native.stdout, "{case}: stdout");
    assert_eq!(ares.stderr, native.stderr, "{case}: stderr");
    let native_names: Vec<_> = native.files.keys().collect();
    let ares_names: Vec<_> = ares.files.keys().collect();
    assert_eq!(ares_names, native_names, "{case}: output inventory");
    for (name, native_bytes) in &native.files {
        let ares_bytes = ares.files.get(name).unwrap();
        compare_bytes(native_bytes, ares_bytes, name);
    }
    (native, ares, root)
}

fn archive_post_process(file: &Path) -> Value {
    let mut archive = zip::ZipArchive::new(fs::File::open(file).unwrap()).unwrap();
    let settings: Value =
        serde_json::from_reader(archive.by_name("Metadata/project_settings.config").unwrap())
            .unwrap();
    settings["post_process"].clone()
}

fn assert_rejected(observed: &Observed, result: &Path, case: &str) {
    assert_eq!(observed.code, Some(237), "{case}");
    assert_eq!(
        observed.stdout, b"run found error, return -19, exit...\n",
        "{case}"
    );
    assert!(observed.stderr.is_empty(), "{case}");
    let document: Value = serde_json::from_slice(&fs::read(result).unwrap()).unwrap();
    assert_eq!(document["return_code"], -19, "{case}");
    assert_eq!(
        document["error_string"], "post_process is not supported under CLI.",
        "{case}"
    );
    assert_eq!(document["plate_index"], 0, "{case}");
}

#[test]
fn sliced_export_embedded_post_process_matches_native() {
    let default = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--export-3mf",
        "exported.3mf",
        INPUT,
    ];
    let nc0 = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--export-3mf",
        "exported.3mf",
        "--normative-check=0",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("sliced-default", &default, &[SCRIPT], true);
    assert_rejected(
        &native,
        &root.join("native/cwd/out/result.json"),
        "sliced-default",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("out/result.json")]
    );

    let (native, _ares, root) = run_pair("sliced-nc0", &nc0, &[SCRIPT], true);
    assert_eq!(native.code, Some(0));
    assert!(native.files.contains_key(Path::new("out/exported.3mf")));
    assert!(native.files.contains_key(Path::new("out/plate_1.gcode")));
    for engine in ["native", "ares"] {
        assert_eq!(
            archive_post_process(&root.join(engine).join("cwd/out/exported.3mf")),
            json!([SCRIPT])
        );
    }
    crate::case_support::export_3mf_sliced::compare_sliced_archives(
        &root.join("native/cwd/out/exported.3mf"),
        &root.join("ares/cwd/out/exported.3mf"),
    );
}

#[test]
fn unsliced_export_embedded_post_process_matches_native() {
    let default = ["--debug", "0", "--export-3mf", "exported.3mf", INPUT];
    let nc0 = [
        "--debug",
        "0",
        "--export-3mf",
        "exported.3mf",
        "--normative-check=0",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("unsliced-default", &default, &[SCRIPT], false);
    assert_rejected(
        &native,
        &root.join("native/cwd/result.json"),
        "unsliced-default",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("result.json")]
    );

    let (native, _ares, root) = run_pair("unsliced-nc0", &nc0, &[SCRIPT], false);
    assert_eq!(native.code, Some(0));
    assert!(native.files.contains_key(Path::new("exported.3mf")));
    for engine in ["native", "ares"] {
        assert_eq!(
            archive_post_process(&root.join(engine).join("cwd/exported.3mf")),
            json!([SCRIPT])
        );
    }
    let native_path = root.join("native/cwd/exported.3mf");
    let ares_path = root.join("ares/cwd/exported.3mf");
    crate::case_support::export_3mf::compare_archive_members(
        &crate::case_support::export_3mf::archive_members(&native_path),
        &crate::case_support::export_3mf::archive_members(&ares_path),
        &ares_path,
    );
}

#[test]
fn settings_export_embedded_post_process_matches_native() {
    let default = ["--debug", "0", "--export-settings", "settings.json", INPUT];
    let nc0 = [
        "--debug",
        "0",
        "--export-settings",
        "settings.json",
        "--normative-check=0",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("settings-default", &default, &[SCRIPT], false);
    assert_rejected(
        &native,
        &root.join("native/cwd/result.json"),
        "settings-default",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("result.json")]
    );

    let (native, _ares, _root) = run_pair("settings-nc0", &nc0, &[SCRIPT], false);
    assert_eq!(native.code, Some(0));
    let settings: Value =
        serde_json::from_slice(&native.files[Path::new("settings.json")]).unwrap();
    assert_eq!(settings["post_process"], json!([SCRIPT]));
}

#[test]
fn stl_export_embedded_post_process_matches_native() {
    let default = ["--debug", "0", "--outputdir", "out", "--export-stl", INPUT];
    let nc0 = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-stl",
        "--normative-check=0",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("stl-default", &default, &[SCRIPT], true);
    assert_rejected(
        &native,
        &root.join("native/cwd/out/result.json"),
        "stl-default",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("out/result.json")]
    );

    let (native, _ares, _root) = run_pair("stl-nc0", &nc0, &[SCRIPT], true);
    assert_eq!(native.code, Some(0));
    assert!(native.files.keys().any(|path| path.starts_with("out/stl")));
}

#[test]
fn export_precedence_keeps_embedded_post_process_rejection() {
    let sliced = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--export-3mf",
        "missing/exported.3mf",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("precedence-sliced", &sliced, &[SCRIPT], true);
    assert_rejected(
        &native,
        &root.join("native/cwd/out/result.json"),
        "precedence-sliced",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("out/result.json")]
    );

    let unsliced = [
        "--debug",
        "0",
        "--export-3mf",
        "missing/exported.3mf",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("precedence-unsliced", &unsliced, &[SCRIPT], false);
    assert_rejected(
        &native,
        &root.join("native/cwd/result.json"),
        "precedence-unsliced",
    );
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("result.json")]
    );

    let settings = [
        "--debug",
        "0",
        "--export-settings",
        "missing/settings.json",
        INPUT,
    ];
    let (native, _ares, root) = run_pair("precedence-settings", &settings, &[SCRIPT], false);
    assert_rejected(
        &native,
        &root.join("native/cwd/result.json"),
        "precedence-settings",
    );

    let stl = [
        "--debug",
        "0",
        "--outputdir",
        "missing/out",
        "--export-stl",
        INPUT,
    ];
    let (native, _ares, _root) = run_pair("precedence-stl", &stl, &[SCRIPT], false);
    assert_eq!(native.code, Some(237));
    assert_eq!(native.stdout, b"run found error, return -19, exit...\n");
    assert!(native.stderr.is_empty());
    assert!(native.files.is_empty());
}
