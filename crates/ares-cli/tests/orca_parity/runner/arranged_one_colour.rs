#![cfg(target_os = "linux")]

//! `--allow-multicolor-oneplate 0` with loaded presets reaches the arrangement of a selected plate
//! and of a 3MF from another application (`OrcaSlicer.cpp:5965`).

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{TwoCubes, argv, compare_plates, loaded_presets, work_dir},
};

fn one_colour(name: &str, plain: bool, extra: &[&str], status: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let input = root.join("project.3mf");
    TwoCubes {
        source: "non-bbl.3mf",
        plain,
        one_filament: false,
        settings: json!({}),
        two_plates: false,
    }
    .write(&input);
    let process = json!({"enable_prime_tower": "0", "enable_support": "0"});
    let [settings, filaments] = loaded_presets(&root, &process);
    let mut args = extra.to_vec();
    args.extend([
        "--allow-multicolor-oneplate=0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ]);
    compare_plates(&root, &argv(&args, &[&input]), &runner, status);
}

/// The second colour does not fit on the selected plate.
#[test]
fn selected_plate_keeps_one_colour() {
    one_colour(
        "one-colour-plate-",
        false,
        &["--slice", "1", "--arrange", "1"],
        235,
    );
}

#[test]
fn plain_project_gets_a_plate_for_each_colour() {
    one_colour(
        "one-colour-plain-",
        true,
        &["--slice", "0", "--arrange", "1"],
        0,
    );
}

/// Repeating a multi-colour plate restores the original when one colour per plate fails (`:6111-6167`).
#[test]
fn repeated_multicolor_plate_restores_original_when_one_colour_fails() {
    one_colour(
        "one-colour-repeat-",
        false,
        &["--slice", "1", "--repetitions", "2"],
        0,
    );
}
