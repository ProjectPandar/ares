#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use regex::Regex;

use crate::{
    artifacts,
    runner::{OrcaRunner, native_command::Command, repo_root},
};

const SAVED_BAMBU: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const SAVED_NON_BAMBU: &str = "tests/parity/three-mf-geometry-import/prusa-nonempty.3mf";
const MACHINE: &str = "tests/parity/arachne/machine.json";
const PROCESS: &str = "tests/parity/arachne/process.json";
const FILAMENT: &str = "tests/parity/arachne/filament.json";
const GL_LINES: [&str; 3] = [
    "error_code 65550, description: Failed to detect any supported platform",
    "glfwInit return error, Error code: 65550, Error: Failed to detect any supported platform",
    "OpenGL context unavailable; skip thumbnail generating",
];

#[derive(Clone, Copy)]
enum Fixture {
    Bambu,
    NonBambu,
}

impl Fixture {
    fn path(self) -> PathBuf {
        repo_root().join(match self {
            Self::Bambu => SAVED_BAMBU,
            Self::NonBambu => SAVED_NON_BAMBU,
        })
    }
}

struct Case<'a> {
    name: &'a str,
    fixture: Fixture,
    args: Vec<String>,
    system_datadir: bool,
}

fn slice_args() -> Vec<String> {
    vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
}

fn load_settings(flags: &[&str], tail: &[&str]) -> Vec<String> {
    let settings = format!(
        "{};{}",
        repo_root().join(MACHINE).display(),
        repo_root().join(PROCESS).display(),
    );
    let mut args = flags
        .iter()
        .map(|flag| (*flag).to_owned())
        .collect::<Vec<_>>();
    args.extend([
        "--load-settings".to_owned(),
        settings,
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]);
    args.extend(tail.iter().map(|arg| (*arg).to_owned()));
    args
}

fn load_filaments() -> Vec<String> {
    let mut args = slice_args();
    args.extend([
        "--load-filaments".to_owned(),
        repo_root().join(FILAMENT).display().to_string(),
    ]);
    args
}

fn unsliced_export() -> Vec<String> {
    vec![
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--export-3mf".to_owned(),
        "out.3mf".to_owned(),
    ]
}

fn info() -> Vec<String> {
    vec![
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--info".to_owned(),
    ]
}

fn run_side(
    bin: &Path,
    root: &Path,
    side: &str,
    case: &Case<'_>,
    input: &[u8],
) -> (PathBuf, PathBuf, PathBuf, Output) {
    let work = root.join(side);
    let cwd = work.join("cwd");
    let tmp = work.join("tmp");
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(&appdir).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let mut argv = vec![
        "--debug".to_owned(),
        "2".to_owned(),
        "--logfile".to_owned(),
        "logs/x.log".to_owned(),
    ];
    if case.system_datadir {
        fs::create_dir_all(cwd.join("dd/system")).unwrap();
        argv.extend(["--datadir".to_owned(), "dd".to_owned()]);
    }
    argv.extend(case.args.iter().cloned());
    argv.push("input.3mf".to_owned());
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env("LC_ALL", "C")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(&argv)
        .output()
        .unwrap();
    (cwd, work, appdir, output)
}

fn strip_gl_lines(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|line| !GL_LINES.contains(&line.as_str()))
        .collect()
}

fn normalize_log(text: &str, work: &Path, appdir: &Path) -> Vec<String> {
    let mut normalized = text.to_owned();
    for prefix in [
        work.display().to_string(),
        appdir.display().to_string(),
        repo_root().display().to_string(),
    ] {
        normalized = normalized.replace(&prefix, "<PATH>");
    }
    let resources =
        Regex::new(r"(?i)[^\s]*?(?:[\\/]resources[\\/]|[\\/]share[\\/]OrcaSlicer[\\/])").unwrap();
    normalized = resources
        .replace_all(&normalized, "<RESOURCES>/")
        .into_owned();
    let temp = Regex::new(r"(?i)[^\s]*?[\\/]orcaslicer_[0-9]+[^\s]*").unwrap();
    normalized = temp.replace_all(&normalized, "<TEMP>").into_owned();
    let time = Regex::new(
        r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(?:\.\d+)?|\b\d{2}:\d{2}:\d{2}(?:\.\d+)?\b",
    )
    .unwrap();
    normalized = time.replace_all(&normalized, "<TIME>").into_owned();
    let thread = Regex::new(r"\[[^\]]*(?:thread|Thread|tid)[^\]]*\]|\(thread [^)]*\)").unwrap();
    normalized = thread.replace_all(&normalized, "<THREAD>").into_owned();
    let address = Regex::new(r"0x[0-9a-fA-F]+").unwrap();
    normalized = address.replace_all(&normalized, "<ADDR>").into_owned();
    strip_gl_lines(normalized.lines().map(str::to_owned).collect())
}

