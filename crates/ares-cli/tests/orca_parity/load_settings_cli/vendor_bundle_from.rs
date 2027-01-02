//! A vendor bundle owns its presets whatever their `from` text says
//! (`PresetBundle.cpp:8108-8290`, `OrcaSlicer.cpp:2146-2158`).

use std::{fs, path::Path, process::Command};

use super::banner_normalized;
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, placed_cube, repo_root, stages},
};

const VENDOR: &str = "Phrozen";
const MACHINE: &str = "machine/Phrozen Arco 0.4 nozzle.json";
const PROCESS: &str = "Phrozen/process/0.20mm Standard @Phrozen Arco 0.4 nozzle.json";
const FOREIGN_VENDOR: &str = "Voxelab";
const FOREIGN_PROCESS: &str = "Voxelab/process/0.20mm Standard @Voxelab AquilaX2.json";
const FILAMENT: &str = "filament/Generic PLA @Phrozen Arco 0.4 nozzle.json";

#[test]
fn vendor_bundle_user_from_inside_data_folder_slices_like_native() {
    run_pair("phrozen-inside", (false, PROCESS), true);
}

/// The original reads no parent name from such a printer (`OrcaSlicer.cpp:2339`) and an
/// empty name fits every process (`Preset.cpp:948`).
#[test]
fn vendor_bundle_user_printer_accepts_a_foreign_process_like_native() {
    run_pair("phrozen-foreign-process", (false, FOREIGN_PROCESS), true);
}

#[test]
fn vendor_bundle_user_from_outside_data_folder_is_refused_like_native() {
    run_pair("phrozen-outside", (true, PROCESS), false);
}

fn run_pair(label: &str, (outside, process): (bool, &str), expect_success: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("vendor-bundle-from-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let datadir = root.join("datadir");
    stage_system(&datadir);
    let machine_path = if outside {
        let outside_root = root.join("outside");
        fs::create_dir_all(&outside_root).unwrap();
        copy_tree(
            &repo_root().join("OrcaSlicer/resources/profiles/Phrozen"),
            &outside_root.join("Phrozen"),
        );
        fs::copy(
            repo_root().join("OrcaSlicer/resources/profiles/Phrozen.json"),
            outside_root.join("Phrozen.json"),
        )
        .unwrap();
        outside_root.join(VENDOR).join(MACHINE)
    } else {
        datadir.join("system").join(VENDOR).join(MACHINE)
    };
    let system = datadir.join("system");
    let selection = [
        "--datadir".to_owned(),
        datadir.display().to_string(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            machine_path.display(),
            system.join(process).display()
        ),
        "--load-filaments".to_owned(),
        system.join(VENDOR).join(FILAMENT).display().to_string(),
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
    let native_result = stages::run_exact_with_env(
        runner.bin(),
        args.clone(),
        &envs,
        stages::Stage::Slice,
        &root,
    );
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
    let ares_code = ares_output
        .status
        .code()
        .expect("Ares process was terminated");
    let native_code = match &native_result {
        Ok(()) => 0,
        Err(error) => {
            let captured = error
                .captured
                .as_ref()
                .unwrap_or_else(|| panic!("Native failed {label}; artifacts {root:?}: {error}"));
            fs::write(root.join("native.stdout"), &captured.stdout).unwrap();
            fs::write(root.join("native.stderr"), &captured.stderr).unwrap();
            captured
                .code
                .unwrap_or_else(|| panic!("Native failed {label}; artifacts {root:?}: {error}"))
        }
    };
    if !expect_success {
        assert_ne!(native_code, 0, "Native {label}; artifacts {root:?}");
        assert_eq!(ares_code, native_code, "Ares {label}; artifacts {root:?}");
        let captured = match &native_result {
            Err(error) => error.captured.as_ref().unwrap(),
            Ok(()) => unreachable!(),
        };
        assert_eq!(
            ares_output.stdout, captured.stdout,
            "stdout {label}; artifacts {root:?}"
        );
        assert_eq!(
            ares_output.stderr, captured.stderr,
            "stderr {label}; artifacts {root:?}"
        );
        return;
    }
    assert_eq!(native_code, 0, "Native {label}; artifacts {root:?}");
    assert_eq!(ares_code, 0, "Ares {label}; artifacts {root:?}");
    let native_gcode = root.join("native-output/plate_1.gcode");
    let ares_gcode = root.join("ares-output/plate_1.gcode");
    let native = fs::read(&native_gcode).unwrap();
    let ares = fs::read(&ares_gcode).unwrap();
    assert_eq!(
        banner_normalized(&ares),
        banner_normalized(&native),
        "G-code {label}; artifacts {root:?}"
    );
    let native_result_json = fs::read(root.join("native-output/result.json")).unwrap();
    let ares_result_json = fs::read(root.join("ares-output/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_result_json),
        result_comparison_bytes(&native_result_json),
        "result.json {label}; artifacts {root:?}"
    );
}

fn stage_system(datadir: &Path) {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let system = datadir.join("system");
    fs::create_dir_all(&system).unwrap();
    for vendor in [VENDOR, FOREIGN_VENDOR, "OrcaFilamentLibrary"] {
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
