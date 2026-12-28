#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const CUBE10: &[u8] =
    include_bytes!("../../../../tests/parity/cli-explicit-machine-limits/cube10.stl");
const BBL1: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-jerk-tail-precision/stock-control.3mf");
const BBL2: &[u8] = include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");
const OVERHANG: &[u8] = include_bytes!("../../../../tests/parity/overhang.stl");
const PLAIN_ORIGIN: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/plain_origin.3mf");
const PLAIN_OFFSET: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/plain_offset.3mf");
const SAVED_ORIGIN: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/saved_origin.3mf");
const SAVED_OFFSET: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/saved_offset.3mf");
const AMF_ORIGIN: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/cube_origin.amf");
const AMF_OFFSET: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-mesh-cube-extended/cube_offset.amf");

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    result: Option<Vec<u8>>,
    files: BTreeMap<String, Vec<u8>>,
}

fn collect_files(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, files);
            continue;
        }
        let relative = path.strip_prefix(root).unwrap().to_string_lossy();
        if relative == "result.json" || relative.ends_with(".log") {
            continue;
        }
        files.insert(relative.into_owned(), fs::read(&path).unwrap());
    }
}

fn run(bin: &Path, root: &Path, engine: &str, args: &[OsString]) -> Outcome {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let tmp = work.join("tmp");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(args)
        .output()
        .unwrap();
    let result = fs::read(cwd.join("result.json"))
        .ok()
        .map(|bytes| result_comparison_bytes(&bytes).to_vec());
    let stderr = String::from_utf8(output.stderr)
        .unwrap()
        .replace(&cwd.to_string_lossy().into_owned(), "<CWD>")
        .replace(&root.to_string_lossy().into_owned(), "<ROOT>")
        .into_bytes();
    let mut files = BTreeMap::new();
    collect_files(&cwd, &cwd, &mut files);
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr,
        result,
        files,
    }
}

fn compare(
    runner: &OrcaRunner,
    name: &str,
    input: (&str, &[u8]),
    extra: &[String],
) -> (Outcome, Outcome) {
    compare_with_prefix(runner, name, input, extra, true)
}

fn compare_full(
    runner: &OrcaRunner,
    name: &str,
    input: (&str, &[u8]),
    args: &[String],
) -> (Outcome, Outcome) {
    compare_with_prefix(runner, name, input, args, false)
}

fn compare_with_prefix(
    runner: &OrcaRunner,
    name: &str,
    input: (&str, &[u8]),
    extra: &[String],
    prepend_inspect: bool,
) -> (Outcome, Outcome) {
    let root = tempfile::Builder::new()
        .prefix(&format!("inspect-mesh-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let input_path: PathBuf = root.path().join(input.0);
    fs::write(&input_path, input.1).unwrap();
    let mut args: Vec<OsString> = Vec::new();
    if prepend_inspect {
        args.push("--inspect-mesh".into());
    }
    args.extend(extra.iter().map(OsString::from));
    args.push(input_path.into());
    let native = run(runner.bin(), root.path(), "native", &args);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &args,
    );
    (native, ares)
}

fn assert_same(native: &Outcome, ares: &Outcome) {
    assert_same_for(native, ares, "inspect");
}

fn assert_same_for(native: &Outcome, ares: &Outcome, name: &str) {
    assert_eq!(ares.code, native.code, "{name}");
    assert_eq!(
        String::from_utf8_lossy(&ares.stdout),
        String::from_utf8_lossy(&native.stdout),
        "{name} stdout"
    );
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr),
        String::from_utf8_lossy(&native.stderr),
        "{name} stderr"
    );
    assert_eq!(ares.result, native.result, "{name} result");
    assert_eq!(ares.files, native.files, "{name} files");
}

#[test]
fn inspect_mesh_cube_plane_order_and_zero_signs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = compare(&runner, "cube", ("cube10.stl", CUBE10), &[]);
    assert_eq!(native.code, Some(0));
    assert_same(&native, &ares);
}

#[test]
fn inspect_mesh_saved_projects_with_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let cases = [
        (
            "bbl1",
            ("project.3mf", BBL1),
            profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
            profiles.join("process/0.20mm Standard @BBL X1C.json"),
            profiles.join("filament/Bambu PLA Basic @BBL X1C.json"),
        ),
        (
            "bbl2",
            ("project.3mf", BBL2),
            profiles.join("machine/Bambu Lab X2D 0.4 nozzle.json"),
            profiles.join("process/0.20mm Standard @BBL X2D.json"),
            profiles.join("filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json"),
        ),
    ];
    for (name, input, machine, process, filament) in cases {
        let extra = vec![
            "--load-settings".to_owned(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".to_owned(),
            filament.display().to_string(),
        ];
        let (native, ares) = compare(&runner, name, input, &extra);
        assert_eq!(native.code, Some(0), "{name}");
        assert_same(&native, &ares);
    }
}

const EXTENDED_FLAGS: [(&str, &[&str]); 8] = [
    ("inspect", &["--inspect-mesh"]),
    ("scale", &["--scale", "1.5", "--inspect-mesh"]),
    ("rotate-x", &["--rotate-x", "30", "--inspect-mesh"]),
    ("repair", &["--repair", "--inspect-mesh"]),
    ("convert-unit", &["--convert-unit", "--inspect-mesh"]),
    ("orient", &["--orient", "1", "--inspect-mesh"]),
    ("ground-info", &["--ground-largest-face", "--info"]),
    ("ground-export", &["--ground-largest-face", "--export-stl"]),
];

type FormatFiles = (&'static str, [(&'static str, &'static [u8]); 2]);

#[test]
fn inspect_mesh_cube_plain_saved_and_amf_positions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let formats: [FormatFiles; 3] = [
        (
            "plain",
            [
                ("plain_origin.3mf", PLAIN_ORIGIN),
                ("plain_offset.3mf", PLAIN_OFFSET),
            ],
        ),
        (
            "saved",
            [
                ("saved_origin.3mf", SAVED_ORIGIN),
                ("saved_offset.3mf", SAVED_OFFSET),
            ],
        ),
        (
            "amf",
            [
                ("cube_origin.amf", AMF_ORIGIN),
                ("cube_offset.amf", AMF_OFFSET),
            ],
        ),
    ];
    for (format, files) in formats {
        for (filename, bytes) in files {
            for (label, flags) in EXTENDED_FLAGS {
                let extra: Vec<String> = flags.iter().map(|flag| (*flag).to_owned()).collect();
                let name = format!("{format}-{}-{label}", filename.split('.').next().unwrap());
                let (native, ares) = compare_full(&runner, &name, (filename, bytes), &extra);
                assert_eq!(native.code, Some(0), "{name}");
                assert_same_for(&native, &ares, &name);
            }
        }
    }
}

#[test]
fn inspect_mesh_overhang_rotate_x_number_format_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = compare_full(
        &runner,
        "overhang-rotate-x",
        ("overhang.stl", OVERHANG),
        &[
            "--inspect-mesh".to_owned(),
            "--rotate-x".to_owned(),
            "30".to_owned(),
        ],
    );
    assert_eq!(native.code, Some(0));
    assert_same_for(&native, &ares, "overhang-rotate-x");
}
