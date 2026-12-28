use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;

use super::super::input::settings_variant;
use super::{OrcaRunner, PROJECT, TWO_FILAMENT_PROJECT};
use crate::runner::{application, profile_entry::plater_archive::rewrite_archive, stages};

const THIRTEEN_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf"
));

const NO_VALID_NOZZLE: &str = "No valid nozzle found. Please check nozzle count.";

struct Witness {
    label: &'static str,
    source: &'static [u8],
    maxima: [&'static str; 2],
}

const H2C: Witness = Witness {
    label: "h2c",
    source: PROJECT,
    maxima: ["1", "6"],
};
const NO_RACK: Witness = Witness {
    label: "no-rack",
    source: TWO_FILAMENT_PROJECT,
    maxima: ["1", "1"],
};

#[test]
fn empty_nozzle_inventory_on_h2c_dual_head_matches_native() {
    compare_rejection(&H2C);
}

#[test]
fn empty_nozzle_inventory_on_no_rack_dual_head_matches_native() {
    compare_rejection(&NO_RACK);
}

fn compare_rejection(witness: &Witness) {
    let project = settings_variant(
        witness.source,
        json!({
            "extruder_max_nozzle_count": witness.maxima,
            "extruder_nozzle_stats": ["Standard#0", "Standard#0"],
        })
        .as_object()
        .unwrap(),
    );
    let error = compare_slicing_failure(
        &project,
        &format!("h2c-empty-inventory-{}-", witness.label),
        NO_VALID_NOZZLE,
    );
    assert!(matches!(
        error,
        SliceError::Slicing {
            message,
            plate_index: 1,
            ..
        } if message == NO_VALID_NOZZLE
    ));
}

pub(super) fn compare_slicing_failure(
    project: &[u8],
    prefix: &str,
    expected_message: &str,
) -> SliceError {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let out = root.join("native");
    fs::write(&input, project).unwrap();
    fs::create_dir(&out).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            "1".into(),
            "--outputdir".into(),
            out.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(if cfg!(unix) { 156 } else { -100 }));
    assert_eq!(native.stdout, b"run found error, return -100, exit...\n");
    assert_eq!(native.stderr, format!("{expected_message}\n").as_bytes());
    assert!(!out.join("plate_1.gcode").exists());

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let output = root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(
        root.join("ares.api.error"),
        format!("{:?}\n", api.as_ref().err()),
    )
    .unwrap();
    fs::write(
        root.join("ares.cli.exit"),
        format!("{:?}\n", cli.status.code()),
    )
    .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(!output.exists());
    assert_eq!(cli.status.code(), native.code, "{root:?}");
    assert_eq!(cli.stdout, native.stdout);
    assert_eq!(cli.stderr, native.stderr);
    let error = api.expect_err("slicing must fail");
    assert_eq!(error.to_string(), expected_message, "{root:?}");
    error
}

#[test]
fn grouping_nozzle_error_precedes_empty_ams_error() {
    let project = settings_variant(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/x2d_pla_three_filaments_outside_absolute_gap.3mf"
        )),
        json!({
            "extruder_nozzle_stats": ["TPU High Flow#1", "Standard#0"],
            "extruder_max_nozzle_count": ["2", "5"],
            "filament_map_mode": "Auto For Match",
            "prime_tower_skip_points": "0",
        })
        .as_object()
        .unwrap(),
    );
    compare_slicing_failure(
        &project,
        "grouping-nozzle-before-empty-ams-",
        NO_VALID_NOZZLE,
    );
}

#[test]
fn grouping_empty_ams_error_precedes_matrix_size_error() {
    let project = rewrite_archive(THIRTEEN_PROJECT, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: serde_json::Value = serde_json::from_str(text).unwrap();
            settings["prime_volume_mode"] = json!("Fast");
            settings["filament_map_mode"] = json!("Auto For Match");
            settings["prime_tower_skip_points"] = json!("0");
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" => Some(text.replace(
            r#"<metadata key="filament_map_mode" value="Auto For Flush" />"#,
            r#"<metadata key="filament_map_mode" value="Auto For Match" />"#,
        )),
        _ => None,
    });
    compare_slicing_failure(
        &project,
        "grouping-empty-ams-before-matrix-",
        "Empty ams filament in For-Match mode.",
    );
}

