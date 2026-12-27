use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use std::process::Command;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");
const BY_OBJECT: &[u8] =
    include_bytes!("../../../../tests/parity/byobject-owner-brim/combined.3mf");
const NOZZLES: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");
const IDEX: &[u8] =
    include_bytes!("../../../../tests/parity/imex-plate-routing/idex-copy-firmware.3mf");
const FILAMENT_SLOTS: &[u8] =
    include_bytes!("../../../../tests/parity/pre-external-wipe/single-off-threshold02.3mf");
const UNNAMED: &[u8] =
    include_bytes!("../../../../tests/parity/export-stl-saved-project/saved-unnamed-obj.3mf");

#[test]
fn missing_runtime_placeholders_match_native() {
    let body = ";bbl_bed_temperature_gcode=[bbl_bed_temperature_gcode]|{bbl_bed_temperature_gcode}\n\
                ;bed_temperature_initial_layer_vector=[bed_temperature_initial_layer_vector]|{bed_temperature_initial_layer_vector}\n\
                ;enable_high_low_temp_mix=[enable_high_low_temp_mix]|{enable_high_low_temp_mix}\nG90\nM83\n";
    let project = rewrite(CONTROL, |config| {
        let encoded = encode_cstyle(body);
        for hook in ["machine_start_gcode", "machine_end_gcode"] {
            config[hook] = json!(encoded);
        }
    });
    compare(&project, "slice3-runtime-missing-");
}

#[test]
fn by_object_total_layer_count_matches_native() {
    let body = ";total_layer_count=[total_layer_count]|{total_layer_count}\nG90\nM83\n";
    let project = rewrite(BY_OBJECT, |config| {
        let encoded = encode_cstyle(body);
        config["change_extrusion_role_gcode"] = json!(encoded);
        config["machine_start_gcode"] = json!(encoded);
        config["machine_end_gcode"] = json!(encoded);
    });
    compare(&project, "slice3-by-object-layers-");
}

#[test]
fn nozzle_diameters_and_first_layer_bounds_match_native() {
    let nozzle_body = ";nozzle_diameter_at_nozzle_id=[nozzle_diameter_at_nozzle_id]|{nozzle_diameter_at_nozzle_id[0]}|{size(nozzle_diameter_at_nozzle_id)}\nG90\nM83\n";
    let nozzle_project = rewrite(NOZZLES, |config| {
        config["machine_start_gcode"] = json!(encode_cstyle(nozzle_body));
        config["machine_end_gcode"] = json!(encode_cstyle(nozzle_body));
    });
    compare(&nozzle_project, "slice3-nozzle-diameters-");

    let bounds_body = ";first_layer_print_convex_hull=[first_layer_print_convex_hull]|{first_layer_print_convex_hull[0]}|{size(first_layer_print_convex_hull)}\n\
                       ;first_layer_print_min=[first_layer_print_min]|{first_layer_print_min[0]}\n\
                       ;first_layer_print_max=[first_layer_print_max]|{first_layer_print_max[0]}\n\
                       ;adaptive_bed_mesh_min=[adaptive_bed_mesh_min]|{adaptive_bed_mesh_min[0]}\n\
                       ;adaptive_bed_mesh_max=[adaptive_bed_mesh_max]|{adaptive_bed_mesh_max[0]}\nG90\nM83\n";
    let bounds_project = rewrite(IDEX, |config| {
        let encoded = encode_cstyle(bounds_body);
        config["machine_start_gcode"] = json!(encoded);
        config["machine_end_gcode"] = json!(encoded);
    });
    compare(&bounds_project, "slice3-hull-bounds-");
}

#[test]
fn filament_end_slots_and_used_extruders_match_native() {
    let slot_body = ";first_tools=[first_tools]|{first_tools[0]}|{first_tools[current_extruder]}|{size(first_tools)}|{is_nil(first_tools[0])}\n\
                     ;first_filaments=[first_filaments]|{first_filaments[0]}|{first_filaments[current_extruder]}|{size(first_filaments)}|{is_nil(first_filaments[0])}\n\
                     ;first_non_support_tools=[first_non_support_tools]|{first_non_support_tools[0]}|{size(first_non_support_tools)}\n\
                     ;first_non_support_filaments=[first_non_support_filaments]|{first_non_support_filaments[0]}|{size(first_non_support_filaments)}\n\
                     ;first_non_support_hotend=[first_non_support_hotend]|{first_non_support_hotend[0]}|{size(first_non_support_hotend)}\nG90\nM83\n";
    let slot_project = rewrite(FILAMENT_SLOTS, |config| {
        let encoded = encode_cstyle(slot_body);
        config["filament_end_gcode"] = json!([encoded, encoded]);
    });
    compare(&slot_project, "slice3-filament-slots-");

    let used_body = ";is_extruder_used=[is_extruder_used]|{is_extruder_used[0]}|{is_extruder_used[current_extruder]}|{size(is_extruder_used)}|{is_nil(is_extruder_used[0])}\nG90\nM83\n";
    let used_project = rewrite(IDEX, |config| {
        let encoded = encode_cstyle(used_body);
        config["filament_end_gcode"] = json!([encoded, encoded]);
    });
    compare(&used_project, "slice3-used-extruders-");
}

#[test]
fn input_filename_matches_native_in_cli_lanes() {
    let body = ";input_filename=[input_filename]|{input_filename}\n;input_filename_base=[input_filename_base]|{input_filename_base}\nG90\nM83\n";
    let project = rewrite(UNNAMED, |config| {
        let encoded = encode_cstyle(body);
        config["machine_start_gcode"] = json!(encoded);
        config["machine_end_gcode"] = json!(encoded);
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("slice3-input-filename-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    std::fs::create_dir_all(&native_dir).unwrap();
    std::fs::create_dir_all(&ares_dir).unwrap();
    for dir in [&native_dir, &ares_dir] {
        std::fs::write(dir.join("input.3mf"), &project).unwrap();
    }
    let run = |bin: &std::path::Path, dir: &std::path::Path| {
        let output = Command::new(bin)
            .current_dir(dir)
            .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{bin:?}: {:?}", output.stderr);
        let gcode = std::fs::read_to_string(dir.join("out/plate_1.gcode")).unwrap();
        gcode
            .lines()
            .filter(|line| !line.starts_with("; generated by "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let native = run(runner.bin(), &native_dir);
    let ares = run(std::path::Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir);
    assert_eq!(native, ares);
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
