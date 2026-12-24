use std::path::Path;

use project_presets_saved_export_support::{
    artifact_root, bbl_presets, compare_archive, compare_gcode, compare_output,
    compare_settings_json, fixture, native_environment, preset_args, presets, repo, run,
    unmarked_bbl_project, unmarked_project,
};

#[path = "project_presets_saved_export_support.rs"]
mod project_presets_saved_export_support;

#[test]
fn toolchange_retraction_matches_native_with_loaded_presets() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-toolchange-retraction-");
    let mut args = vec!["--slice".to_owned(), "1".to_owned()];
    args.extend(preset_args("all"));
    args.extend([
        "--arrange".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ]);
    let input = fixture();
    let native = run(&root, "native", &args, &input);
    let ares = run(&root, "ares", &args, &input);
    compare_output(&root, &native, &ares, &["out/plate_1.gcode"]);
}

#[test]
fn unmarked_export_settings_uses_explicit_presets() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-unmarked-settings-");
    let input = unmarked_project(&root, "unmarked.3mf", &fixture());
    for mode in ["all", "machine", "filament", "process"] {
        let mut args = vec!["--export-settings".to_owned(), "s.json".to_owned()];
        args.extend(preset_args(mode));
        let native = run(&root, "native", &args, &input);
        let ares = run(&root, "ares", &args, &input);
        let label = format!("{root:?} {mode}");
        assert_eq!(ares.0, native.0, "exit code {label}");
        assert_eq!(ares.1, native.1, "stdout {label}");
        assert_eq!(ares.2, native.2, "stderr {label}");
        compare_settings_json(
            Path::new(&label),
            &native.3.join("s.json"),
            &ares.3.join("s.json"),
        );
    }
}

#[test]
fn unmarked_uptodate_clears_print_compatible_printers() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-unmarked-uptodate-");
    let input = unmarked_project(
        &root,
        "single-unmarked.3mf",
        &repo().join("tests/parity/validation/load-settings-3mf/compatible-input.3mf"),
    );
    let mut args = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--uptodate".to_owned(),
        "--arrange".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    args.extend(preset_args("filament"));
    let native = run(&root, "native", &args, &input);
    let ares = run(&root, "ares", &args, &input);
    compare_output(&root, &native, &ares, &["out/plate_1.gcode"]);
}

#[test]
fn exported_project_settings_normalize_resolution() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-resolution-normalize-");
    let input = presets().join("cube10.stl");
    let args = vec![
        "--export-3mf".to_owned(),
        "x.3mf".to_owned(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            presets().join("machine.json").display(),
            presets().join("process.json").display()
        ),
    ];
    let native = run(&root, "native", &args, &input);
    let ares = run(&root, "ares", &args, &input);
    compare_output(&root, &native, &ares, &[]);
    compare_archive(&root, &native.3.join("x.3mf"), &ares.3.join("x.3mf"));
}

#[test]
fn sliced_export_propagates_recentered_placement() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-sliced-recenter-placement-");
    let input = repo().join("tests/parity/scan-unretract-comment/stock-control.3mf");
    let mut args = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--export-3mf".to_owned(),
        "x.3mf".to_owned(),
    ];
    args.extend(preset_args("all"));
    let native = run(&root, "native", &args, &input);
    let ares = run(&root, "ares", &args, &input);
    compare_output(&root, &native, &ares, &["out/plate_1.gcode"]);
    compare_archive(
        &root,
        &native.3.join("out/x.3mf"),
        &ares.3.join("out/x.3mf"),
    );
}
