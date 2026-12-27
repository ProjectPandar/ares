use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

const PERCENT_SCALARS: &[&str] = &[
    "accel_to_decel_factor",
    "adaptive_infill_interior_density",
    "bottom_surface_density",
    "bridge_density",
    "elefant_foot_layers_density",
    "fuzzy_skin_ripple_offset",
    "infill_wall_overlap",
    "initial_layer_min_bead_width",
    "internal_bridge_density",
    "ironing_flow",
    "min_bead_width",
    "min_feature_size",
    "prime_tower_infill_gap",
    "raft_first_layer_density",
    "scarf_overhang_threshold",
    "skeleton_infill_density",
    "skin_infill_density",
    "sparse_infill_density",
    "sparse_infill_smooth_factor",
    "support_ironing_flow",
    "top_bottom_infill_wall_overlap",
    "top_surface_density",
    "tree_support_top_rate",
    "wall_transition_filter_deviation",
    "wall_transition_length",
    "wipe_tower_extra_flow",
    "wipe_tower_extra_spacing",
];

const PERCENT_VECTORS: &[&str] = &[
    "filament_shrink",
    "filament_shrinkage_compensation_z",
    "retract_after_wipe",
    "retract_before_wipe",
];

const NO_BARE_SCALARS: &[&str] = &[
    "infill_combination_max_layer_height",
    "scarf_joint_speed",
    "seam_gap",
    "spiral_mode_max_xy_smoothing",
    "support_threshold_overlap",
    "wipe_speed",
];

const FLOAT_OR_PERCENT_SCALARS: &[&str] = &["max_travel_detour_distance"];

const POINT_SCALARS: &[&str] = &[
    "bed_mesh_max",
    "bed_mesh_min",
    "bed_mesh_probe_distance",
    "best_object_pos",
];

const POINT_VECTORS: &[&str] = &["printable_area", "start_end_points"];
const ENUM_VECTORS: &[&str] = &[
    "default_nozzle_volume_type",
    "extruder_type",
    "nozzle_type",
    "nozzle_volume_type",
    "overhang_fan_threshold",
    "retract_lift_enforce",
    "z_hop_types",
];
const NIL_VECTORS: &[&str] = &[
    "filament_ironing_flow",
    "filament_ironing_inset",
    "filament_ironing_spacing",
    "filament_ironing_speed",
];

fn template(hook: &str) -> String {
    let mut out = format!(";@SLICE1_{hook}@\n");
    for name in PERCENT_SCALARS {
        out.push_str(&format!(";{name}=[{name}]|{{{name}}}\n"));
    }
    for name in NO_BARE_SCALARS {
        out.push_str(&format!(";{name}=[{name}]\n"));
    }
    for name in FLOAT_OR_PERCENT_SCALARS {
        out.push_str(&format!(";{name}=[{name}]|{{{name}}}\n"));
    }
    for name in PERCENT_VECTORS {
        out.push_str(&format!(
            ";{name}=[{name}]|{{{name}[0]}}|{{{name}[current_extruder]}}|{{size({name})}}|{{is_nil({name}[0])}}\n"
        ));
    }
    for name in POINT_SCALARS {
        out.push_str(&format!(";{name}=[{name}]|{{{name}}}\n"));
    }
    for name in POINT_VECTORS.iter().chain(ENUM_VECTORS) {
        out.push_str(&format!(
            ";{name}=[{name}]|{{{name}[0]}}|{{{name}[current_extruder]}}|{{size({name})}}|{{is_nil({name}[0])}}\n"
        ));
    }
    for name in NIL_VECTORS {
        out.push_str(&format!(";{name}={{size({name})}}|{{is_nil({name}[0])}}\n"));
    }
    out.push_str("G90\nM83\n");
    out
}

#[test]
fn option_value_text_forms_match_native_in_several_hooks() {
    let project = rewrite(CONTROL, |config| {
        for hook in [
            "machine_start_gcode",
            "layer_change_gcode",
            "filament_end_gcode",
            "machine_end_gcode",
        ] {
            config[hook] = json!(encode_cstyle(&template(hook)));
        }
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, "slice1-option-values-");
    assert!(case.native.contains(";@SLICE1_machine_start_gcode@"));
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn nullable_option_vectors_match_native_in_several_hooks() {
    let project = rewrite(CONTROL, |config| {
        let mut body = String::new();
        for name in [
            "filament_ironing_flow",
            "filament_ironing_inset",
            "filament_ironing_spacing",
            "filament_ironing_speed",
        ] {
            body.push_str(&format!(";{name}={{size({name})}}|{{is_nil({name}[0])}}\n"));
        }
        body.push_str(
            ";filament_retract_length_nc=[filament_retract_length_nc]|{filament_retract_length_nc[0]}|{size(filament_retract_length_nc)}|{is_nil(filament_retract_length_nc[0])}\n",
        );
        body.push_str("G90\nM83\n");
        let encoded = encode_cstyle(&body);
        for hook in [
            "machine_start_gcode",
            "layer_change_gcode",
            "machine_end_gcode",
        ] {
            config[hook] = json!(encoded);
        }
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, "slice1-nullable-");
    assert!(case.native.contains(";filament_ironing_flow="));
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
