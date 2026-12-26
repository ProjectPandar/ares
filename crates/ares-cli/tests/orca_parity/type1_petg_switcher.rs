use ares_core::GenerationMetadata;
use regex::Regex;
use std::io::{Cursor, Write};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const NOMINAL: [(&str, &str); 2] = [("17.478", "20.478"), ("36.978", "33.978")];

#[test]
fn petg_without_switcher_uses_nominal_entry() {
    compare(
        "petg-off",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/petg-off.3mf"),
        false,
        NOMINAL,
        "2",
    );
}

#[test]
fn petg_with_switcher_uses_stock_outward_entry() {
    compare(
        "petg-on-stock",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/petg-on-stock.3mf"),
        true,
        [("7.478", "10.478"), ("46.978", "43.978")],
        "4",
    );
}

#[test]
fn petg_with_switcher_uses_configured_outward_entry() {
    compare(
        "petg-on-small",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/petg-on-small.3mf"),
        true,
        [("15.478", "18.478"), ("38.978", "35.978")],
        "4",
    );
}

#[test]
fn petg_with_zero_offset_still_unretracts_extra_material() {
    compare(
        "petg-on-zero",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/petg-on-zero.3mf"),
        true,
        NOMINAL,
        "4",
    );
}

#[test]
fn pla_without_switcher_uses_nominal_entry() {
    compare(
        "pla-off",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/pla-off.3mf"),
        false,
        NOMINAL,
        "2",
    );
}

#[test]
fn pla_with_switcher_stays_at_nominal_entry() {
    compare(
        "pla-on",
        include_bytes!("../../../../tests/parity/type1-petg-switcher/pla-on.3mf"),
        true,
        NOMINAL,
        "2",
    );
}

