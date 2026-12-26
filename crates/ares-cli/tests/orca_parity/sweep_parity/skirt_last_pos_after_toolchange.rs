//! GCode.cpp:5963-5969,8543-8549,11470 & GCode.hpp:224: non-first-layer skirt
//! loops split at numeric `last_pos()` even after `set_extruder` clears
//! `last_position_defined`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Map, Value, json};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

const NOZZLE_KEYS: &[&str] = &[
    "nozzle_diameter",
    "extruder_colour",
    "extruder_offset",
    "extruder_type",
    "extruder_printable_height",
    "grab_length",
    "max_layer_height",
    "min_layer_height",
    "nozzle_type",
    "nozzle_volume",
    "nozzle_volume_type",
    "nozzle_flush_dataset",
    "retraction_length",
    "retract_length_toolchange",
    "retraction_speed",
    "deretraction_speed",
    "retract_restart_extra",
    "retract_restart_extra_toolchange",
    "retraction_minimum_travel",
    "retract_when_changing_layer",
    "retract_before_wipe",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "z_hop",
    "z_hop_types",
    "wipe",
    "wipe_distance",
    "travel_slope",
    "long_retractions_when_cut",
    "long_retractions_when_ec",
    "retraction_distances_when_cut",
    "retraction_distances_when_ec",
    "print_extruder_variant",
    "printer_extruder_variant",
];

fn expand_list(map: &mut Map<String, Value>, key: &str, count: usize) {
    let Some(Value::Array(items)) = map.get_mut(key) else {
        return;
    };
    if items.is_empty() || items.len() >= count {
        return;
    }
    let last = items.last().unwrap().clone();
    items.resize(count, last);
}

#[derive(Clone, Copy)]
struct Case {
    two_nozzles: bool,
    extruder_offset: &'static [&'static str],
    skirt_height: &'static str,
    skirt_start_angle: &'static str,
    draft_shield: &'static str,
    single_loop_draft_shield: &'static str,
    change_filament_gcode: &'static str,
}

fn patch_project_settings(data: Vec<u8>, case: Case) -> Vec<u8> {
    let mut cfg: Value = serde_json::from_slice(&data).unwrap();
    let map = cfg.as_object_mut().unwrap();
    if case.two_nozzles {
        for key in NOZZLE_KEYS {
            expand_list(map, key, 2);
        }
        map.insert("single_extruder_multi_material".to_owned(), json!("0"));
        map.insert("physical_extruder_map".to_owned(), json!(["0", "1"]));
        map.insert("print_extruder_id".to_owned(), json!(["1", "2"]));
        map.insert("printer_extruder_id".to_owned(), json!(["1", "2"]));
        map.insert("filament_map".to_owned(), json!(["1", "2"]));
        map.insert("extruder_offset".to_owned(), json!(case.extruder_offset));
        map.insert(
            "flush_volumes_matrix".to_owned(),
            json!(["0", "247", "529", "0", "0", "247", "529", "0"]),
        );
        map.insert("flush_multiplier".to_owned(), json!(["0.3", "0.3"]));
    } else {
        map.insert("single_extruder_multi_material".to_owned(), json!("1"));
        map.insert("filament_map".to_owned(), json!(["1", "1"]));
        map.insert(
            "flush_volumes_matrix".to_owned(),
            json!(["0", "247", "529", "0"]),
        );
        map.insert("flush_multiplier".to_owned(), json!(["0.3"]));
    }
    map.insert("flush_into_infill".to_owned(), json!("0"));
    map.insert("flush_into_objects".to_owned(), json!(["0", "0"]));
    map.insert("flush_into_support".to_owned(), json!("0"));
    map.insert("enable_prime_tower".to_owned(), json!("0"));
    map.insert("skirt_type".to_owned(), json!("perobject"));
    map.insert("skirt_loops".to_owned(), json!("2"));
    map.insert("skirt_height".to_owned(), json!(case.skirt_height));
    map.insert(
        "skirt_start_angle".to_owned(),
        json!(case.skirt_start_angle),
    );
    map.insert("draft_shield".to_owned(), json!(case.draft_shield));
    map.insert(
        "single_loop_draft_shield".to_owned(),
        json!(case.single_loop_draft_shield),
    );
    map.insert(
        "change_filament_gcode".to_owned(),
        json!(case.change_filament_gcode),
    );
    serde_json::to_vec_pretty(&cfg).unwrap()
}

fn build_project(case: Case) -> Vec<u8> {
    let base = fs::read(
        repo_root().join("tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-objects.3mf"),
    )
    .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let patched = match name.as_str() {
                "Metadata/project_settings.config" => patch_project_settings(data, case),
                "3D/3dmodel.model" => String::from_utf8(data)
                    .unwrap()
                    .replacen("110 116 5", "75 100 5", 1)
                    .replacen("110 104 5", "125 100 5", 1)
                    .into_bytes(),
                _ => data,
            };
            writer.start_file(name, options).unwrap();
            writer.write_all(&patched).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn run_case(label: &str, case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("skirt-last-pos-after-tc-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(case)).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn per_object_skirt_angle135_after_multi_nozzle_toolchange_matches_native() {
    run_case(
        "perobj-angle135-tc2",
        Case {
            two_nozzles: true,
            extruder_offset: &["0x0", "25x-5"],
            skirt_height: "3",
            skirt_start_angle: "135",
            draft_shield: "disabled",
            single_loop_draft_shield: "0",
            change_filament_gcode: "M600",
        },
    );
}

#[test]
fn single_loop_draft_shield_after_semm_toolchange_matches_native() {
    run_case(
        "draft-shield-semm",
        Case {
            two_nozzles: false,
            extruder_offset: &["0x0"],
            skirt_height: "1",
            skirt_start_angle: "45",
            draft_shield: "enabled",
            single_loop_draft_shield: "1",
            change_filament_gcode: "M600",
        },
    );
}

#[test]
fn per_object_skirt_after_toolchange_position_writeback_matches_native() {
    run_case(
        "perobj-poswb-tc2",
        Case {
            two_nozzles: true,
            extruder_offset: &["0x0", "0x0"],
            skirt_height: "3",
            skirt_start_angle: "45",
            draft_shield: "disabled",
            single_loop_draft_shield: "0",
            change_filament_gcode: "M600\n{position[0]=50; position[1]=50; \"G1 X50 Y50 F6000\"}",
        },
    );
}
