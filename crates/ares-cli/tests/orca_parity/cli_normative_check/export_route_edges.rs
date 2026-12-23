//! CLI export route edge cases around first-input configuration loading.
//! Native reads `3MF` configuration only for the first input
//! (`OrcaSlicer.cpp:1742-1766`) and only checks embedded `post_process` for
//! Bambu/Orca-family archives.

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use super::{CONTROL, project};
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const INPUT: &str = "input.3mf";
const STL: &str = "model.stl";
const SCRIPT: &str = "echo post-process-store-only";

struct Observed {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<PathBuf, Vec<u8>>,
}

fn rewrite_zip(input: &[u8], edit: impl Fn(&str, &[u8]) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let bytes = edit(&name, &bytes).unwrap_or(bytes);
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn non_bbl_with_script() -> Vec<u8> {
    rewrite_zip(&project(CONTROL, &[SCRIPT]), |name, bytes| {
        (name == "3D/3dmodel.model").then(|| {
            String::from_utf8(bytes.to_vec())
                .unwrap()
                .replace("BambuStudio-02.06.00.51", "Cura-5.0.0")
                .replace(" <metadata name=\"OrcaSlicer\">2.4.2</metadata>\n", "")
                .into_bytes()
        })
    })
}

fn damaged_with_script() -> Vec<u8> {
    rewrite_zip(&project(CONTROL, &[SCRIPT]), |name, _bytes| {
        (name == "3D/3dmodel.model").then(|| b"<model><broken".to_vec())
    })
}

fn signal(bin: &Path, cwd: &Path, tmp: &Path, argv: &[&str]) -> Observed {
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
    gather(cwd, cwd, &mut files);
    Observed {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

fn gather(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            gather(root, &path, files);
        } else if path != root.join(INPUT) && path != root.join(STL) {
            files.insert(
                path.strip_prefix(root).unwrap().to_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
}

fn compare_file(native: &[u8], ares: &[u8], path: &Path) {
    let name = path.to_string_lossy();
    if name == "result.json" || name.ends_with("/result.json") {
        assert_eq!(
            result_comparison_bytes(ares),
            result_comparison_bytes(native),
            "result.json at {path:?}"
        );
    } else if name == "settings.json" {
        let native: Value = serde_json::from_slice(native).unwrap();
        let ares: Value = serde_json::from_slice(ares).unwrap();
        assert_eq!(ares["post_process"], native["post_process"], "post_process");
    } else if name.ends_with(".gcode") {
        assert!(
            !native.is_empty() && !ares.is_empty(),
            "G-code missing at {path:?}"
        );
    } else if name.ends_with(".json") {
        let native: Value = serde_json::from_slice(native).unwrap();
        let ares: Value = serde_json::from_slice(ares).unwrap();
        assert_eq!(ares, native, "JSON at {path:?}");
    } else if !name.ends_with(".3mf") {
        assert_eq!(ares, native, "bytes at {path:?}");
    }
}

fn pair(
    case: &str,
    argv: &[&str],
    input: &[u8],
    with_stl: bool,
    precreate_out: bool,
) -> (Observed, Observed, PathBuf) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native parity environment is required for {case}");
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-postprocess-edge-{case}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let stl = with_stl.then(|| fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap());
    let mut full = argv.to_vec();
    if !full.contains(&INPUT) {
        full.push(INPUT);
    }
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
        fs::write(cwd.join(INPUT), input).unwrap();
        if let Some(stl) = &stl {
            fs::write(cwd.join(STL), stl).unwrap();
        }
        let result = signal(&bin, &cwd, &artifacts.join("tmp"), &full);
        for (label, bytes) in [("stdout", &result.stdout), ("stderr", &result.stderr)] {
            fs::write(artifacts.join(format!("{label}.log")), bytes).unwrap();
        }
        observed.push(result);
    }
    let (native, ares) = (observed.remove(0), observed.remove(0));
    assert_eq!(ares.code, native.code, "exit code for {case}");
    assert_eq!(ares.stdout, native.stdout, "stdout for {case}");
    let normalize = |bytes: &[u8], cwd: &Path| {
        String::from_utf8_lossy(bytes)
            .replace(cwd.to_string_lossy().as_ref(), "")
            .into_bytes()
    };
    assert_eq!(
        normalize(&ares.stderr, &root.join("ares/cwd")),
        normalize(&native.stderr, &root.join("native/cwd")),
        "stderr for {case}"
    );
    assert_eq!(
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>(),
        "files for {case}"
    );
    for (path, native_bytes) in &native.files {
        compare_file(native_bytes, &ares.files[path], path);
    }
    (native, ares, root)
}

fn assert_result(result: &Observed, path: &Path, return_code: i32, message: &str) {
    let document: Value = serde_json::from_slice(&result.files[path]).unwrap();
    assert_eq!(document["return_code"], return_code);
    assert_eq!(document["error_string"], message);
}

#[test]
fn later_project_with_script_is_invalid_file_order() {
    let input = project(CONTROL, &[SCRIPT]);
    let message =
        "File list order to the slicer is invalid. Please make sure the 3mf in the first place.";

    let argv = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-stl",
        STL,
        INPUT,
    ];
    let (native, _, _root) = pair("order-stl", &argv, &input, true, true);
    assert_eq!(native.code, Some(252));
    assert_eq!(native.stdout, b"run found error, return -4, exit...\n");
    assert_result(&native, Path::new("out/result.json"), -4, message);
    assert_eq!(
        native.files.keys().collect::<Vec<_>>(),
        vec![&PathBuf::from("out/result.json")]
    );

    let argv = ["--debug", "0", "--export-3mf", "exported.3mf", STL, INPUT];
    let (native, _, _root) = pair("order-3mf-unsliced", &argv, &input, true, false);
    assert_eq!(native.code, Some(252));
    assert_eq!(native.stdout, b"run found error, return -4, exit...\n");
    assert_result(&native, Path::new("result.json"), -4, message);

    let argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--export-3mf",
        "exported.3mf",
        STL,
        INPUT,
    ];
    let (native, _, _root) = pair("order-3mf-sliced", &argv, &input, true, true);
    assert_eq!(native.code, Some(252));
    assert_eq!(native.stdout, b"run found error, return -4, exit...\n");
    assert_result(&native, Path::new("out/result.json"), -4, message);
}

