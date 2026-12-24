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

#[test]
fn bbl_explicit_filament_refreshes_retained_presets() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-bbl-filament-refresh-");
    let input = repo().join("tests/parity/scan-unretract-comment/stock-control.3mf");
    let machine = repo()
        .join("target/resources/profiles/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json")
        .display()
        .to_string();
    let args = vec![
        "--export-settings".to_owned(),
        "s.json".to_owned(),
        "--load-settings".to_owned(),
        machine,
    ];
    let native = run(&root, "native", &args, &input);
    let ares = run(&root, "ares", &args, &input);
    let label = format!("{root:?} bbl-machine-refresh");
    assert_eq!(ares.0, native.0, "exit code {label}");
    assert_eq!(ares.1, native.1, "stdout {label}");
    assert_eq!(ares.2, native.2, "stderr {label}");
    compare_settings_json(
        Path::new(&label),
        &native.3.join("s.json"),
        &ares.3.join("s.json"),
    );
}

#[test]
fn bbl_filament_only_refresh_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-bbl-filament-only-");
    let input = repo().join("tests/parity/scan-unretract-comment/stock-control.3mf");
    for action in ["set", "e3", "slice", "up"] {
        let mut args: Vec<String> = match action {
            "set" => vec!["--export-settings".into(), "s.json".into()],
            "e3" => vec!["--export-3mf".into(), "x.3mf".into()],
            "slice" => vec![
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                "out".into(),
            ],
            _ => vec![
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                "out".into(),
                "--uptodate".into(),
            ],
        };
        args.extend(preset_args("filament"));
        let native = run(&root, "native", &args, &input);
        let ares = run(&root, "ares", &args, &input);
        let label = format!("{root:?} bbl-fil-{action}");
        assert_eq!(ares.0, native.0, "exit {label}");
        assert_eq!(ares.1, native.1, "stdout {label}");
        assert_eq!(ares.2, native.2, "stderr {label}");
        match action {
            "set" => compare_settings_json(
                Path::new(&label),
                &native.3.join("s.json"),
                &ares.3.join("s.json"),
            ),
            "e3" => compare_archive(
                Path::new(&label),
                &native.3.join("x.3mf"),
                &ares.3.join("x.3mf"),
            ),
            _ => compare_gcode(
                Path::new(&label),
                &native.3.join("out/plate_1.gcode"),
                &ares.3.join("out/plate_1.gcode"),
            ),
        }
    }
}

#[test]
fn bbl_variant_layout_matches_native_for_x1c_and_h2d() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("w35-bbl-variant-layout-");
    let two = repo().join("tests/parity/interface-shells/two-region-prism.3mf");
    let h2c = repo().join("tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
    let categories = unmarked_bbl_project(
        &root,
        "unmarked-categories.3mf",
        &repo().join("tests/parity/bbl-type1-tower/two-categories.3mf"),
    );
    let mut x1_one = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--export-3mf".to_owned(),
        "x.3mf".to_owned(),
    ];
    x1_one.extend(bbl_presets("x1", 1));
    let native = run(&root, "native", &x1_one, &two);
    let ares = run(&root, "ares", &x1_one, &two);
    let label = format!("{root:?} x1-one-slice");
    assert_eq!(ares.0, native.0, "exit {label}");
    assert_eq!(ares.1, native.1, "stdout {label}");
    assert_eq!(ares.2, native.2, "stderr {label}");
    compare_gcode(
        Path::new(&label),
        &native.3.join("out/plate_1.gcode"),
        &ares.3.join("out/plate_1.gcode"),
    );
    compare_archive(
        Path::new(&label),
        &native.3.join("out/x.3mf"),
        &ares.3.join("out/x.3mf"),
    );
    let cases = [
        ("x1-two-up", two.clone(), "x1", 2, "up"),
        ("h2d-one-slice", two.clone(), "h2d", 1, "fil"),
        ("h2d-two-e3", h2c.clone(), "h2d", 2, "e3"),
    ];
    for (name, input, printer, count, action) in cases {
        let mut args: Vec<String> = match action {
            "up" => vec![
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                "out".into(),
                "--uptodate".into(),
            ],
            "fil" => vec![
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                "out".into(),
            ],
            _ => vec!["--export-3mf".into(), "x.3mf".into()],
        };
        if action == "fil" {
            args.extend(["--load-filaments".into(), {
                let all = bbl_presets(printer, count);
                all[all.len() - 1].clone()
            }]);
        } else {
            args.extend(bbl_presets(printer, count));
        }
        let native = run(&root, "native", &args, &input);
        let ares = run(&root, "ares", &args, &input);
        let label = format!("{root:?} {name}");
        assert_eq!(ares.0, native.0, "exit {label}");
        assert_eq!(ares.1, native.1, "stdout {label}");
        assert_eq!(ares.2, native.2, "stderr {label}");
        if action == "e3" {
            compare_archive(&root, &native.3.join("x.3mf"), &ares.3.join("x.3mf"));
        } else {
            compare_gcode(
                Path::new(&label),
                &native.3.join("out/plate_1.gcode"),
                &ares.3.join("out/plate_1.gcode"),
            );
        }
    }
    let root_res = repo().join("target/resources/profiles/Creality");
    let filament = root_res
        .join("filament/Generic PLA @Creality.json")
        .display()
        .to_string();
    let ender_args = vec![
        "--uptodate".to_owned(),
        "--export-3mf".to_owned(),
        "x.3mf".to_owned(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            root_res
                .join("machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            root_res
                .join("process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        format!("{filament};{filament}"),
    ];
    for (name, filament) in [
        ("cat-h2d-fil", "Bambu PLA Basic @BBL H2D.json"),
        ("cat-x1-fil", "Bambu PLA Basic @BBL X1C.json"),
    ] {
        let filament = repo()
            .join("target/resources/profiles/BBL/filament")
            .join(filament)
            .display()
            .to_string();
        let args = vec![
            "--export-settings".to_owned(),
            "s.json".to_owned(),
            "--load-filaments".to_owned(),
            filament,
        ];
        let native = run(&root, "native", &args, &categories);
        let ares = run(&root, "ares", &args, &categories);
        let label = format!("{root:?} {name}");
        assert_eq!(ares.0, native.0, "exit {label}");
        assert_eq!(ares.1, native.1, "stdout {label}");
        assert_eq!(ares.2, native.2, "stderr {label}");
        compare_settings_json(
            Path::new(&label),
            &native.3.join("s.json"),
            &ares.3.join("s.json"),
        );
    }
    let native = run(&root, "native", &ender_args, &categories);
    let ares = run(&root, "ares", &ender_args, &categories);
    let label = format!("{root:?} ender-two-upe3");
    assert_eq!(ares.0, native.0, "exit {label}");
    assert_eq!(ares.1, native.1, "stdout {label}");
    assert_eq!(ares.2, native.2, "stderr {label}");
    compare_archive(
        Path::new(&label),
        &native.3.join("x.3mf"),
        &ares.3.join("x.3mf"),
    );
}
