//! Loose `--load-settings` printer presets with/without `inherits` and
//! same/other printer names on saved 3MF and STL (`OrcaSlicer.cpp:2922-3004`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const SAVED: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-saved-project-family/machine.json");
const PROCESS: &[u8] =
    include_bytes!("../../../../tests/parity/cli-saved-project-family/process.json");
const PLA: &[u8] = include_bytes!("../../../../tests/parity/cli-saved-project-family/pla.json");

#[test]
fn loose_user_other_name_no_inherits_saved_matches_native() {
    run_case("loose-user-other", Input::Saved, Variant::UserOther);
}

#[test]
fn loose_user_same_name_no_inherits_saved_control_matches_native() {
    run_case("loose-user-same", Input::Saved, Variant::UserSame);
}

#[test]
fn loose_same_name_no_inherits_saved_control_matches_native() {
    run_case("loose-same", Input::Saved, Variant::SameNoInherits);
}

#[test]
fn loose_same_name_with_inherits_saved_control_matches_native() {
    run_case("loose-same-inherits", Input::Saved, Variant::SameInherits);
}

#[test]
fn loose_other_name_system_no_inherits_saved_switches_like_native() {
    run_case("loose-system-other", Input::Saved, Variant::SystemOther);
}

#[test]
fn loose_other_name_with_inherits_saved_switches_like_native() {
    run_case("loose-other-inherits", Input::Saved, Variant::OtherInherits);
}

#[test]
fn loose_user_other_name_no_inherits_stl_matches_native() {
    run_case("loose-user-other-stl", Input::Stl, Variant::UserOther);
}

#[test]
fn loose_other_name_system_no_inherits_stl_control_matches_native() {
    run_case("loose-system-other-stl", Input::Stl, Variant::SystemOther);
}

#[derive(Clone, Copy)]
enum Input {
    Saved,
    Stl,
}

#[derive(Clone, Copy)]
enum Variant {
    SameNoInherits,
    UserSame,
    UserOther,
    SystemOther,
    SameInherits,
    OtherInherits,
}

fn machine_bytes(variant: Variant, root: &Path) -> Vec<u8> {
    let resource = |name: &str| {
        fs::read(
            crate::runner::repo_root()
                .join("OrcaSlicer/resources/profiles/Creality/machine")
                .join(name),
        )
        .unwrap()
    };
    match variant {
        Variant::SameInherits => resource("Creality Ender-3 0.4 nozzle.json"),
        Variant::OtherInherits => resource("Creality Ender-3 V3 0.4 nozzle.json"),
        _ => {
            let mut value: Value = serde_json::from_slice(MACHINE).unwrap();
            match variant {
                Variant::UserSame | Variant::UserOther => {
                    value["from"] = json!("User");
                }
                _ => {}
            }
            if matches!(variant, Variant::UserOther | Variant::SystemOther) {
                value["name"] = json!("Loose Ender 3 0.4 nozzle");
            }
            let path = root.join("machine.json");
            fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
            fs::read(path).unwrap()
        }
    }
}

fn run_case(label: &str, input: Input, variant: Variant) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-loose-printer-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let machine = root.join("machine.json");
    fs::write(&machine, machine_bytes(variant, &root)).unwrap();
    fs::write(root.join("process.json"), PROCESS).unwrap();
    fs::write(root.join("pla.json"), PLA).unwrap();
    let input_path = match input {
        Input::Saved => {
            fs::write(root.join("input.3mf"), SAVED).unwrap();
            root.join("input.3mf")
        }
        Input::Stl => {
            fs::write(root.join("cube10.stl"), CUBE).unwrap();
            root.join("cube10.stl")
        }
    };
    let args: Vec<String> = match input {
        Input::Saved => vec![
            "--debug".into(),
            "0".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            "--load-settings".into(),
            machine.to_string_lossy().into_owned(),
            input_path.to_string_lossy().into_owned(),
        ],
        Input::Stl => vec![
            "--debug".into(),
            "0".into(),
            "--slice".into(),
            "1".into(),
            "--arrange".into(),
            "1".into(),
            "--outputdir".into(),
            "out".into(),
            "--load-settings".into(),
            format!(
                "{};{}",
                machine.display(),
                root.join("process.json").display()
            ),
            "--load-filaments".into(),
            root.join("pla.json").to_string_lossy().into_owned(),
            input_path.to_string_lossy().into_owned(),
        ],
    };
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .args(&args)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY"),
        );
        fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
        fs::write(cwd.join("stdout"), &output.stdout).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        cwd
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(
        fs::read(native.join("exit")).unwrap(),
        fs::read(ares.join("exit")).unwrap(),
        "exit: {context}"
    );
    for channel in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(native.join(channel)).unwrap(),
            fs::read(ares.join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    let inventory = |cwd: &Path| {
        let mut files = Vec::new();
        for entry in fs::read_dir(cwd.join("out")).unwrap() {
            let entry = entry.unwrap();
            files.push(entry.file_name().to_string_lossy().into_owned());
        }
        files.sort_unstable();
        files
    };
    assert_eq!(inventory(&native), inventory(&ares), "inventory: {context}");
    let native_report = fs::read(native.join("out/result.json")).ok();
    let ares_report = fs::read(ares.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native), Some(ares)) => assert_eq!(
            result_comparison_bytes(&ares),
            result_comparison_bytes(&native),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native), Some(ares)) => {
            compare_ordered_bytes_generator_only(&native, &ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}
