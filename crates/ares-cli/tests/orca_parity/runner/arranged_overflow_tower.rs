#![cfg(target_os = "linux")]

//! Plates that the arrangement adds on the command line get no default tower position
//! (`PartPlate.cpp:6644-6647`), so `wipe_tower_x` keeps its length.

use std::fs;

use super::{
    OrcaRunner,
    arranged_project_support::{argv, work_dir},
    sweep_cli_support::compare_cli,
};
use crate::{case_support::square_stl, golden, load_settings_cli::preset_files};

fn overflow(vendor: &str, printer: &str, tower: &str, plates: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir("overflow-tower-");
    let stl = root.join("square.stl");
    fs::write(&stl, square_stl([0.0, 0.0], 90.0, 0.6)).unwrap();
    let presets = preset_files(&root, vendor, printer);
    let settings = presets[..2].join(";");
    let filaments = format!("{0};{0}", presets[2]);
    let tower = format!("--enable-prime-tower={tower}");
    let args = [
        "--slice",
        "0",
        "--arrange",
        "1",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-filament-ids=1,2",
        "--clone-objects=3,2",
        &tower,
    ];
    compare_cli(&root, &argv(&args, &[&stl, &stl]), &runner);
    for plate in 1..=plates + 1 {
        let [native, ares] = ["native", "ares"].map(|label| {
            fs::read(
                root.join(label)
                    .join(format!("cwd/out/plate_{plate}.gcode")),
            )
        });
        if plate > plates {
            assert!(native.is_err() && ares.is_err(), "more plates at {root:?}");
        } else {
            golden::compare_ordered_bytes_generator_only(&native.unwrap(), &ares.unwrap())
                .unwrap_or_else(|difference| panic!("plate {plate} at {root:?}: {difference}"));
        }
    }
}

#[test]
fn overflow_plates_keep_the_tower_list_without_a_tower() {
    overflow("Creality", "Creality Ender-3 0.4 nozzle", "0", 3);
}

#[test]
fn overflow_plates_keep_the_tower_list_with_a_tower() {
    overflow("Creality", "Creality Ender-3 0.4 nozzle", "1", 3);
}

#[test]
fn bbl_overflow_plates_keep_the_tower_list() {
    overflow("BBL", "Bambu Lab X1 Carbon 0.4 nozzle", "1", 2);
}
