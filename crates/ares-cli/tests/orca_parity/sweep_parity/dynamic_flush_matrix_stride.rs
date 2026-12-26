//! PrintConfig.hpp:2692-2699 & GCode.cpp:8285,11158-11195: multi-nozzle dynamic
//! flush matrix slicing by `values.len() / nozzle_nums` with `0.0` fallback on
//! out-of-range cells.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Map, Value, json};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

const FLUSH_GCODE: &str = "M600 ; FL=[flush_length] F1=[flush_length_1]\nG1 X50 Y50 F6000";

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

fn expand_all_filament_lists(map: &mut Map<String, Value>, count: usize) {
    let keys: Vec<String> = map
        .iter()
        .filter_map(|(key, value)| {
            let Value::Array(items) = value else {
                return None;
            };
            let is_machine = key.starts_with("machine_") || key == "start_end_points";
            (items.len() == 2 && !is_machine).then(|| key.clone())
        })
        .collect();
    for key in keys {
        expand_list(map, &key, count);
    }
}

#[derive(Clone, Copy)]
struct Case {
    three_filaments: bool,
    enable_prime_tower: &'static str,
    filament_map: &'static [&'static str],
    flush_matrix: &'static [&'static str],
}

fn patch_project_settings(data: Vec<u8>, case: Case) -> Vec<u8> {
    let mut cfg: Value = serde_json::from_slice(&data).unwrap();
    let map = cfg.as_object_mut().unwrap();
    for key in NOZZLE_KEYS {
        expand_list(map, key, 2);
    }
    let object_count = if case.three_filaments { 3 } else { 2 };
    if case.three_filaments {
        expand_all_filament_lists(map, 3);
        map.insert(
            "filament_colour".to_owned(),
            json!(["#F2754E", "#0000FF", "#00CC44"]),
        );
        map.insert("filament_self_index".to_owned(), json!(["1", "2", "3"]));
        map.insert("flush_volumes_vector".to_owned(), json!(vec!["140"; 12]));
        map.insert("wiping_volumes_extruders".to_owned(), json!(vec!["70"; 6]));
    }
    map.insert("single_extruder_multi_material".to_owned(), json!("0"));
    map.insert("physical_extruder_map".to_owned(), json!(["0", "1"]));
    map.insert("print_extruder_id".to_owned(), json!(["1", "2"]));
    map.insert("printer_extruder_id".to_owned(), json!(["1", "2"]));
    map.insert("extruder_offset".to_owned(), json!(["0x0", "25x-5"]));
    map.insert("filament_map_mode".to_owned(), json!("Manual"));
    map.insert("filament_map".to_owned(), json!(case.filament_map));
    map.insert("flush_volumes_matrix".to_owned(), json!(case.flush_matrix));
    map.insert("flush_multiplier".to_owned(), json!(["0.3"]));
    map.insert("flush_into_infill".to_owned(), json!("0"));
    map.insert(
        "flush_into_objects".to_owned(),
        json!(vec!["0"; object_count]),
    );
    map.insert("flush_into_support".to_owned(), json!("0"));
    map.insert("skirt_loops".to_owned(), json!("0"));
    map.insert(
        "enable_prime_tower".to_owned(),
        json!(case.enable_prime_tower),
    );
    map.insert("wipe_tower_type".to_owned(), json!("type2"));
    map.insert("change_filament_gcode".to_owned(), json!(FLUSH_GCODE));
    serde_json::to_vec_pretty(&cfg).unwrap()
}

fn patch_3dmodel(data: Vec<u8>) -> Vec<u8> {
    let xml = String::from_utf8(data).unwrap();
    let extra_obj = "  <object id=\"6\" p:UUID=\"00000003-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n   <components>\n    <component p:path=\"/3D/Objects/cube10.stl_3.model\" objectid=\"5\" p:UUID=\"00030000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n   </components>\n  </object>\n </resources>";
    let extra_item = "  <item objectid=\"6\" p:UUID=\"00000006-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 92 5\" printable=\"1\" auto_drop=\"1\"/>\n </build>";
    xml.replacen(" </resources>", extra_obj, 1)
        .replacen(" </build>", extra_item, 1)
        .into_bytes()
}

fn patch_3dmodel_rels(data: Vec<u8>) -> Vec<u8> {
    let xml = String::from_utf8(data).unwrap();
    let extra_rel = " <Relationship Target=\"/3D/Objects/cube10.stl_3.model\" Id=\"rel-3\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n</Relationships>";
    xml.replacen("</Relationships>", extra_rel, 1).into_bytes()
}

