#![cfg(target_os = "linux")]

//! `--slice 0 --arrange 1` of a saved project whose presets come from the command line
//! (`OrcaSlicer.cpp:5381-5384,5626-5700`).

use serde_json::{Value, json};

use super::{
    OrcaRunner,
    arranged_project_support::{TwoCubes, argv, loaded_presets, work_dir},
    sweep_cli_support::compare_cli,
};

fn arrange(name: &str, one_filament: bool, process: &Value, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let input = root.join("project.3mf");
    TwoCubes {
        source: "non-bbl.3mf",
        plain: false,
        one_filament,
        settings: json!({
            "enable_prime_tower": "1",
            "wipe_tower_x": ["90"],
            "wipe_tower_y": ["90"],
        }),
        two_plates: false,
    }
    .write(&input);
    let [settings, filaments] = loaded_presets(&root, process);
    let args: Vec<_> = ["--slice", "0", "--arrange", "1", "--load-settings"]
        .into_iter()
        .chain([settings.as_str(), "--load-filaments", filaments.as_str()])
        .chain(flags.iter().copied())
        .collect();
    compare_cli(&root, &argv(&args, &[&input]), &runner);
}

#[test]
fn saved_project_is_arranged_around_the_loaded_tower() {
    arrange("loaded-tower-", false, &json!({}), &[]);
}

#[test]
fn saved_project_is_arranged_without_a_tower() {
    let process = json!({"enable_prime_tower": "0"});
    arrange("loaded-no-tower-", true, &process, &[]);
}

#[test]
fn saved_project_is_arranged_around_a_smooth_timelapse_tower() {
    let process = json!({
        "timelapse_type": "1",
        "enable_support": "0",
        "outer_wall_filament_id": "1",
        "wipe_tower_x": ["115"],
        "wipe_tower_y": ["115"],
    });
    arrange("loaded-smooth-", true, &process, &["--enable-timelapse"]);
}

/// Each filament gets a plate of its own.
#[test]
fn saved_project_is_arranged_without_mixing_colours_on_a_plate() {
    let process = json!({"enable_prime_tower": "0", "enable_support": "0"});
    let flags = ["--allow-multicolor-oneplate=0"];
    arrange("loaded-one-colour-", false, &process, &flags);
}
