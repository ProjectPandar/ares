use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use md5::{Digest, Md5};

use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    load_settings_cli::banner_normalized,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

struct Run {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dir: PathBuf,
}

fn run(bin: &Path, root: &Path, label: &str, args: &[String], input: &Path) -> Run {
    let dir = root.join(label);
    fs::create_dir_all(dir.join("out")).unwrap();
    fs::copy(input, dir.join("input.3mf")).unwrap();
    let output = Command::new(bin)
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .arg("input.3mf")
        .output()
        .unwrap();
    Run {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        dir,
    }
}

fn run_pair(runner: &OrcaRunner, name: &str, args: &[String], input_rel: &str) -> (Run, Run) {
    let root = crate::artifacts::root_from_env()
        .unwrap()
        .join(format!("saved-slice-presets-{name}"));
    let input = repo_root().join(input_rel);
    let native = run(runner.bin(), &root, "native", args, &input);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        args,
        &input,
    );
    (native, ares)
}

fn printcepts_presets() -> Vec<String> {
    let root = repo_root().join("OrcaSlicer/resources/profiles/Printcepts");
    vec![
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            root.join("machine/BabyBelt Pro 0.4 nozzle.json").display(),
            root.join("process/0.20mm Standard @BabyBelt Pro.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        root.join("filament/Generic PLA @BabyBelt Pro.json")
            .display()
            .to_string(),
    ]
}

fn normal_presets() -> Vec<String> {
    let root = repo_root().join("OrcaSlicer/resources/profiles/Custom");
    vec![
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            root.join("machine/MyKlipper 0.4 nozzle.json").display(),
            root.join("process/0.20mm Standard @MyKlipper.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        root.join("filament/Generic PLA @MyToolChanger.json")
            .display()
            .to_string(),
    ]
}

fn normal_settings_presets() -> Vec<String> {
    let root = repo_root().join("OrcaSlicer/resources/profiles/Custom");
    vec![
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            root.join("machine/MyKlipper 0.4 nozzle.json").display(),
            root.join("process/0.20mm Standard @MyKlipper.json")
                .display()
        ),
    ]
}

fn sliced_export_args(options: &[String]) -> Vec<String> {
    let mut args = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--export-3mf".to_owned(),
        "exp.3mf".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    args.extend(options.iter().cloned());
    args
}

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes))
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        } else if name == "Metadata/plate_1.json" {
            let mut json: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            if let Some(objects) = json["bbox_objects"].as_array_mut()
                && let Some(tower) = objects
                    .iter_mut()
                    .find(|object| object["name"] == "wipe_tower")
            {
                let tower = tower.as_object_mut().unwrap();
                tower.remove("area");
                tower.remove("layer_height");
            }
            *bytes = serde_json::to_vec(&json).unwrap();
        }
    }
    members
}

fn assert_successful_parity(name: &str, args: &[String], input_rel: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = run_pair(&runner, name, args, input_rel);
    assert_eq!(native.code, Some(0), "{name}: Native {:?}", native.stderr);
    assert_eq!(ares.code, Some(0), "{name}: Ares {:?}", ares.stderr);
    assert_eq!(ares.stdout, native.stdout, "{name}: stdout differs");
    assert_eq!(ares.stderr, native.stderr, "{name}: stderr differs");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native.dir.join("out/result.json")).unwrap()),
        "{name}: result.json differs"
    );
    let native_archive = native.dir.join("out/exp.3mf");
    let ares_archive = ares.dir.join("out/exp.3mf");
    compare_archive_members(
        &normalized_archive(&native_archive),
        &normalized_archive(&ares_archive),
        &ares_archive,
    );
}

#[test]
fn loaded_presets_scale_reaches_sliced_saved_export() {
    let mut options = normal_presets();
    options.push("--scale=1.2".to_owned());
    let args = sliced_export_args(&options);
    assert_successful_parity(
        "scale-lateral-two-slots",
        &args,
        "tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-two-slots-slot2.3mf",
    );
    assert_successful_parity(
        "scale-lateral-one-slot",
        &args,
        "tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-one-slot.3mf",
    );
}

#[test]
fn loaded_presets_recenter_uses_prepared_flush_matrix_for_tower_fit() {
    let args = sliced_export_args(&normal_settings_presets());
    assert_successful_parity(
        "recenter-independent-heads",
        &args,
        "tests/parity/belt-placement/independent-heads-stock.3mf",
    );
}

#[test]
fn loaded_presets_slice_all_keeps_unplated_object_in_sliced_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let name = "printcepts-object-id-missing";
    let args = sliced_export_args(&printcepts_presets());
    let input_rel = "tests/parity/3mf-import-attribute-defaults/object-id-missing.3mf";
    let (native, ares) = run_pair(&runner, name, &args, input_rel);
    assert_eq!(native.code, Some(156), "{name}: Native {:?}", native.stderr);
    assert_eq!(ares.code, Some(156), "{name}: Ares {:?}", ares.stderr);
    assert_eq!(ares.stdout, native.stdout, "{name}: stdout differs");
    assert_eq!(ares.stderr, native.stderr, "{name}: stderr differs");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native.dir.join("out/result.json")).unwrap()),
        "{name}: result.json differs"
    );
}

#[test]
fn loaded_presets_rotate_reaches_sliced_saved_export() {
    let mut options = normal_presets();
    options.push("--rotate=15".to_owned());
    let args = sliced_export_args(&options);
    assert_successful_parity(
        "rotate-lateral-two-slots",
        &args,
        "tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-two-slots-slot2.3mf",
    );
}
