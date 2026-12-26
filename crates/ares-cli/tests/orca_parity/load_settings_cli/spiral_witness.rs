use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{
    artifacts, golden,
    runner::{OrcaRunner, repo_root, stages},
};

pub(super) fn compare(
    label: &str,
    model: &str,
    machine_overrides: &[(&str, Value)],
    process_overrides: &[(&str, Value)],
    expected: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("spiral-witness-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut edited = Vec::new();
    for (name, overrides) in [
        ("machine", machine_overrides),
        ("process", process_overrides),
    ] {
        let path = presets.join(format!("{name}.json"));
        let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for (key, override_value) in overrides {
            value[*key] = override_value.clone();
        }
        let target = root.join(format!("{name}.json"));
        fs::write(&target, serde_json::to_vec(&value).unwrap()).unwrap();
        edited.push((name, target));
    }
    let filament = root.join("filament.json");
    fs::copy(presets.join("filament.json"), &filament).unwrap();
    let settings = edited
        .iter()
        .map(|(_, path)| path.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    let argv = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        repo_root().join(model).display().to_string(),
    ];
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
    for line in expected {
        assert!(
            native_text.lines().any(|actual| actual == *line),
            "Native missing {line:?} at {root:?}"
        );
    }
    if let Some(difference) = golden::first_difference(&native, &ares) {
        panic!("{difference}\n{root:?}");
    }
}

pub(super) fn spiral_process() -> Vec<(&'static str, Value)> {
    vec![
        ("spiral_mode", json!("1")),
        ("wall_loops", json!("1")),
        ("sparse_infill_density", json!("0%")),
        ("top_shell_layers", json!("0")),
        ("enable_support", json!("0")),
    ]
}
