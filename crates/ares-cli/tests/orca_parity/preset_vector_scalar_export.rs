#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::{Value, json};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const PROCESS_SCALARS: [(&str, &str); 19] = [
    ("bridge_speed", "25"),
    ("default_acceleration", "0"),
    ("gap_infill_speed", "30"),
    ("initial_layer_acceleration", "0"),
    ("initial_layer_infill_speed", "35"),
    ("inner_wall_acceleration", "0"),
    ("inner_wall_speed", "40"),
    ("internal_solid_infill_speed", "50"),
    ("outer_wall_speed", "40"),
    ("overhang_1_4_speed", "0"),
    ("overhang_2_4_speed", "20"),
    ("overhang_3_4_speed", "15"),
    ("overhang_4_4_speed", "10"),
    ("sparse_infill_speed", "60"),
    ("support_speed", "40"),
    ("top_surface_acceleration", "0"),
    ("top_surface_speed", "30"),
    ("travel_acceleration", "0"),
    ("travel_speed", "150"),
];

const SCALAR_VECTOR_KEYS: [&str; 25] = [
    "bed_exclude_area",
    "bridge_speed",
    "default_acceleration",
    "gap_infill_speed",
    "initial_layer_acceleration",
    "initial_layer_infill_speed",
    "inner_wall_acceleration",
    "inner_wall_speed",
    "internal_solid_infill_speed",
    "machine_max_acceleration_e",
    "nozzle_type",
    "outer_wall_speed",
    "overhang_1_4_speed",
    "overhang_2_4_speed",
    "overhang_3_4_speed",
    "overhang_4_4_speed",
    "printable_area",
    "retract_before_wipe",
    "retract_when_changing_layer",
    "sparse_infill_speed",
    "support_speed",
    "top_surface_acceleration",
    "top_surface_speed",
    "travel_acceleration",
    "travel_speed",
];

#[test]
fn preset_vector_scalar_export_file_matches_native() {
    compare(
        &["--export-settings", "out/settings.json"],
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn preset_vector_scalar_export_stdout_matches_native() {
    compare(&["--export-settings", "-"], &["result.json"]);
}

fn write_scalar_fixture(root: &Path) {
    super::cli_mtcpp::write_fixture(root, true);
    let machine_path = root.join("machine.json");
    let mut machine: Value = serde_json::from_slice(&fs::read(&machine_path).unwrap()).unwrap();
    for (key, value) in [
        ("printable_area", "0x0,200x0,200x200,0x200"),
        ("bed_exclude_area", "0x0"),
        ("machine_max_acceleration_e", "5000,5000"),
        ("nozzle_type", "undefine"),
        ("retract_before_wipe", "70%"),
        ("retract_when_changing_layer", "1"),
    ] {
        machine[key] = json!(value);
    }
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();

    let process_path = root.join("process.json");
    let mut process: Value = serde_json::from_slice(&fs::read(&process_path).unwrap()).unwrap();
    for (key, value) in PROCESS_SCALARS {
        process[key] = json!(value);
    }
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
}

fn compare(args: &[&str], inventory: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("preset-vector-scalar-export-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    write_scalar_fixture(&root);
    let native = run(runner.bin(), &root, "native", args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", args);

    assert_eq!(native.exit, Some(0), "{root:?}");
    assert_eq!(native.inventory, inventory, "{root:?}");
    let report: Value = serde_json::from_slice(&native.report).unwrap();
    assert_eq!(report["return_code"], 0, "{root:?}");
    let settings: Value = serde_json::from_slice(native.settings.as_ref().unwrap()).unwrap();
    for key in SCALAR_VECTOR_KEYS {
        assert!(
            settings.get(key).is_some_and(Value::is_array),
            "Native {key} is not an array: {root:?}"
        );
    }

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

fn run(bin: &Path, root: &Path, engine: &str, args: &[&str]) -> Artifacts {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let out = cwd.join("out");
    let tmp = work.join("tmp");
    fs::create_dir_all(&out).unwrap();
    fs::create_dir(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let result = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(args)
        .arg("--load-settings")
        .arg(format!(
            "{};{}",
            root.join("machine.json").display(),
            root.join("process.json").display()
        ))
        .arg("--load-filaments")
        .arg(root.join("filament.json"))
        .arg(root.join("first.stl"))
        .output()
        .unwrap();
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
