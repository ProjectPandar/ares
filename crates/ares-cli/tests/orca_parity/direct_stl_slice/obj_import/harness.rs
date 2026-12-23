use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use super::super::normalized_gcode;
use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

pub(super) struct Harness {
    pub(super) runner: OrcaRunner,
    pub(super) root: PathBuf,
    pub(super) settings: String,
    pub(super) filaments: String,
}

pub(super) fn harness(case: &str) -> Harness {
    let runner = OrcaRunner::from_env().unwrap().expect("ARES_ORCA_BIN");
    let root = tempfile::Builder::new()
        .prefix(&format!("obj-import-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    Harness {
        runner,
        root,
        settings: presets[..2].join(";"),
        filaments: presets[2..].join(";"),
    }
}

pub(super) fn os_args(args: &[String]) -> Vec<OsString> {
    args.iter().cloned().map(OsString::from).collect()
}

pub(super) fn slice_args(harness: &Harness, input: &Path, _native: bool) -> Vec<OsString> {
    let mut args = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        harness.settings.clone(),
        "--load-filaments".into(),
        harness.filaments.clone(),
    ];
    args.push(input.to_str().unwrap().into());
    os_args(&args)
}

pub(super) fn assemble_args(
    harness: &Harness,
    list: &str,
    native: bool,
    filaments: bool,
) -> Vec<OsString> {
    let mut args = Vec::new();
    if !native {
        args.extend(["slice".into(), "-o".into(), "out/plate_1.gcode".into()]);
    }
    args.extend(["--load-settings".into(), harness.settings.clone()]);
    if filaments {
        args.extend(["--load-filaments".into(), harness.filaments.clone()]);
    }
    args.extend(["--load-assemble-list".into(), list.into()]);
    if native {
        args.extend([
            "--outputdir".into(),
            "out".into(),
            "--slice".into(),
            "0".into(),
        ]);
    }
    os_args(&args)
}

pub(super) fn positional_assemble_args(
    harness: &Harness,
    input: &Path,
    native: bool,
) -> Vec<OsString> {
    let mut args = if native {
        vec![
            "--assemble".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
        ]
    } else {
        vec![
            "slice".into(),
            "-o".into(),
            "out/plate_1.gcode".into(),
            "--assemble".into(),
        ]
    };
    args.extend([
        "--load-settings".into(),
        harness.settings.clone(),
        "--load-filaments".into(),
        harness.filaments.clone(),
        input.to_str().unwrap().into(),
    ]);
    os_args(&args)
}

pub(super) fn run_pair<S: Fn(&Path)>(
    harness: &Harness,
    native_args: &[OsString],
    ares_args: &[OsString],
    stage: &S,
) -> (Output, PathBuf, Output, PathBuf) {
    let cwd = harness.root.join("cwd");
    let _ = fs::remove_dir_all(harness.root.join("native"));
    let _ = fs::remove_dir_all(harness.root.join("ares"));
    let _ = fs::remove_dir_all(&cwd);
    fs::create_dir_all(&cwd).unwrap();
    stage(&cwd);
    let native = run(harness.runner.bin(), &harness.root, "native", native_args);
    let _ = fs::remove_dir_all(&cwd);
    fs::create_dir_all(&cwd).unwrap();
    stage(&cwd);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &harness.root,
        "ares",
        ares_args,
    );
    (
        native,
        harness.root.join("native/cwd"),
        ares,
        harness.root.join("ares/cwd"),
    )
}

pub(super) fn export_native_3mf(harness: &Harness, files: &[(&str, &[u8])]) -> Vec<u8> {
    let cwd = harness.root.join("cwd");
    let _ = fs::remove_dir_all(&cwd);
    let _ = fs::remove_dir_all(harness.root.join("export"));
    fs::create_dir_all(&cwd).unwrap();
    stage_files(&cwd, files);
    let args = os_args(&[
        "--load-settings".into(),
        harness.settings.clone(),
        "--load-filaments".into(),
        harness.filaments.clone(),
        "--load-assemble-list".into(),
        "list.json".into(),
        "--export-3mf".into(),
        "saved.3mf".into(),
    ]);
    let output = run(harness.runner.bin(), &harness.root, "export", &args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "native 3mf export failed at {:?}: {}",
        harness.root,
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(harness.root.join("export/cwd/saved.3mf")).unwrap()
}

pub(super) fn stage_files(cwd: &Path, files: &[(&str, &[u8])]) {
    for (name, bytes) in files {
        let path = cwd.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

pub(super) fn compare_success(
    harness: &Harness,
    label: &str,
    native_args: &[OsString],
    ares_args: &[OsString],
    stage: &impl Fn(&Path),
) {
    let (native, native_cwd, ares, ares_cwd) = run_pair(harness, native_args, ares_args, stage);
    let root = &harness.root;
    assert_eq!(
        native.status.code(),
        Some(0),
        "{label}: Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit differs at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{label}: stdout differs at {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{label}: stderr differs at {root:?}"
    );
    assert_eq!(
        product_inventory(&ares_cwd),
        product_inventory(&native_cwd),
        "{label}: inventory differs at {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "{label}: complete report differs at {root:?}"
    );
    assert_eq!(
        normalized_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
        "{label}: normalized G-code differs at {root:?}"
    );
}

fn product_inventory(cwd: &Path) -> Vec<String> {
    inventory(cwd)
        .into_iter()
        .filter(|path| path != "00000.log")
        .collect()
}

pub(super) fn compare_failure(
    harness: &Harness,
    label: &str,
    expected_exit: i32,
    args: (&[OsString], &[OsString]),
    stage: &impl Fn(&Path),
) {
    let (native_args, ares_args) = args;
    let (native, native_cwd, ares, ares_cwd) = run_pair(harness, native_args, ares_args, stage);
    let root = &harness.root;
    assert_eq!(
        native.status.code(),
        Some(expected_exit),
        "{label}: Native exit at {root:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit differs at {root:?}"
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{label}: stdout differs at {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{label}: stderr differs at {root:?}"
    );
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "{label}: inventory differs at {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "{label}: complete report differs at {root:?}"
    );
}
