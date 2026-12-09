use super::{OrcaRunner, VendorProfiles, export};
use crate::{
    golden,
    runner::{CaseInputs, application, repo_root},
};
use serde_json::{Map, json};
use std::fs;

#[test]
fn stock_prusa_miniis_preserves_overhang_reverse_and_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "Prusa").unwrap();
    let selection = crate::select_printer(&profiles, "Prusa", "Prusa MINIIS 0.25 nozzle").unwrap();
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo_root().join("tests/parity/cube10.stl"),
    )
    .unwrap();
    for (key, value) in [
        ("wall_generator", "arachne"),
        ("overhang_reverse", "1"),
        ("overhang_reverse_threshold", "50%"),
        ("detect_overhang_wall", "1"),
    ] {
        application::verify_value(&exported.project, key, &json!(value)).unwrap();
    }
    let outcome = crate::compare_exported(&runner, &exported);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}

#[test]
fn stock_kobra3_max_preserves_first_layer_bounds_and_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Anycubic",
    )
    .unwrap();
    let selection =
        crate::select_printer(&profiles, "Anycubic", "Anycubic Kobra 3 Max 0.4 nozzle").unwrap();
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo_root().join("tests/parity/cube10.stl"),
    )
    .unwrap();
    application::verify_value(&exported.project, "skirt_loops", &json!("0")).unwrap();
    application::verify_value(&exported.project, "skirt_height", &json!("1")).unwrap();
    let outcome = crate::compare_exported(&runner, &exported);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}

#[test]
fn stock_ender3_preserves_thin_walls_and_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Creality",
    )
    .unwrap();
    let selection =
        crate::select_printer(&profiles, "Creality", "Creality Ender-3 0.4 nozzle").unwrap();
    let process = profiles.process(&selection.process).unwrap();
    assert_eq!(process["detect_thin_wall"], json!("1"));
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo_root().join("tests/parity/cube10.stl"),
    )
    .unwrap();
    application::verify_value(&exported.project, "detect_thin_wall", &json!("1")).unwrap();
    let outcome = crate::compare_exported(&runner, &exported);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}

#[test]
fn stock_kinarb_1hb_tree_slim_feature_plate_matches_native_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "Pragostroj").unwrap();
    let selection =
        crate::select_printer(&profiles, "Pragostroj", "KINARB 1HB 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let process = profiles.process(&selection.process).unwrap();
    let filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut overrides = Map::new();
    overrides.insert("enable_support".to_owned(), json!("1"));
    let exported = runner
        .export_case(
            &CaseInputs {
                label: "stock/Pragostroj/KINARB 1HB 0.4 nozzle/tree-slim-feature-plate",
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &overrides,
            &repo.join("tests/parity/pragostroj-tree-hole-propagation/feature-plate.stl"),
        )
        .unwrap();
    application::verify_value(&exported.project, "enable_support", &json!("1")).unwrap();
    let case = runner.slice_case(&exported).unwrap();
    let outcome = crate::compare_case(&case);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}

fn compare_stock_cli(vendor: &str, printer: &str, process: &str, filament: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selected = crate::select_printer(&profiles, vendor, printer).unwrap();
    assert_eq!(selected.process, process);
    assert_eq!(selected.filaments, [filament]);
    let exported = export(
        &runner,
        &profiles,
        &selected,
        &repo.join("tests/parity/cube10.stl"),
    )
    .unwrap();
    let native = runner.slice_case(&exported).unwrap();
    let artifacts = tempfile::Builder::new()
        .prefix("stock-cli-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = artifacts.join("input.3mf");
    let output = artifacts.join("ares.gcode");
    fs::write(&project, &exported.project).unwrap();
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&project)
        .output()
        .unwrap();
    fs::write(artifacts.join("ares.stdout"), &cli.stdout).unwrap();
    fs::write(artifacts.join("ares.stderr"), &cli.stderr).unwrap();
    fs::write(artifacts.join("native.gcode"), &native.reference).unwrap();
    assert!(cli.status.success(), "CLI at {:?}: {}", output, cli.status);
    golden::compare_ordered_bytes_generator_only(&native.reference, &fs::read(&output).unwrap())
        .unwrap_or_else(|difference| panic!("{printer} at {output:?}: {difference}"));
    eprintln!("{printer}: compared complete CLI output at {output:?}");
}

#[test]
fn stock_benfab_450_resolves_pla_and_matches_native_cube_gcode() {
    compare_stock_cli(
        "BenFab",
        "BenFab 450 0.4 nozzle",
        "0.20mm Standard @BenFab 450 0.4 nozzle",
        "Generic PLA @System",
    );
}

#[test]
fn stock_benfab_450_1_0_matches_native_cube_gcode() {
    compare_stock_cli(
        "BenFab",
        "BenFab 450 1.0 nozzle",
        "0.50mm Standard @BenFab 450 1.0 nozzle",
        "Generic PLA @System",
    );
}

#[test]
fn stock_prusa_core_one_indx_4t_hf_0_4_matches_native_cube_gcode() {
    compare_stock_cli(
        "Prusa",
        "Prusa CORE One INDX 4T HF 0.4 nozzle",
        "0.20mm Balanced @Prusa CORE One INDX HF 0.4",
        "Generic PLA @Prusa CORE One INDX",
    );
}

#[test]
fn stock_kinarb_2hb_preserves_custom_gcode_and_matches_native_cube_gcode() {
    compare_stock_cli(
        "Pragostroj",
        "KINARB 2HB 0.4 nozzle",
        "0.2mm Draft @Pragostroj 0.4",
        "Fillamentum PLA Concret Grey @Pragostroj 330 AWD 0.4 nozzle",
    );
}

#[test]
fn stock_kinarb_2hb_0_5_matches_native_cube_gcode() {
    compare_stock_cli(
        "Pragostroj",
        "KINARB 2HB 0.5 nozzle",
        "0.25mm Draft @Pragostroj 0.5",
        "Fillamentum PLA Concret Grey @Pragostroj 330 AWD 0.4 nozzle",
    );
}

#[test]
fn stock_kinarb_2hb_1_6_matches_native_cube_gcode() {
    compare_stock_cli(
        "Pragostroj",
        "KINARB 2HB 1.6 nozzle",
        "0.8mm Draft @Pragostroj 1.6",
        "Fillamentum PLA Concret Grey @Pragostroj 330 AWD 0.4 nozzle",
    );
}

#[test]
fn stock_prusa_core_one_indx_8t_hf_0_4_matches_native_cube_gcode() {
    compare_stock_cli(
        "Prusa",
        "Prusa CORE One INDX 8T HF 0.4 nozzle",
        "0.20mm Balanced @Prusa CORE One INDX HF 0.4",
        "Generic PLA @Prusa CORE One INDX",
    );
}

#[test]
fn stock_creator_5_pro_resolves_hs_pla_and_matches_native_cube_gcode() {
    compare_stock_cli(
        "Flashforge",
        "Flashforge Creator 5 Pro 0.4 nozzle",
        "0.20mm Standard @FF C5",
        "Flashforge HS PLA @FF C5P",
    );
}

#[test]
fn stock_eryone_er20_resolves_system_pla_and_matches_native_cube_gcode() {
    compare_stock_cli(
        "Eryone",
        "Eryone ER20 0.4 nozzle",
        "0.20mm Standard @Eryone ER20",
        "3D-Fuel Standard PLA @System",
    );
}