#[test]
fn petg_with_switcher_clamps_outward_entry_to_bed_edge_when_interface_disabled() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf"),
        &[
            ("filament_type", serde_json::json!(["PETG", "PETG"])),
            ("enable_tower_interface_features", serde_json::json!("0")),
            ("has_filament_switcher", serde_json::json!("1")),
            (
                "filament_tower_interface_pre_extrusion_dist",
                serde_json::json!(["15", "15"]),
            ),
            ("wipe_tower_x", serde_json::json!(["2"])),
        ],
    );
    let reference = NativeCase::slice_live_with_args(
        &runner,
        &project,
        "type1-petg-switcher-bed-clamp-",
        &["--has-filament-switcher=1"],
    );
    assert!(reference.native.contains("; has_filament_switcher = 1\n"));
    assert!(
        reference
            .native
            .contains("; enable_tower_interface_features = 0\n")
    );
    assert!(reference.native.contains("\nG1 X0 Y220.534 F30000\n"));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn petg_with_switcher_on_support_caps_uses_outward_entry_when_interface_disabled() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps.3mf"),
        &[
            ("filament_type", serde_json::json!(["PETG", "PETG"])),
            ("enable_tower_interface_features", serde_json::json!("0")),
            ("has_filament_switcher", serde_json::json!("1")),
            (
                "filament_tower_interface_pre_extrusion_dist",
                serde_json::json!(["8", "8"]),
            ),
        ],
    );
    let reference = NativeCase::slice_live_with_args(
        &runner,
        &project,
        "type1-petg-switcher-support-caps-",
        &["--has-filament-switcher=1"],
    );
    assert!(reference.native.contains("; has_filament_switcher = 1\n"));
    assert!(
        reference
            .native
            .contains("; enable_tower_interface_features = 0\n")
    );
    assert!(reference.native.contains("\nG1 X9.516 Y220.449 F30000\n"));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn contact_pre_extrusion_adds_configured_length_for_pla() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps.3mf"),
        &[
            ("enable_tower_interface_features", serde_json::json!("1")),
            (
                "filament_tower_interface_pre_extrusion_dist",
                serde_json::json!(["8", "8"]),
            ),
            (
                "filament_tower_interface_pre_extrusion_length",
                serde_json::json!(["20", "20"]),
            ),
            (
                "filament_tower_interface_print_temp",
                serde_json::json!(["215", "235"]),
            ),
        ],
    );
    let reference = NativeCase::slice(&runner, &project, "type1-contact-preext-pla-");
    assert!(reference.native.contains("\nG1 Z10\nG1 E22 F1800\n"));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn contact_pre_extrusion_length_overrides_petg_switcher_extra_unretract() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps.3mf"),
        &[
            ("filament_type", serde_json::json!(["PETG", "PETG"])),
            ("enable_tower_interface_features", serde_json::json!("1")),
            ("has_filament_switcher", serde_json::json!("1")),
            (
                "filament_tower_interface_pre_extrusion_dist",
                serde_json::json!(["8", "8"]),
            ),
            (
                "filament_tower_interface_pre_extrusion_length",
                serde_json::json!(["20", "20"]),
            ),
        ],
    );
    let reference = NativeCase::slice_live_with_args(
        &runner,
        &project,
        "type1-contact-preext-petg-len20-",
        &["--has-filament-switcher=1"],
    );
    assert!(reference.native.contains("\nG1 Z10\nG1 E22 F1800\n"));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn contact_pre_extrusion_zero_length_does_not_add_petg_switcher_extra_unretract() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps.3mf"),
        &[
            ("filament_type", serde_json::json!(["PETG", "PETG"])),
            ("enable_tower_interface_features", serde_json::json!("1")),
            ("has_filament_switcher", serde_json::json!("1")),
            (
                "filament_tower_interface_pre_extrusion_dist",
                serde_json::json!(["8", "8"]),
            ),
            (
                "filament_tower_interface_pre_extrusion_length",
                serde_json::json!(["0", "0"]),
            ),
        ],
    );
    let reference = NativeCase::slice_live_with_args(
        &runner,
        &project,
        "type1-contact-preext-petg-len0-",
        &["--has-filament-switcher=1"],
    );
    assert!(reference.native.contains("\nG1 Z10\nG1 E2 F1800\n"));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn patch_settings(project: &[u8], overrides: &[(&str, serde_json::Value)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            for (key, value) in overrides {
                config[*key] = value.clone();
            }
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn compare(
    label: &str,
    project: &[u8],
    switcher: bool,
    expected_x: [(&str, &str); 2],
    expected_unretract: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let flag = u8::from(switcher);
    let option = format!("--has-filament-switcher={flag}");
    let reference = NativeCase::slice_live_with_args(
        &runner,
        project,
        &format!("type1-petg-switcher-{label}-"),
        &[&option],
    );
    let gcode = &reference.native;
    assert!(gcode.contains("; curr_bed_type = Textured PEI Plate\n"));
    assert!(gcode.contains(&format!("; has_filament_switcher = {flag}\n")));
    let bed = if label.starts_with("petg-") { 70 } else { 55 };
    assert!(
        gcode
            .lines()
            .any(|line| line.starts_with(&format!("M190 S{bed}")))
    );
    assert_wipes(gcode, expected_x, expected_unretract);
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn assert_wipes(gcode: &str, expected_x: [(&str, &str); 2], expected_unretract: &str) {
    let xy = Regex::new(r"^G1 +X([-\d.]+) +Y[-\d.]+").unwrap();
    let unretract = Regex::new(r"(?m)^G1 +E([\d.]+) +F1800$").unwrap();
    let mut sides = [0; 2];
    for block in gcode.split("; CP TOOLCHANGE START\n").skip(1) {
        let (approach, wipe) = block.split_once("; CP_TOOLCHANGE_WIPE ").unwrap();
        let entry = approach
            .lines()
            .rev()
            .filter(|line| !line.contains(" E"))
            .find_map(|line| xy.captures(line))
            .unwrap();
        let extrude = wipe
            .split_once("; WIPE_TOWER_END\n")
            .unwrap()
            .0
            .lines()
            .filter(|line| {
                line.split_whitespace().any(|word| {
                    word.strip_prefix('E')
                        .is_some_and(|e| e.parse::<f64>().is_ok_and(|e| e > 0.0))
                })
            })
            .find_map(|line| xy.captures(line))
            .unwrap();
        let side = expected_x
            .iter()
            .position(|&(a, e)| a == &entry[1] && e == &extrude[1])
            .unwrap();
        sides[side] += 1;
        assert_eq!(
            &unretract.captures_iter(approach).last().unwrap()[1],
            expected_unretract
        );
    }
    assert_eq!(sides, [25, 25]);
}