fn compare(case: &Case<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-project-debug-lines-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = fs::read(case.fixture.path()).unwrap();
    let (native_cwd, native_work, native_app, native) =
        run_side(runner.bin(), &root, "native", case, &input);
    let (ares_cwd, ares_work, ares_app, ares) = run_side(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        case,
        &input,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{} status differs: {root:?}",
        case.name
    );
    let native_log = fs::read_to_string(native_cwd.join("logs/x.log")).unwrap();
    let ares_log = fs::read_to_string(ares_cwd.join("logs/x.log")).unwrap();
    let native_lines = normalize_log(&native_log, &native_work, &native_app);
    let ares_lines = normalize_log(&ares_log, &ares_work, &ares_app);
    assert_eq!(
        ares_lines, native_lines,
        "{} whole log differs: {root:?}\nnative: {:?}\nares: {:?}",
        case.name, native_lines, ares_lines
    );
}

#[test]
fn route_a_saved_bambu_slice_matches_native_log() {
    compare(&Case {
        name: "route-a-saved-bambu",
        fixture: Fixture::Bambu,
        args: slice_args(),
        system_datadir: false,
    });
}

#[test]
fn route_b_saved_non_bambu_slice_matches_native_log() {
    compare(&Case {
        name: "route-b-saved-non-bambu",
        fixture: Fixture::NonBambu,
        args: slice_args(),
        system_datadir: false,
    });
}

#[test]
fn route_c_load_settings_saved_bambu_matches_native_log() {
    compare(&Case {
        name: "route-c-load-settings-saved-bambu",
        fixture: Fixture::Bambu,
        args: load_settings(&[], &[]),
        system_datadir: false,
    });
}

#[test]
fn route_c_load_settings_saved_non_bambu_matches_native_log() {
    compare(&Case {
        name: "route-c-load-settings-saved-non-bambu",
        fixture: Fixture::NonBambu,
        args: load_settings(&[], &[]),
        system_datadir: false,
    });
}

#[test]
fn route_c_load_settings_saved_non_bambu_with_system_datadir_matches_native_log() {
    compare(&Case {
        name: "route-c-load-settings-saved-non-bambu-system-datadir",
        fixture: Fixture::NonBambu,
        args: load_settings(&[], &[]),
        system_datadir: true,
    });
}

#[test]
fn route_d_load_filaments_saved_bambu_matches_native_log() {
    compare(&Case {
        name: "route-d-load-filaments-saved-bambu",
        fixture: Fixture::Bambu,
        args: load_filaments(),
        system_datadir: false,
    });
}

#[test]
fn route_d_load_filaments_saved_non_bambu_matches_native_log() {
    compare(&Case {
        name: "route-d-load-filaments-saved-non-bambu",
        fixture: Fixture::NonBambu,
        args: load_filaments(),
        system_datadir: false,
    });
}

#[test]
fn route_e_unsliced_export_saved_bambu_matches_native_log() {
    compare(&Case {
        name: "route-e-unsliced-export-saved-bambu",
        fixture: Fixture::Bambu,
        args: unsliced_export(),
        system_datadir: false,
    });
}

#[test]
fn route_e_unsliced_export_saved_non_bambu_matches_native_log() {
    compare(&Case {
        name: "route-e-unsliced-export-saved-non-bambu",
        fixture: Fixture::NonBambu,
        args: unsliced_export(),
        system_datadir: false,
    });
}

#[test]
fn route_f_info_saved_bambu_matches_native_log() {
    compare(&Case {
        name: "route-f-info-saved-bambu",
        fixture: Fixture::Bambu,
        args: info(),
        system_datadir: false,
    });
}

#[test]
fn route_f_info_saved_non_bambu_matches_native_log() {
    compare(&Case {
        name: "route-f-info-saved-non-bambu",
        fixture: Fixture::NonBambu,
        args: info(),
        system_datadir: false,
    });
}
