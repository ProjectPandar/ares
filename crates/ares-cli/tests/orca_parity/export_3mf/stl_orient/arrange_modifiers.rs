use std::fs;

use serde_json::{Value, json};

use super::{
    STL, ares_bin, args, artifacts_dir, compare_members, presets, route_controls, run_success,
};
use crate::case_support::direct_stl_slice::square_stl;

#[test]
fn cli_unsliced_stl_avoid_calibration_region_matches_native() {
    let Some(runner) = super::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("calibration-region.stl");
    fs::write(&model, square_stl([0.0, 0.0], 230.0, 10.0)).unwrap();
    let preset_files =
        crate::load_settings_cli::preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = preset_files[..2].join(";");
    let filament = preset_files[2..].join(";");
    let process = preset_files[1].clone();
    let mut process_config: Value = serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
    process_config["scan_first_layer"] = json!("1");
    fs::write(&process, serde_json::to_vec(&process_config).unwrap()).unwrap();

    let control = args(
        None,
        Some("1"),
        Some((&settings, &filament)),
        &[],
        &[&model],
    );
    let witness = args(
        None,
        Some("1"),
        Some((&settings, &filament)),
        &["--avoid-extrusion-cali-region=1"],
        &[&model],
    );
    let native_control = run_success(runner.bin(), &root, "native-calibration-control", &control);
    let native_witness = run_success(runner.bin(), &root, "native-calibration-witness", &witness);
    for (label, argv, expected) in [
        ("calibration-control", control, native_control),
        ("calibration-witness", witness, native_witness),
    ] {
        let actual = run_success(ares_bin(), &root, &format!("ares-{label}"), &argv);
        compare_members(&expected.0, &actual.0, &root.join(format!("ares-{label}")));
        assert_eq!(expected.1, actual.1, "{label} report at {root:?}");
        assert_eq!(expected.2, actual.2, "{label} stdout at {root:?}");
    }
}

#[test]
fn cli_unsliced_stl_multicolor_arrangement_policy_matches_native() {
    let Some(runner) = super::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("multicolor.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let second = route_controls::second_filament(&root, &filament);
    let filaments = format!("{filament};{}", second.display());
    let control = args(
        None,
        Some("1"),
        Some((&settings, &filaments)),
        &["--allow-multicolor-oneplate=1"],
        &[&model],
    );
    let witness = args(
        None,
        Some("1"),
        Some((&settings, &filaments)),
        &["--allow-multicolor-oneplate=0"],
        &[&model],
    );
    let native_control = run_success(runner.bin(), &root, "native-multicolor-control", &control);
    let native_witness = run_success(runner.bin(), &root, "native-multicolor-witness", &witness);
    for (label, argv, expected) in [
        ("multicolor-control", control, native_control),
        ("multicolor-witness", witness, native_witness),
    ] {
        let actual = run_success(ares_bin(), &root, &format!("ares-{label}"), &argv);
        compare_members(&expected.0, &actual.0, &root.join(format!("ares-{label}")));
        assert_eq!(expected.1, actual.1, "{label} report at {root:?}");
        assert_eq!(expected.2, actual.2, "{label} stdout at {root:?}");
    }
}
