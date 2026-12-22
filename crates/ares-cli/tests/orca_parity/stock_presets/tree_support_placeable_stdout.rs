use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use super::{OrcaRunner, VendorProfiles};
use crate::runner::{native_command, repo_root, write_preset};

const WARNING: &str =
    "Error: Not precalculated Placeable areas requested, radius 0, layer 0, critical: 0\n";

fn compare(vendor: &str, printer: &str, process: &str, filament: &str, warning_count: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selection = crate::select_printer(&profiles, vendor, printer).unwrap();
    assert_eq!(selection.process, process);
    assert_eq!(selection.filaments, [filament]);
    let root = tempfile::Builder::new()
        .prefix("tree-support-placeable-stdout-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut presets = Vec::new();
    for (kind, name, fields) in [
        (
            "machine",
            "machine.json",
            profiles.machine(printer).unwrap(),
        ),
        (
            "process",
            "process.json",
            profiles.process(process).unwrap(),
        ),
    ] {
        let path = root.join(name);
        write_preset(&path, kind, &fields).unwrap();
        presets.push(path);
    }
    for (index, name) in selection.filaments.iter().enumerate() {
        let path = root.join(format!("filament-{index}.json"));
        write_preset(&path, "filament", &profiles.filament(name).unwrap()).unwrap();
        presets.push(path);
    }
    let settings = format!(
        "{};{}",
        presets[0].to_str().unwrap(),
        presets[1].to_str().unwrap()
    );
    let filaments = presets[2..]
        .iter()
        .map(|path| path.to_str().unwrap())
        .collect::<Vec<_>>()
        .join(";");
    let model = repo.join("tests/parity/overhang.stl");
    let argv: Vec<OsString> = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filaments,
        model.to_str().unwrap().to_owned(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv);
    let ares = run_engine(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(
        native.stdout,
        WARNING.repeat(warning_count).into_bytes(),
        "{printer}: Native stdout at {root:?}"
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{printer}: Ares stdout differs at {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{printer}: stderr differs at {root:?}"
    );
    let native_gcode = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode).unwrap_or_else(
        |error| panic!("{printer}: normalized G-code differs at {root:?}: {error}"),
    );
}

fn run_engine(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Output {
    let run_dir = root.join(engine);
    let cwd = run_dir.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::create_dir_all(&run_dir).unwrap();
    let appdir = std::env::var_os("ORCA_JOB_APPDIR")
        .filter(|path| !path.is_empty())
        .or_else(|| std::env::var_os("ORCA_250_JOB_APPDIR").filter(|path| !path.is_empty()))
        .map(PathBuf::from)
        .unwrap_or_else(|| run_dir.join("app"));
    let tmp = run_dir.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let mut command = Command::new(bin);
    command
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if native_command::is_native(bin) {
        native_command::run(&mut command, &run_dir.join("capture"))
    } else {
        command.output().unwrap()
    }
}

#[test]
fn stock_tree_support_placeable_stdout_colido_diy4_matches_native() {
    compare(
        "CoLiDo",
        "CoLiDo DIY 4.0 V2 0.4 nozzle",
        "0.20mm Standard @CoLiDo DIY 4.0 V2",
        "CoLiDo PLA+ @CoLiDo DIY 4.0 V2",
        6,
    );
}

#[test]
fn stock_tree_support_placeable_stdout_colido_sr1_matches_native() {
    compare(
        "CoLiDo",
        "CoLiDo SR1 0.4 nozzle",
        "0.20mm Standard @CoLiDo SR1",
        "CoLiDo PLA @CoLiDo SR1",
        6,
    );
}

#[test]
fn stock_tree_support_placeable_stdout_iq_tiq2_matches_native() {
    compare(
        "iQ",
        "iQ TiQ2 0.4 Nozzle",
        "0.20mm Standard @iQ TiQ2 P1 - PACF Pro Fiberthree (0.4 Nozzle)",
        "Fiberthree PACF Pro P1 @iQ TiQ2 0.4 Nozzle",
        4,
    );
}
