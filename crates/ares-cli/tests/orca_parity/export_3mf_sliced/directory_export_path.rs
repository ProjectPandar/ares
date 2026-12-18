use std::{
    fs,
    path::{Path, PathBuf},
};

use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::{OrcaRunner, SETTINGS, STL, invoke};

const EXPORT_PATH: &str = "out/model.3mf";

struct Pair {
    root: PathBuf,
    native: PathBuf,
    ares: PathBuf,
}

struct SavedCase {
    slice: &'static str,
    out_exists: bool,
    replacement: bool,
}

#[test]
fn saved_sliced_directory_export_creates_absent_outputdir_and_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    saved_case(
        &runner,
        SavedCase {
            slice: "1",
            out_exists: false,
            replacement: false,
        },
    );
}

#[test]
fn saved_sliced_directory_export_with_existing_outputdir_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    saved_case(
        &runner,
        SavedCase {
            slice: "1",
            out_exists: true,
            replacement: false,
        },
    );
}

#[test]
fn saved_slice_zero_directory_export_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    saved_case(
        &runner,
        SavedCase {
            slice: "0",
            out_exists: true,
            replacement: false,
        },
    );
}

#[test]
fn saved_load_filaments_directory_export_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    saved_case(
        &runner,
        SavedCase {
            slice: "1",
            out_exists: true,
            replacement: true,
        },
    );
}

#[test]
fn plain_sliced_directory_export_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let pair = pair(&runner, true);
    let prism = super::super::cli_orient_3mf_slice::prism_3mf();
    for dir in [&pair.native, &pair.ares] {
        fs::write(dir.join("model.3mf"), &prism).unwrap();
    }
    super::super::export_stl::write_native_presets(&pair.native);
    for name in ["machine.json", "process.json", "filament.json"] {
        fs::copy(pair.native.join(name), pair.ares.join(name)).unwrap();
    }
    let mut argv = vec!["--orient", "0"];
    argv.extend(SETTINGS);
    argv.extend([
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        EXPORT_PATH,
        "model.3mf",
    ]);
    run_export_failure(&pair, &runner, &argv, false);
}

#[test]
fn stl_min_save_directory_export_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let pair = pair(&runner, true);
    super::write_inputs(&pair.native);
    for name in [STL, "machine.json", "process.json", "filament.json"] {
        fs::copy(pair.native.join(name), pair.ares.join(name)).unwrap();
    }
    let mut argv = SETTINGS.to_vec();
    argv.extend([
        "--slice",
        "0",
        "--min-save",
        "--outputdir",
        "out",
        "--export-3mf",
        EXPORT_PATH,
        STL,
    ]);
    run_export_failure(&pair, &runner, &argv, false);
}

fn saved_case(runner: &OrcaRunner, case: SavedCase) {
    let pair = saved_pair(runner, case.out_exists, case.replacement);
    let mut argv = vec![
        "--slice",
        case.slice,
        "--outputdir",
        "out",
        "--export-3mf",
        EXPORT_PATH,
    ];
    if case.replacement {
        argv.extend(["--load-filaments", "filament.json"]);
    }
    argv.push("saved.3mf");
    run_export_failure(&pair, runner, &argv, !case.out_exists);
}

fn pair(runner: &OrcaRunner, out_exists: bool) -> Pair {
    let root = runner.work_dir().to_path_buf();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        if out_exists {
            fs::create_dir(dir.join("out")).unwrap();
        }
    }
    Pair { root, native, ares }
}

fn saved_pair(runner: &OrcaRunner, out_exists: bool, replacement: bool) -> Pair {
    let pair = pair(runner, out_exists);
    let source = pair.root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    super::write_saved_input(runner, &source);
    for dir in [&pair.native, &pair.ares] {
        fs::copy(source.join("saved.3mf"), dir.join("saved.3mf")).unwrap();
        if replacement {
            fs::copy(source.join("filament.json"), dir.join("filament.json")).unwrap();
        }
    }
    pair
}

fn run_export_failure(pair: &Pair, runner: &OrcaRunner, argv: &[&str], parent_warning: bool) {
    let native = invoke(runner.bin(), &pair.native, argv);
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &pair.ares, argv);
    assert_eq!(native, Some(243), "Native at {:?}", pair.root);
    assert_eq!(ares, native, "Ares at {:?}", pair.root);
    assert_eq!(
        inventory(&pair.native),
        inventory(&pair.ares),
        "cwd inventory at {:?}",
        pair.root
    );
    let native_out = pair.native.join("out");
    let ares_out = pair.ares.join("out");
    let expected = vec!["plate_1.gcode".to_owned(), "result.json".to_owned()];
    assert_eq!(
        inventory(&native_out),
        expected,
        "Native out at {:?}",
        pair.root
    );
    assert_eq!(
        inventory(&ares_out),
        expected,
        "Ares out at {:?}",
        pair.root
    );
    assert!(!ares_out.join("model.3mf").exists());
    assert!(!ares_out.join("out").exists());
    assert_eq!(
        normalized_report(&native_out),
        normalized_report(&ares_out),
        "report at {:?}",
        pair.root
    );
    assert_eq!(
        normalized_gcode(&native_out.join("plate_1.gcode")),
        normalized_gcode(&ares_out.join("plate_1.gcode")),
        "gcode at {:?}",
        pair.root
    );
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            stream_bytes(&pair.native, stream),
            stream_bytes(&pair.ares, stream),
            "{stream} at {:?}",
            pair.root
        );
    }
    let native_log = export_log(&pair.native);
    assert_eq!(native_log, export_log(&pair.ares), "log at {:?}", pair.root);
    assert_eq!(
        native_log
            .iter()
            .any(|line| line.starts_with("[WARNING]: the parent path ")),
        parent_warning,
        "parent warning at {:?}",
        pair.root
    );
    assert!(
        native_log
            .iter()
            .any(|line| line.contains("Unable to open the file")),
        "open failure log at {:?}",
        pair.root
    );
}

fn stream_bytes(cwd: &Path, stream: &str) -> Vec<u8> {
    fs::read(cwd.parent().unwrap().join(stream)).unwrap()
}

fn export_log(cwd: &Path) -> Vec<String> {
    fs::read_to_string(cwd.join("00000.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| {
            line.starts_with("[WARNING]: the parent path ")
                || line.starts_with("_save_model_to_file:")
                || line.starts_with("Unable to open the file")
        })
        .map(str::to_owned)
        .collect()
}