fn patch_model_settings(data: Vec<u8>, three_filaments: bool) -> Vec<u8> {
    let xml = String::from_utf8(data).unwrap().replacen(
        "<metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>",
        "<metadata key=\"filament_map_mode\" value=\"Manual\"/>",
        1,
    );
    if !three_filaments {
        return xml.into_bytes();
    }
    let extra_obj = "  <object id=\"6\">\n    <metadata key=\"name\" value=\"cube10.stl\"/>\n    <metadata key=\"extruder\" value=\"3\"/>\n    <part id=\"5\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"cube10.stl\"/>\n      <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n      <metadata key=\"source_file\" value=\"cube10.stl\"/>\n      <metadata key=\"source_object_id\" value=\"0\"/>\n      <metadata key=\"source_volume_id\" value=\"0\"/>\n      <metadata key=\"source_offset_x\" value=\"0\"/>\n      <metadata key=\"source_offset_y\" value=\"0\"/>\n      <metadata key=\"source_offset_z\" value=\"0\"/>\n      <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>\n    </part>\n  </object>\n  <plate>";
    let extra_inst = "    <model_instance>\n      <metadata key=\"object_id\" value=\"6\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"67\"/>\n    </model_instance>\n  </plate>";
    xml.replacen("  <plate>", extra_obj, 1)
        .replacen("  </plate>", extra_inst, 1)
        .into_bytes()
}

fn build_project(case: Case) -> Vec<u8> {
    let base = fs::read(
        repo_root().join("tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-objects.3mf"),
    )
    .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut third_cube: Option<Vec<u8>> = None;
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if case.three_filaments && name == "3D/Objects/cube10.stl_2.model" {
                let cloned = String::from_utf8(data.clone())
                    .unwrap()
                    .replacen("id=\"3\"", "id=\"5\"", 1)
                    .into_bytes();
                third_cube = Some(cloned);
            }
            let patched = match name.as_str() {
                "Metadata/project_settings.config" => patch_project_settings(data, case),
                "3D/3dmodel.model" if case.three_filaments => patch_3dmodel(data),
                "3D/_rels/3dmodel.model.rels" if case.three_filaments => patch_3dmodel_rels(data),
                "Metadata/model_settings.config" => {
                    patch_model_settings(data, case.three_filaments)
                }
                _ => data,
            };
            writer.start_file(name, options).unwrap();
            writer.write_all(&patched).unwrap();
        }
        if let Some(cube) = third_cube {
            writer
                .start_file("3D/Objects/cube10.stl_3.model", options)
                .unwrap();
            writer.write_all(&cube).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn run_case(label: &str, case: Case) -> String {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let root = temp_root(&format!("dynamic-flush-matrix-stride-{label}-"));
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
    fs::read_to_string(root.join("ares/cwd/out/plate_1.gcode")).unwrap()
}

#[test]
fn two_nozzle_short_matrix_without_prime_tower_matches_native() {
    run_case(
        "tc2-len4-pt0",
        Case {
            three_filaments: false,
            enable_prime_tower: "0",
            filament_map: &["1", "2"],
            flush_matrix: &["0", "247", "529", "0"],
        },
    );
}

#[test]
fn two_nozzle_short_matrix_with_type2_prime_tower_matches_native() {
    run_case(
        "tc2-len4-pt1-t2",
        Case {
            three_filaments: false,
            enable_prime_tower: "1",
            filament_map: &["1", "2"],
            flush_matrix: &["0", "247", "529", "0"],
        },
    );
}

#[test]
fn two_nozzle_three_filament_shared_nozzle_short_matrix_matches_native() {
    let gcode = run_case(
        "tc2-3fil-len9-pt0",
        Case {
            three_filaments: true,
            enable_prime_tower: "0",
            filament_map: &["1", "2", "1"],
            flush_matrix: &["0", "200", "300", "400", "0", "250", "350", "180", "0"],
        },
    );
    if gcode.is_empty() {
        return;
    }
    assert!(
        gcode.contains("FL=37.4177"),
        "expected in-bounds stride-sliced flush_length (37.4177) in emitted G-code"
    );
    assert!(
        gcode.contains("FL=0 F1=0"),
        "expected out-of-bounds zero fallback in emitted G-code"
    );
}
