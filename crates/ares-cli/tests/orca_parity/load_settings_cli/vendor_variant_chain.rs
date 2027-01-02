//! A vendor parent preset is normalized before its child sees it
//! (`PresetBundle.cpp:8108-8290`).

use std::{fs, path::Path, process::Command};

use super::banner_normalized;
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, placed_cube, repo_root, stages},
};

const VENDOR: &str = "Namma";
const MACHINE: &str = "machine/Namma ANA 600X 1.0 nozzle - MIRROR MODE.json";
const PROCESS: &str = "process/0.40mm Standard @Namma ANA 600X 1.0 nozzle.json";
const FILAMENTS: [(&str, &str); 4] = [
    (
        "OrcaFilamentLibrary",
        "filament/Bambu/Bambu PLA Impact @System.json",
    ),
    ("Namma", "filament/Namma N-TPU @Namma ANA 600X.json"),
    ("OrcaFilamentLibrary", "filament/Generic EVA @System.json"),
    (
        "OrcaFilamentLibrary",
        "filament/Goofoo/Goofoo PP-CF @System.json",
    ),
];

#[test]
fn vendor_parent_variant_vectors_are_visible_to_child_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("vendor-variant-chain-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let datadir = root.join("datadir");
    stage_system(&datadir);
    let vendor = datadir.join("system").join(VENDOR);
    let filaments: Vec<String> = FILAMENTS
        .iter()
        .map(|(vendor, path)| {
            datadir
                .join("system")
                .join(vendor)
                .join(path)
                .display()
                .to_string()
        })
        .collect();
    let selection = [
        "--datadir".to_owned(),
        datadir.display().to_string(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            vendor.join(MACHINE).display(),
            vendor.join(PROCESS).display()
        ),
        "--load-filaments".to_owned(),
        filaments.join(";"),
        "--curr-bed-type".to_owned(),
        "High Temp Plate".to_owned(),
    ];
    fs::write(
        root.join("cube10.stl"),
        placed_cube(&fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();
    for name in ["native-output", "ares-output", "home", "tmp"] {
        fs::create_dir(root.join(name)).unwrap();
    }
    let home = root.join("home");
    let tmp = root.join("tmp");
    let appdir = crate::orca_job_appdir::job_appdir(root.join("native-appdir"));
    let envs = [
        ("HOME", home.to_str().unwrap()),
        ("XDG_CONFIG_HOME", home.to_str().unwrap()),
        ("XDG_CACHE_HOME", home.to_str().unwrap()),
        ("TMPDIR", tmp.to_str().unwrap()),
        ("ORCA_JOB_APPDIR", appdir.to_str().unwrap()),
        ("ORCA_250_JOB_APPDIR", appdir.to_str().unwrap()),
    ];
    let args: Vec<String> = [
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "native-output",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain(selection.iter().cloned())
    .chain(["cube10.stl".to_owned()])
    .collect();
    stages::run_exact_with_env(
        runner.bin(),
        args.clone(),
        &envs,
        stages::Stage::Slice,
        &root,
    )
    .unwrap_or_else(|error| panic!("Native failed; artifacts {root:?}: {error}"));
    let ares_args: Vec<String> = [
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "ares-output",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain(selection.iter().cloned())
    .chain(["cube10.stl".to_owned()])
    .collect();
    let ares_output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .envs(envs)
        .args(&ares_args)
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &ares_output.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &ares_output.stderr).unwrap();
    assert_eq!(
        ares_output.status.code(),
        Some(0),
        "Ares failed; artifacts {root:?}"
    );
    let native = fs::read(root.join("native-output/plate_1.gcode")).unwrap();
    let ares = fs::read(root.join("ares-output/plate_1.gcode")).unwrap();
    let native_text = String::from_utf8_lossy(&native);
    for line in ["; hotend_cooling_rate = 2,2", "; hotend_heating_rate = 2,2"] {
        assert!(
            native_text.lines().any(|item| item == line),
            "Native witness {line}; artifacts {root:?}"
        );
    }
    assert_eq!(
        banner_normalized(&ares),
        banner_normalized(&native),
        "G-code; artifacts {root:?}"
    );
    let native_result = fs::read(root.join("native-output/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares-output/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "result.json; artifacts {root:?}"
    );
}

fn stage_system(datadir: &Path) {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let system = datadir.join("system");
    fs::create_dir_all(&system).unwrap();
    for vendor in [VENDOR, "OrcaFilamentLibrary"] {
        fs::copy(
            profiles.join(format!("{vendor}.json")),
            system.join(format!("{vendor}.json")),
        )
        .unwrap();
        copy_tree(&profiles.join(vendor), &system.join(vendor));
    }
}

fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
