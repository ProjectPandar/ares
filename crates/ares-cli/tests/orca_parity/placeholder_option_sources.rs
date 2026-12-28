use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");
const ACROSS_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/saved-many-plates/across-plate-border.3mf");
const BELT_COMPATIBLE: &[u8] =
    include_bytes!("../../../../tests/parity/belt-brim-fallback/auto-brim-adaptive-pa.3mf");
const SCALED_FLUSH: &[u8] =
    include_bytes!("../../../../tests/parity/ordered-brim-owner/plate2-tower-brim.3mf");
const SAVED_HOST: &[u8] =
    include_bytes!("../../../../tests/parity/saved-many-plates/two-objects.3mf");

const SCALAR_KEYS: &[&str] = &[
    "farthest_point_timelapse",
    "imex_carriage_margin",
    "imex_firmware_managed_zones",
    "imex_gantry_count",
    "imex_nozzle_clearance_x",
    "imex_nozzle_clearance_y",
    "imex_parallel_mode",
    "imex_tool_layout",
    "imex_tools_per_gantry",
    "imex_viz_theme",
    "is_imex",
    "prime_volume_mode",
    "support_fast_purge_mode",
];

const VECTOR_KEYS: &[&str] = &[
    "filament_extruder_compatibility",
    "filament_flush_temp_fast",
    "flush_multiplier_fast",
    "deretract_speed_extruder_change",
    "extruder_colour",
    "filament_map_2",
    "flush_volumes_matrix",
];

fn vector_line(name: &str) -> String {
    format!(";{name}=[{name}]|{{{name}[0]}}|{{size({name})}}|{{is_nil({name}[0])}}\n")
}

fn hooks_template(extra: &str) -> String {
    let mut body = String::new();
    for name in SCALAR_KEYS {
        body.push_str(&format!(";{name}=[{name}]|{{{name}}}\n"));
    }
    for name in VECTOR_KEYS {
        body.push_str(&vector_line(name));
    }
    for name in [
        "imex_mode_active_tools",
        "imex_mode_gcodes",
        "imex_mode_names",
    ] {
        body.push_str(&format!(";{name}={{size({name})}}\n"));
    }
    body.push_str(extra);
    body.push_str("G90\nM83\n");
    body
}

#[test]
fn option_sources_match_native_in_several_hooks() {
    let body = hooks_template("");
    let encoded = encode_cstyle(&body);
    let project = rewrite(CONTROL, |config| {
        for hook in [
            "machine_start_gcode",
            "layer_change_gcode",
            "machine_end_gcode",
        ] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice2-sources-");
}

#[test]
fn compatible_printers_empty_vector_matches_native() {
    let body = ";compatible_printers={size(compatible_printers)}\nG90\nM83\n";
    let encoded = encode_cstyle(body);
    let project = rewrite(BELT_COMPATIBLE, |config| {
        for hook in ["machine_start_gcode", "machine_end_gcode"] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice2-compatible-printers-");
}

#[test]
fn wipe_tower_positions_use_unpadded_full_config_like_native() {
    let body = ";wipe_tower_x=[wipe_tower_x]|{wipe_tower_x[0]}|{size(wipe_tower_x)}\n\
                ;wipe_tower_y=[wipe_tower_y]|{wipe_tower_y[0]}|{size(wipe_tower_y)}\nG90\nM83\n";
    let encoded = encode_cstyle(body);
    let project = rewrite(ACROSS_PLATES, |config| {
        for hook in ["machine_start_gcode", "layer_change_gcode"] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice2-wipe-tower-");
}

#[test]
fn saved_print_host_stays_in_slice_config_like_native() {
    let body = ";print_host={print_host}\nG90\nM83\n";
    let encoded = encode_cstyle(body);
    let project = rewrite(SAVED_HOST, |config| {
        config["print_host"] = json!("http://saved.invalid:7125");
        for hook in ["machine_start_gcode", "machine_end_gcode"] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice2-print-host-");
}

#[test]
fn flush_volumes_matrix_uses_unscaled_full_config_like_native() {
    let body = ";flush_volumes_matrix=[flush_volumes_matrix]|{flush_volumes_matrix[0]}|{size(flush_volumes_matrix)}\nG90\nM83\n";
    let encoded = encode_cstyle(body);
    let project = rewrite(SCALED_FLUSH, |config| {
        for hook in ["machine_start_gcode", "layer_change_gcode"] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice2-flush-matrix-");
}

fn compare(project: &[u8], label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, label);
    assert!(!case.native.is_empty());
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn encode_cstyle(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
