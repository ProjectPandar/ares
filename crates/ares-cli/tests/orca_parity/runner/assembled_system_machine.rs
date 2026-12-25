#![cfg(target_os = "linux")]

//! A system machine file resolves its parents whether or not the assembly is arranged
//! (`OrcaSlicer.cpp:2163-2330`).

use std::{fs, path::Path};

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{CUBE, argv, compare_plates, loaded_presets, work_dir},
};

fn compare(args: &[&str], inputs: &[&Path], root: &Path, status: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let process = json!({"enable_prime_tower": "0", "enable_support": "0"});
    let [settings, filaments] = loaded_presets(root, &process);
    let presets = ["--load-settings", &settings, "--load-filaments", &filaments];
    let args = [args, &presets].concat();
    compare_plates(root, &argv(&args, inputs), &runner, status);
}

#[test]
fn assemble_list_loads_a_system_machine() {
    let root = work_dir("system-list-");
    let list = root.join("list.json");
    let object = json!({
        "path": super::repo_root().join(CUBE),
        "count": 1,
        "filaments": [1],
        "pos_x": [100],
        "pos_y": [100],
    });
    let plate = json!({"plate_name": "", "need_arrange": false, "objects": [object]});
    fs::write(&list, json!({"plates": [plate]}).to_string()).unwrap();
    let list = list.display().to_string();
    let args = ["--slice", "0", "--load-assemble-list", &list];
    compare(&args, &[], &root, 0);
}

/// The cube stays on the corner of the bed.
#[test]
fn fixed_assembly_loads_a_system_machine() {
    let root = work_dir("system-fixed-");
    let args = ["--slice", "0", "--assemble", "--arrange", "0"];
    compare(&args, &[&super::repo_root().join(CUBE)], &root, 206);
}