#[test]
fn nozzle_manual_empty_group_checks_auto_nozzle_inventory() {
    let project = settings_variant(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf"
        )),
        json!({
            "filament_map_mode": "Nozzle Manual",
            "extruder_nozzle_stats": ["TPU High Flow#1", "Extra High Flow#1"],
            "prime_tower_skip_points": "0",
        })
        .as_object()
        .unwrap(),
    );
    compare_slicing_failure(
        &project,
        "nozzle-manual-empty-group-nozzle-",
        NO_VALID_NOZZLE,
    );
}

#[test]
fn nozzle_manual_empty_group_refreshes_maps_after_machine_start() {
    let source = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf"
    ));
    let updates = [
        ("nozzle_volume_type", json!(["Hybrid", "Hybrid"])),
        (
            "extruder_nozzle_stats",
            json!(["Extra High Flow#1", "High Flow#1"]),
        ),
        ("extruder_max_nozzle_count", json!(["5", "5"])),
        ("extruder_ams_count", json!(["1#3|4#2", ""])),
        ("print_sequence", json!("by object")),
        ("outer_wall_filament_id", json!("1")),
        ("support_filament", json!("2")),
        ("support_interface_filament", json!("2")),
        ("first_layer_print_sequence", json!(["3", "2", "1"])),
        (
            "other_layers_print_sequence",
            json!(["2", "3", "2", "1", "3"]),
        ),
        ("other_layers_print_sequence_nums", json!("1")),
        ("filament_map_mode", json!("Nozzle Manual")),
        ("prime_tower_skip_points", json!("0")),
    ];
    let project = rewrite_archive(source, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: serde_json::Value = serde_json::from_str(text).unwrap();
            for (key, value) in &updates {
                settings[*key] = value.clone();
            }
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" => Some(
            text.replace(
                r#"<metadata key="filament_map_mode" value="Manual" />"#,
                r#"<metadata key="filament_map_mode" value="Nozzle Manual" />"#,
            )
            .replace(
                r#"<metadata key="first_layer_print_sequence" value="1 2 3" />"#,
                r#"<metadata key="first_layer_print_sequence" value="3 2 1" />"#,
            )
            .replace(
                r#"<metadata key="other_layers_print_sequence" value="2 6 1 3 2" />"#,
                r#"<metadata key="other_layers_print_sequence" value="2 3 2 1 3" />"#,
            ),
        ),
        _ => None,
    });
    let message = "Failed to generate G-code for invalid custom G-code.\n\n\
        change_filament_gcode Parsing error at line 82: Indexing an empty vector variable\n\
        M620.10 R{retract_length_toolchange[filament_map[next_extruder]-1]}\n\
        \x20                                   ^\n\n\
        Please check the custom G-code or use the default custom G-code.";
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = tempfile::Builder::new()
        .prefix("nozzle-manual-empty-group-template-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let out = root.join("native");
    fs::write(&input, project).unwrap();
    fs::create_dir(&out).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            out.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(if cfg!(unix) { 156 } else { -100 }));
    assert_eq!(native.stdout, b"run found error, return -100, exit...\n");
    assert_eq!(native.stderr, format!("{message}\n").as_bytes());
    assert!(!out.join("plate_1.gcode").exists());
    let ares_out = root.join("ares.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&ares_out)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("ares.stderr"), &cli.stderr).unwrap();
    assert_eq!(cli.status.code(), native.code, "{root:?}");
    assert_eq!(cli.stdout, native.stdout);
    assert_eq!(cli.stderr, native.stderr);
    assert!(!ares_out.exists());
}
