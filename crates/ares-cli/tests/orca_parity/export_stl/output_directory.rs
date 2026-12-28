use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes};

use super::{default_placement::inventory, run_inputs};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");

struct Run {
    dir: PathBuf,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: Vec<PathBuf>,
    log: String,
}

fn run_side(
    root: &Path,
    (label, side): (&str, &str),
    mut command: Command,
    args: &[&str],
    setup: impl Fn(&Path),
) -> Run {
    let dir = root.join(format!("{label}-{side}"));
    fs::create_dir_all(&dir).unwrap();
    setup(&dir);
    let log = root.join(format!("{label}-{side}.log"));
    command
        .current_dir(&dir)
        .env("TMPDIR", dir.join("tmp"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .arg("--logfile")
        .arg(&log)
        .args(args)
        .arg("../input.stl");
    let (code, stderr) = run_inputs(
        &mut command,
        &dir,
        side,
        &["../input.stl"],
        &dir.join("tmp"),
    );
    let stdout = fs::read(dir.with_extension("stdout")).unwrap();
    let files = inventory(&dir);
    Run {
        dir,
        code,
        stdout,
        stderr,
        files,
        log: fs::read_to_string(log).unwrap_or_default(),
    }
}

fn run_case(runner: &OrcaRunner, label: &str, args: &[&str], setup: &impl Fn(&Path)) -> (Run, Run) {
    let root = runner.work_dir();
    fs::write(root.join("input.stl"), CUBE).unwrap();
    let native = run_side(
        root,
        (label, "native"),
        Command::new(runner.bin()),
        args,
        setup,
    );
    let ares = run_side(
        root,
        (label, "ares"),
        Command::new(env!("CARGO_BIN_EXE_ares")),
        args,
        setup,
    );
    assert_eq!(ares.code, native.code, "{label}: exit");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    assert_eq!(ares.files, native.files, "{label}: inventory");
    for path in &native.files {
        let native_bytes = fs::read(native.dir.join(path)).unwrap();
        let ares_bytes = fs::read(ares.dir.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{label}: {path:?}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{label}: {path:?}");
        }
    }
    (native, ares)
}

fn lines_with_prefix<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
    log.lines()
        .filter(|line| line.starts_with(prefix))
        .collect()
}

#[test]
fn cli_export_stl_output_directory_blocked_by_file_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = run_case(
        &runner,
        "outputdir-file",
        &["--outputdir", "out", "--export-stl"],
        &|dir| fs::write(dir.join("out"), "block").unwrap(),
    );
    assert_eq!(native.code, Some(245), "outputdir-file native");
    assert_eq!(
        native.stderr, b"Could not create output directory for STL export\n",
        "outputdir-file stderr"
    );
    let prefix = "output_filepath: failed to create output directory out/stl: ";
    assert_eq!(
        lines_with_prefix(&native.log, prefix).len(),
        1,
        "outputdir-file native log: {}",
        native.log
    );
    assert_eq!(
        lines_with_prefix(&ares.log, prefix).len(),
        1,
        "outputdir-file ares log: {}",
        ares.log
    );
}

#[test]
fn cli_export_stl_existing_stl_path_is_file_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = run_case(
        &runner,
        "stl-file",
        &["--outputdir", "out", "--export-stl"],
        &|dir| {
            fs::create_dir_all(dir.join("out")).unwrap();
            fs::write(dir.join("out/stl"), "block").unwrap();
        },
    );
    assert_eq!(native.code, Some(0), "stl-file native");
    assert_eq!(native.stderr, b"", "stl-file stderr");
    assert!(
        native.files.iter().any(|path| path == Path::new("out/stl")),
        "stl-file inventory: {:?}",
        native.files
    );
    assert!(
        !native
            .files
            .iter()
            .any(|path| path.components().count() > 2),
        "stl-file wrote an STL: {:?}",
        native.files
    );
    let opens = lines_with_prefix(&native.log, "its_write_stl_binary:");
    assert_eq!(opens, lines_with_prefix(&ares.log, "its_write_stl_binary:"));
    assert_eq!(opens.len(), 1, "stl-file open log: {}", native.log);
    assert!(
        opens[0].contains("out/stl/obj_1_input.stl"),
        "stl-file open log: {}",
        native.log
    );
}

#[test]
fn cli_export_stl_output_directory_failure_report_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = run_case(
        &runner,
        "outputdir-report",
        &["--outputdir", "out", "--export-stls", "block/stl"],
        &|dir| {
            fs::create_dir_all(dir.join("out")).unwrap();
            fs::write(dir.join("block"), "block").unwrap();
        },
    );
    assert_eq!(native.code, Some(245), "outputdir-report native");
    assert_eq!(
        native.stderr, b"Could not create output directory for STL export\n",
        "outputdir-report stderr"
    );
    assert!(
        native
            .files
            .iter()
            .any(|path| path.ends_with("out/result.json"))
    );
    let prefix = "output_filepath: failed to create output directory block/stl: ";
    assert_eq!(
        lines_with_prefix(&native.log, prefix).len(),
        1,
        "outputdir-report native log: {}",
        native.log
    );
    assert_eq!(
        lines_with_prefix(&ares.log, prefix).len(),
        1,
        "outputdir-report ares log: {}",
        ares.log
    );
}
