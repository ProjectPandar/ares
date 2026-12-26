use std::{
    fs,
    io::{Cursor, Read},
};

use serde_json::json;
use zip::ZipArchive;

use super::{OrcaRunner, ProjectPatch, mutate_control_3mf, normalized_result_json, run_both};

fn read_zip_member(path: &std::path::Path, member: &str) -> String {
    let bytes = fs::read(path).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entry = archive.by_name(member).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}

fn assert_export_3mf_model_settings_parity(label: &str, patch: ProjectPatch<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = mutate_control_3mf(patch);
    let (native, ares) = run_both(&runner, label, &input, |input, out| {
        vec![
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            "--export-3mf".to_owned(),
            "exported.3mf".to_owned(),
            input.to_str().unwrap().to_owned(),
        ]
    });
    assert_eq!(
        native.output.status.code(),
        Some(0),
        "native failed for {label}: {}",
        String::from_utf8_lossy(&native.output.stderr)
    );
    assert_eq!(
        ares.output.status.code(),
        native.output.status.code(),
        "exit code mismatch for {label}:\nNative stderr:\n{}\nAres stderr:\n{}",
        String::from_utf8_lossy(&native.output.stderr),
        String::from_utf8_lossy(&ares.output.stderr),
    );
    assert_eq!(
        normalized_result_json(&ares.out_dir),
        normalized_result_json(&native.out_dir),
        "result.json mismatch for {label}"
    );
    let native_xml = read_zip_member(
        &native.out_dir.join("exported.3mf"),
        "Metadata/model_settings.config",
    );
    let ares_xml = read_zip_member(
        &ares.out_dir.join("exported.3mf"),
        "Metadata/model_settings.config",
    );
    assert_eq!(
        ares_xml, native_xml,
        "Metadata/model_settings.config mismatch for {label}"
    );
}

#[test]
fn object_model_settings_migrates_ixex_keys_to_imex() {
    assert_export_3mf_model_settings_parity(
        "s4-obj-ixex-to-imex",
        ProjectPatch {
            object_metadata: &[
                ("is_ixex", "1"),
                ("ixex_carriage_width_x", "18"),
                ("ixex_carriage_width_y", "24"),
                ("ixex_gantry_count", "2"),
                ("ixex_mode_names", "Mirror"),
            ],
            ..Default::default()
        },
    );
}

#[test]
fn part_model_settings_migrates_ixex_keys_to_imex() {
    assert_export_3mf_model_settings_parity(
        "s4-part-ixex-to-imex",
        ProjectPatch {
            part_metadata: &[
                ("is_ixex", "1"),
                ("ixex_carriage_width_x", "18"),
                ("ixex_carriage_width_y", "24"),
            ],
            ..Default::default()
        },
    );
}

#[test]
fn slice_options_drops_retired_obsolete_keys() {
    let raw = json!({
        "silent_mode": "1",
        "anisotropic_surfaces": "1",
        "belt_slice_rotation_global": "1",
        "preslice_remap_x": "1",
        "preslice_remap_y": "1",
        "preslice_remap_z": "1",
        "preslice_remap_global": "1",
        "belt_support_z_offset_mode": "1",
        "first_layer_plane": "1",
        "first_layer_plane_offset": "1",
        "belt_preslice_global": "1",
        "gcode_back_transform": "1",
        "belt_support_floor_mode": "1",
        "first_layer_plane_thickness": "1",
        "wall_loops": "3"
    });
    let options: ares_core::SliceOptions = serde_json::from_value(raw).unwrap();
    assert_eq!(options.values().len(), 1);
    assert_eq!(options.values().get("wall_loops"), Some(&json!("3")));
}