#[test]
fn damaged_project_with_script_read_error_wins() {
    let input = damaged_with_script();
    let message = "The input model file to the slicer can not be parsed.";
    for (case, argv, precreate) in [
        (
            "damaged-3mf-unsliced",
            vec!["--debug", "0", "--export-3mf", "exported.3mf"],
            false,
        ),
        (
            "damaged-3mf-sliced",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "exported.3mf",
            ],
            true,
        ),
        (
            "damaged-stl",
            vec!["--debug", "0", "--outputdir", "out", "--export-stl"],
            true,
        ),
    ] {
        let (native, _, _root) = pair(case, &argv, &input, false, precreate);
        assert_eq!(native.code, Some(250), "{case}");
        assert_eq!(native.stdout, b"run found error, return -6, exit...\n");
        let result = if precreate {
            Path::new("out/result.json")
        } else {
            Path::new("result.json")
        };
        assert_result(&native, result, -6, message);
    }
}

#[test]
fn non_bbl_project_with_post_process_is_accepted() {
    let input = non_bbl_with_script();
    let (native, _, _root) = pair(
        "nonbbl-slice",
        &["--debug", "0", "--slice", "1", "--outputdir", "out"],
        &input,
        false,
        true,
    );
    assert_eq!(native.code, Some(0));
    assert!(native.files.contains_key(Path::new("out/plate_1.gcode")));

    let (native, _, root) = pair(
        "nonbbl-3mf-unsliced",
        &["--debug", "0", "--export-3mf", "exported.3mf"],
        &input,
        false,
        false,
    );
    assert_eq!(native.code, Some(0));
    let native_path = root.join("native/cwd/exported.3mf");
    let ares_path = root.join("ares/cwd/exported.3mf");
    crate::case_support::export_3mf::compare_archive_members(
        &crate::case_support::export_3mf::archive_members(&native_path),
        &crate::case_support::export_3mf::archive_members(&ares_path),
        &ares_path,
    );

    let (native, _, root) = pair(
        "nonbbl-3mf-sliced",
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-3mf",
            "exported.3mf",
        ],
        &input,
        false,
        true,
    );
    assert_eq!(native.code, Some(0));
    for engine in ["native", "ares"] {
        assert!(
            fs::metadata(root.join(engine).join("cwd/out/exported.3mf"))
                .unwrap()
                .len()
                > 0
        );
    }

    let (native, _, _root) = pair(
        "nonbbl-settings",
        &["--debug", "0", "--export-settings", "settings.json"],
        &input,
        false,
        false,
    );
    assert_eq!(native.code, Some(0));
    let settings: Value =
        serde_json::from_slice(&native.files[Path::new("settings.json")]).unwrap();
    assert_eq!(settings["post_process"], serde_json::json!([SCRIPT]));

    let (native, _, _root) = pair(
        "nonbbl-stl",
        &["--debug", "0", "--outputdir", "out", "--export-stl"],
        &input,
        false,
        true,
    );
    assert_eq!(native.code, Some(0));
    assert!(native.files.keys().any(|path| path.starts_with("out/stl")));
}
