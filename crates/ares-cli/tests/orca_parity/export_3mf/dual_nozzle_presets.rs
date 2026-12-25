//! Two-nozzle machine presets on an unsaved input. The CLI checks no nozzle
//! count before the 3MF export (`OrcaSlicer.cpp:3855-4023,4226-4284`).
use std::fs;

use super::plain_multi_support::{matches_native, plain};
use crate::{OrcaRunner, load_settings_cli::preset_files, runner::repo_root};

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

/// Filament columns, CLI overrides and preset inheritance do not depend on the
/// input's kind (`OrcaSlicer.cpp:2826-3495,3849-4023`).
#[test]
fn preset_files_compose_an_unsaved_input_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = plain();
    let files: &[(&str, &[u8])] = &[("plain.3mf", &input)];
    for printer in ["Bambu Lab H2D 0.4 nozzle", "Bambu Lab X1 Carbon 0.4 nozzle"] {
        let base = root.join(printer.split(' ').nth(2).unwrap());
        let presets = base.join("presets");
        fs::create_dir_all(&presets).unwrap();
        let paths = preset_files(&presets, "BBL", printer);
        let settings = format!("{};{}", paths[0], paths[1]);
        let one = ["--load-settings", &settings, "--load-filaments", &paths[2]];
        let pair = format!("{0};{0}", paths[2]);
        let two = ["--load-settings", &settings, "--load-filaments", &pair];
        let mut overridden = two.to_vec();
        overridden.extend(["--layer-height", "0.16", "--nozzle-temperature", "201"]);
        for (case, args) in [("one", &one[..]), ("two", &two), ("override", &overridden)] {
            matches_native(&base, &runner, case, args, files);
        }
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let installed = |path: &str| profiles.join(path).to_str().unwrap().to_owned();
    let settings = format!(
        "{};{}",
        installed("machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
        installed("process/0.20mm Standard @BBL X1C.json"),
    );
    let filament = installed("filament/Bambu PLA Basic @BBL X1C.json");
    let args = ["--load-settings", &settings, "--load-filaments", &filament];
    matches_native(root, &runner, "inherited", &args, files);
}
