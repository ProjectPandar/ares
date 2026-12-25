//! Two-nozzle machine presets on an unsaved input. The CLI checks no nozzle
//! count before the 3MF export (`OrcaSlicer.cpp:3855-4023,4226-4284`).
use std::fs;

use super::plain_multi_support::{matches_native, plain};
use crate::{OrcaRunner, load_settings_cli::preset_files};

#[test]
fn dual_nozzle_presets_export_an_unsaved_input_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let presets = root.join("presets");
    fs::create_dir_all(&presets).unwrap();
    let paths = preset_files(&presets, "BBL", "Bambu Lab H2D 0.4 nozzle");
    let settings = format!("{};{}", paths[0], paths[1]);
    let input = plain();
    for (case, args) in [
        ("machine", &["--load-settings", &paths[0]][..]),
        ("machine-process", &["--load-settings", &settings]),
    ] {
        matches_native(root, &runner, case, args, &[("plain.3mf", &input)]);
    }
}
