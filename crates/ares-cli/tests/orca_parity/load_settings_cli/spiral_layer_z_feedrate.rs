use std::{fs, path::Path};

use crate::{
    artifacts, golden,
    runner::{OrcaRunner, repo_root, stages},
};

#[test]
fn loaded_spiral_layer_change_uses_travel_speed_z() {
    compare(&[], "travel-speed-z", "G1 Z.2 F720");
}

#[test]
fn loaded_spiral_layer_change_falls_back_to_layer_travel_speed() {
    compare(
        &[
            "--travel-speed-z",
            "0",
            "--initial-layer-travel-speed",
            "50%",
        ],
        "fallback",
        "G1 Z.2 F10500",
    );
}

fn compare(extra: &[&str], label: &str, expected_layer_change: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("spiral-layer-z-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let model = repo_root().join("tests/parity/seam-paint-spiral/k1-plain.3mf");
    let settings = format!(
        "{};{}",
        fixture.join("machine.json").display(),
        fixture.join("process.json").display()
    );
    let filament = fixture.join("filament.json");
    let mut argv = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        "--spiral-mode=1".to_owned(),
        "--wall-loops=1".to_owned(),
        "--sparse-infill-density=0%".to_owned(),
        "--top-shell-layers=0".to_owned(),
    ];
    argv.extend(extra.iter().map(|value| (*value).to_owned()));
    argv.push(model.display().to_string());

    let [native, ares] = [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(side, bin)| {
        let work = root.join(side);
        fs::create_dir_all(work.join("out")).unwrap();
        stages::run_exact_with_env(bin, argv.clone(), &[], stages::Stage::Slice, &work)
            .unwrap_or_else(|error| panic!("{side} failed at {work:?}: {error}"));
        let bytes = fs::read(work.join("out/plate_1.gcode")).unwrap();
        super::banner_normalized(&bytes)
    });
    let native_text = std::str::from_utf8(&native).unwrap();
    assert!(
        native_text
            .lines()
            .any(|line| line == expected_layer_change),
        "Native missing {expected_layer_change:?} at {root:?}"
    );
    if let Some(difference) = golden::first_difference(&native, &ares) {
        panic!("{difference}\n{root:?}");
    }
}
