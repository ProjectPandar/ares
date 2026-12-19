#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

#[test]
fn cli_export_settings_stl_file_without_presets() {
    compare_stl_route(
        &["--export-settings", "out/settings.json"],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_stdout_without_presets() {
    compare_stl_route(
        &["--export-settings", "-"],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_settings_only() {
    compare_stl_route(
        &["--export-settings", "out/settings.json"],
        &["first.stl"],
        PresetInputs::Settings,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_filaments_only() {
    compare_stl_route(
        &["--export-settings", "out/settings.json"],
        &["first.stl"],
        PresetInputs::Filaments,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_two_inputs_with_presets() {
    compare_stl_route(
        &["--export-settings", "out/settings.json"],
        &["first.stl", "second.stl"],
        PresetInputs::Both,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_two_inputs_without_presets() {
    compare_stl_route(
        &["--export-settings", "out/settings.json"],
        &["first.stl", "second.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_without_presets_before_slice() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &["first.stl"],
        PresetInputs::None,
        205,
        &["00000.log", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_without_presets_after_slice() {
    compare_stl_route(
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "out/settings.json",
        ],
        &["first.stl"],
        PresetInputs::None,
        205,
        &["00000.log", "out/result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_two_inputs_without_presets_before_slice() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &["first.stl", "second.stl"],
        PresetInputs::None,
        205,
        &["00000.log", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_settings_only_before_slice() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &["first.stl"],
        PresetInputs::Settings,
        0,
        &["out/plate_1.gcode", "out/result.json", "out/settings.json"],
    );
}

#[derive(Clone, Copy)]
pub(super) enum PresetInputs {
    None,
    Settings,
    Filaments,
    Both,
}

pub(super) fn compare_stl_route(
    args: &[&str],
    inputs: &[&str],
    presets: PresetInputs,
    exit: i32,
    inventory: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-export-settings-stl-route-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    super::cli_mtcpp::write_fixture(&root, true);
    let native = run_route(runner.bin(), &root, "native", (args, inputs, presets));
    let ares = run_route(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        (args, inputs, presets),
    );

    assert_eq!(native.exit, Some(exit), "{root:?}");
    assert_eq!(native.inventory, inventory, "{root:?}");
    assert_eq!(ares.exit, native.exit, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.inventory, native.inventory, "{root:?}");
    assert!(
        ares.report == native.report,
        "result.json differs: {root:?}"
    );
    assert!(
        ares.settings == native.settings,
        "settings bytes differ: {root:?}"
    );
    assert!(ares.stdout == native.stdout, "stdout differs: {root:?}");
    assert!(
        ares.diagnostic == native.diagnostic,
        "00000.log differs: {root:?}"
    );
}

struct Artifacts {
    exit: Option<i32>,
    stderr: Vec<u8>,
    stdout: Vec<u8>,
    inventory: Vec<String>,
    report: Vec<u8>,
    settings: Option<Vec<u8>>,
    diagnostic: Option<Vec<u8>>,
}

fn run_route(
    bin: &Path,
    root: &Path,
    engine: &str,
    (args, inputs, presets): (&[&str], &[&str], PresetInputs),
) -> Artifacts {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let out = cwd.join("out");
    let tmp = work.join("tmp");
    fs::create_dir_all(&out).unwrap();
    fs::create_dir(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let mut command = Command::new(bin);
    command
        .current_dir(&cwd)
        .env("TMPDIR", tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(args);
    match presets {
        PresetInputs::None => {}
        PresetInputs::Settings => {
            command.arg("--load-settings").arg(format!(
                "{};{}",
                root.join("machine.json").display(),
                root.join("process.json").display()
            ));
        }
        PresetInputs::Filaments => {
            command
                .arg("--load-filaments")
                .arg(root.join("filament.json"));
        }
        PresetInputs::Both => {
            command
                .arg("--load-settings")
                .arg(format!(
                    "{};{}",
                    root.join("machine.json").display(),
                    root.join("process.json").display()
                ))
                .arg("--load-filaments")
                .arg(root.join("filament.json"));
        }
    }
    for input in inputs {
        command.arg(root.join(input));
    }
    let result = if crate::runner::native_command::is_native(bin) {
        crate::runner::native_command::run(&mut command, &work.join("capture"))
    } else {
        command.output().unwrap()
    };
    collect_artifacts(work, cwd, out, result, args)
}

fn collect_artifacts(
    work: PathBuf,
    cwd: PathBuf,
    out: PathBuf,
    result: std::process::Output,
    args: &[&str],
) -> Artifacts {
    let exit = result.status.code();
    fs::write(work.join("exit"), format!("{exit:?}\n")).unwrap();
    fs::write(work.join("stderr"), &result.stderr).unwrap();
    fs::write(work.join("stdout"), &result.stdout).unwrap();
    let mut inventory = fs::read_dir(&cwd)
        .unwrap()
        .chain(fs::read_dir(&out).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path != &out)
        .map(|path| {
            path.strip_prefix(&cwd)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    inventory.sort_unstable();
    let report = fs::read(out.join("result.json"))
        .or_else(|_| fs::read(cwd.join("result.json")))
        .map(|bytes| result_comparison_bytes(&bytes))
        .unwrap_or_default();
    let settings = if args.contains(&"-") && exit == Some(0) {
        Some(result.stdout.clone())
    } else {
        fs::read(out.join("settings.json")).ok()
    };
    Artifacts {
        exit,
        stderr: result.stderr,
        stdout: result.stdout,
        inventory,
        report,
        settings,
        diagnostic: fs::read(cwd.join("00000.log")).ok(),
    }
}
