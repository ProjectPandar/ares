use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
    path::PathBuf,
};

use ares_core::{
    ConfigOverrides, GenerationMetadata, SlicerContext, slice_project_plate_processed,
};
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const NAME: &str = "Subdivided Outer Walls";
pub const UUID: &str = "2dd39170-935c-4675-85f5-55e45f278af4";
pub const CAPABILITY: &str = "subdivided-outer-walls";
pub const NOMINAL_Z: [f64; 10] = [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0];
const SETTINGS: &str = "Metadata/project_settings.config";

pub fn project(selected: bool) -> Vec<u8> {
    let seed = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    let mut source = ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == SETTINGS {
            bytes = settings(&bytes, selected);
        }
        output
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn settings(source: &[u8], selected: bool) -> Vec<u8> {
    let mut settings: serde_json::Value = serde_json::from_slice(source).unwrap();
    for (key, value) in [
        ("wall_generator", "classic"),
        ("wall_loops", "2"),
        ("wall_sequence", "inner wall/outer wall"),
        ("layer_height", "0.2"),
        ("initial_layer_print_height", "0.2"),
        ("initial_layer_line_width", "0.45"),
        ("outer_wall_line_width", "0.45"),
        ("inner_wall_line_width", "0.45"),
        ("seam_position", "aligned"),
        ("elefant_foot_compensation", "0"),
        ("only_one_wall_first_layer", "0"),
        ("only_one_wall_top", "0"),
        ("detect_overhang_wall", "0"),
        ("enable_overhang_speed", "0"),
        ("top_shell_layers", "0"),
        ("bottom_shell_layers", "0"),
        ("sparse_infill_density", "0%"),
        ("enable_support", "0"),
        ("raft_layers", "0"),
        ("spiral_mode", "0"),
        ("zaa_enabled", "0"),
        ("has_scarf_joint_seam", "0"),
        ("enable_arc_fitting", "0"),
        ("use_relative_e_distances", "1"),
        (
            "machine_start_gcode",
            "G90
M83",
        ),
        ("machine_end_gcode", ""),
        ("z_offset", "0"),
    ] {
        settings[key] = json!(value);
    }
    settings["slicing_pipeline_plugin"] = if selected {
        json!([CAPABILITY])
    } else {
        json!([])
    };
    settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
    settings["print_plugin_config_overrides"] = json!("[]");
    serde_json::to_vec(&settings).unwrap()
}

pub async fn export(project: &[u8], context: SlicerContext<'_>) -> Vec<u8> {
    slice_project_plate_processed(
        project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .expect("the sample prism must slice successfully")
    .gcode
}

pub fn retain(name: &str, bytes: &[u8]) {
    if let Some(root) = std::env::var_os("ARES_SUBDIVIDED_TEST_ARTIFACTS") {
        let root = PathBuf::from(root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(name), bytes).unwrap();
    }
}
