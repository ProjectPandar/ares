#![cfg(target_os = "linux")]

use std::{collections::BTreeMap, fs, path::Path, process::Command};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const OBJ: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.obj");
const AMF: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.amf");
const STEP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.step");
const STP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.stp");
const AMF_XML: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.amf.xml");
const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.is_file() {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

struct Case<'a> {
    files: &'a [(&'a str, &'a [u8])],
    out_dir: bool,
    args: &'a [&'a str],
}

fn run(bin: &Path, root: &Path, engine: &str, case: Case<'_>) -> Outcome {
    let Case {
        files,
        out_dir,
        args,
    } = case;
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let tmp = work.join("tmp");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    if out_dir {
        fs::create_dir(cwd.join("out")).unwrap();
    }
    for (name, bytes) in files {
        fs::write(cwd.join(name), bytes).unwrap();
    }
    let before = snapshot(&cwd);
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(args),
    );
    let after = snapshot(&cwd);
    let files = after
        .into_iter()
        .filter(|(name, bytes)| before.get(name) != Some(bytes))
        .collect();
    let stderr = String::from_utf8(result.stderr)
        .unwrap()
        .replace(&cwd.to_string_lossy().into_owned(), "<CWD>")
        .into_bytes();
    Outcome {
        code: result.status.code(),
        stdout: result.stdout,
        stderr,
        files,
    }
}

fn pair(
    runner: &OrcaRunner,
    name: &str,
    files: &[(&str, &[u8])],
    args: &[&str],
    out_dir: bool,
) -> (Outcome, Outcome) {
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-export-settings-variant-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let case = Case {
        files,
        out_dir,
        args,
    };
    let native = run(runner.bin(), root.path(), "native", Case { ..case });
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        case,
    );
    (native, ares)
}

fn normalized_file(name: &str, bytes: &[u8]) -> Vec<u8> {
    if name.ends_with("result.json") {
        result_comparison_bytes(bytes).to_vec()
    } else {
        bytes.to_vec()
    }
}

fn assert_same_files(native: &Outcome, ares: &Outcome) {
    assert_eq!(ares.code, native.code);
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    let native_names: Vec<_> = native.files.keys().collect();
    let ares_names: Vec<_> = ares.files.keys().collect();
    assert_eq!(ares_names, native_names);
    for (name, bytes) in &native.files {
        assert_eq!(
            normalized_file(name, &ares.files[name]),
            normalized_file(name, bytes),
            "{name}"
        );
    }
}

#[test]
fn plain_3mf_export_settings_materializes_compatible_printers() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = pair(
        &runner,
        "plain",
        &[("plain.3mf", PLAIN)],
        &["--export-settings", "settings.json", "plain.3mf"],
        false,
    );
    assert_eq!(native.code, Some(0));
    assert_same_files(&native, &ares);
    let settings: serde_json::Value = serde_json::from_slice(&ares.files["settings.json"]).unwrap();
    assert_eq!(settings["print_compatible_printers"], serde_json::json!([]));
}

#[test]
fn export_settings_missing_directory_logs_and_succeeds() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = pair(
        &runner,
        "missing",
        &[("plain.3mf", PLAIN)],
        &["--export-settings", "missing/settings.json", "plain.3mf"],
        false,
    );
    assert_eq!(native.code, Some(0));
    assert_same_files(&native, &ares);
    assert_eq!(
        String::from_utf8(ares.files["00000.log"].clone()).unwrap(),
        "save_to_json: failed to save config to missing/settings.json: No such file or directory\n"
    );
}

#[test]
fn export_settings_accepts_obj_amf_and_refuses_step_and_amf_xml_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, bytes, expected) in [
        ("cube.obj", OBJ, 0),
        ("cube.amf", AMF, 0),
        ("cube.step", STEP, 250),
        ("cube.stp", STP, 250),
        ("cube.amf.xml", AMF_XML, 250),
    ] {
        let (native, ares) = pair(
            &runner,
            name,
            &[(name, bytes)],
            &["--export-settings", "settings.json", name],
            false,
        );
        assert_eq!(native.code, Some(expected), "{name}");
        assert_same_files(&native, &ares);
    }
}

fn bbl_x2d_preset_args() -> String {
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    [
        profiles.join("machine/Bambu Lab X2D 0.4 nozzle.json"),
        profiles.join("process/0.20mm Standard @BBL X2D.json"),
    ]
    .iter()
    .map(|path| path.display().to_string())
    .collect::<Vec<_>>()
    .join(";")
}

fn bbl_x2d_filament() -> String {
    crate::runner::repo_root()
        .join("OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json")
        .display()
        .to_string()
}

#[test]
fn x2d_loaded_filament_variant_arrays_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let settings = bbl_x2d_preset_args();
    let filament = bbl_x2d_filament();
    let (native, ares) = pair(
        &runner,
        "x2d-settings",
        &[("project.3mf", TWO_PLATES)],
        &[
            "--export-settings",
            "settings.json",
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "project.3mf",
        ],
        false,
    );
    assert_eq!(native.code, Some(0));
    assert_same_files(&native, &ares);
}

#[test]
fn x2d_loaded_filament_slice_matches_native_whole_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let settings = bbl_x2d_preset_args();
    let filament = bbl_x2d_filament();
    let (native, ares) = pair(
        &runner,
        "x2d-slice",
        &[("plain.3mf", PLAIN)],
        &[
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "--slice",
            "1",
            "--outputdir",
            "out",
            "plain.3mf",
        ],
        true,
    );
    assert_eq!(native.code, Some(0));
    assert_eq!(ares.code, native.code);
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    let native_names: Vec<_> = native
        .files
        .keys()
        .map(String::as_str)
        .filter(|name| *name != "00000.log")
        .collect();
    let ares_names: Vec<_> = ares.files.keys().map(String::as_str).collect();
    assert_eq!(
        ares_names, native_names,
        "file names (only Native 00000.log is allowed to be absent)"
    );
    for name in ["out/plate_1.gcode", "out/result.json"] {
        assert!(native.files.contains_key(name), "{name} missing natively");
        assert!(ares.files.contains_key(name), "{name} missing from ares");
    }
    assert_eq!(
        normalized_file("out/result.json", &ares.files["out/result.json"]),
        normalized_file("out/result.json", &native.files["out/result.json"])
    );
    let normalize = |bytes: &[u8]| {
        String::from_utf8(bytes.to_vec())
            .unwrap()
            .lines()
            .map(|line| {
                if line.starts_with("; generated by ") {
                    "<volatile>"
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        normalize(&ares.files["out/plate_1.gcode"]),
        normalize(&native.files["out/plate_1.gcode"])
    );
}
