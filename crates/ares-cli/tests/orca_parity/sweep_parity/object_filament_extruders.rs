//! `PrintObject.cpp:4565-4602` and `Print.cpp:689-727`: per-object B/C lists and
//! the print-level A list stay distinct.

use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

use serde_json::{Value, json};

use super::{compare_refusal, compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

const RANGE_ABOVE: &[u8] = b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n <object id=\"1\">\n  <range min_z=\"12\" max_z=\"16\">\n   <option opt_key=\"extruder\">2</option>\n   <option opt_key=\"layer_height\">0.2</option>\n  </range>\n </object>\n</objects>\n";

const OVERHANG_MESH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="5"/>
     <vertex x="0" y="0" z="-5"/>
     <vertex x="6" y="6" z="0"/>
     <vertex x="-6" y="6" z="0"/>
     <vertex x="-6" y="-6" z="0"/>
     <vertex x="6" y="-6" z="0"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="3"/>
     <triangle v1="0" v2="3" v3="4"/>
     <triangle v1="0" v2="4" v3="5"/>
     <triangle v1="0" v2="5" v3="2"/>
     <triangle v1="1" v2="3" v3="2"/>
     <triangle v1="1" v2="4" v3="3"/>
     <triangle v1="1" v2="5" v3="4"/>
     <triangle v1="1" v2="2" v3="5"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build/>
</model>
"#;

fn fixture() -> Vec<u8> {
    fs::read(repo_root().join("tests/parity/h2c-stock-nozzles/04-06-dual.3mf")).unwrap()
}

fn patch_config(data: &mut Vec<u8>, pairs: &[(&str, Value)]) {
    let mut cfg: Value = serde_json::from_slice(data).unwrap();
    let object = cfg.as_object_mut().unwrap();
    for (key, value) in pairs {
        object.insert((*key).to_owned(), value.clone());
    }
    *data = serde_json::to_vec_pretty(&cfg).unwrap();
}

fn patch_model_settings(mut data: Vec<u8>) -> Vec<u8> {
    let text = String::from_utf8(data.clone()).unwrap();
    let (head, tail) = text.split_once("<object id=\"4\"").unwrap();
    let tail = tail.replace(
        "<metadata key=\"extruder\" value=\"2\" />",
        "<metadata key=\"extruder\" value=\"1\" />",
    );
    data = format!("{head}<object id=\"4\"{tail}").into_bytes();
    data
}

fn patch_model(data: Vec<u8>, move_object4: bool) -> Vec<u8> {
    if !move_object4 {
        return data;
    }
    String::from_utf8(data)
        .unwrap()
        .replace("115.4 154 5", "210 70 5")
        .into_bytes()
}

fn patch_archive(
    base: &[u8],
    pairs: &[(&str, Value)],
    overhang_mesh: bool,
    move_object4: bool,
    range_above: bool,
) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                patch_config(&mut data, pairs);
            } else if name == "Metadata/model_settings.config" {
                data = patch_model_settings(data);
            } else if name == "3D/3dmodel.model" {
                data = patch_model(data, move_object4);
            } else if name == "3D/Objects/cube-1.stl_1.model" && overhang_mesh {
                data = OVERHANG_MESH.as_bytes().to_vec();
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        if range_above {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer
                .start_file("Metadata/layer_config_ranges.xml", options)
                .unwrap();
            writer.write_all(RANGE_ABOVE).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn slice_args(input: PathBuf) -> Vec<OsString> {
    vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ]
}

fn run_case(label: &str, input: Vec<u8>, code: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("object-filament-{label}-"));
    let path = root.join("input.3mf");
    fs::write(&path, input).unwrap();
    let argv = slice_args(path);
    if code == 0 {
        compare_slice(&runner, &root, &argv);
    } else {
        compare_refusal(&runner, &root, &argv, code);
    }
}

fn height_range_case() -> Vec<u8> {
    let pairs = [
        ("enable_support", json!("1")),
        ("support_filament", json!("1")),
        ("support_interface_filament", json!("1")),
        ("support_type", json!("normal(auto)")),
        ("support_style", json!("grid")),
        ("support_top_z_distance", json!("0.2")),
        ("support_bottom_z_distance", json!("0.2")),
        ("layer_height", json!("0.3")),
        ("initial_layer_print_height", json!("0.2")),
        ("min_layer_height", json!(["0.08", "0.45"])),
        ("max_layer_height", json!(["0.28", "0.28"])),
        ("precise_z_height", json!("1")),
        ("bridge_line_width", json!("0.38")),
        ("brim_type", json!("no_brim")),
        ("enable_prime_tower", json!("0")),
        ("print_sequence", json!("by layer")),
    ];
    patch_archive(&fixture(), &pairs, true, true, true)
}

#[test]
fn height_range_above_object_stays_out_of_per_object_extruders_but_in_print_list() {
    run_case("above-object", height_range_case(), 0);
    let pairs = [
        ("enable_support", json!("0")),
        ("support_filament", json!("0")),
        ("support_interface_filament", json!("0")),
        ("line_width", json!("2.5")),
        ("bridge_line_width", json!("0.3")),
        ("brim_type", json!("no_brim")),
        ("enable_prime_tower", json!("0")),
        ("print_sequence", json!("by layer")),
    ];
    let input = patch_archive(&fixture(), &pairs, false, false, true);
    run_case("print-list-wide-line", input, 0);
}

#[test]
fn bed_exclusion_sees_support_filament_on_the_other_head() {
    let pairs = [
        ("nozzle_diameter", json!(["0.4", "0.4"])),
        ("bridge_line_width", json!("0.3")),
        ("enable_support", json!("1")),
        ("support_filament", json!("2")),
        ("support_interface_filament", json!("2")),
        ("support_type", json!("normal(auto)")),
        ("support_style", json!("grid")),
        ("bed_exclude_area", json!([])),
        ("bed_exclude_volume_mode", json!("per_extruder")),
        (
            "extruder_bed_exclude_volumes",
            json!(["", "0..250;0x0,250x0,250x250,0x250"]),
        ),
        ("enable_prime_tower", json!("0")),
    ];
    let input = patch_archive(&fixture(), &pairs, false, false, false);
    run_case("bed-exclusion-support", input, 192);
}
