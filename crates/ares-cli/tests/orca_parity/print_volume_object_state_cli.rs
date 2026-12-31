#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path, process::Output};

use crate::{case_support::cli_no_check::run, runner::OrcaRunner};
use serde_json::json;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>"#;
const ROOT_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/root.model" Id="r1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;
const MODEL_SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
 <object id="2">
  <metadata key="name" value="tetra"/>
  <part id="1" subtype="normal_part"><metadata key="name" value="tetra"/><metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/></part>
 </object>
 <plate>
  <metadata key="plater_id" value="1"/>
  <model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="133"/></model_instance>
 </plate>
 <assemble><assemble_item object_id="2" instance_id="0" transform="1 0 0 0 1 0 0 0 1 0 0 0" offset="0 0 0"/></assemble>
</config>"#;
const SLICE_INFO: &str =
    r#"<config><header><header_item key="OrcaSlicer-Version" value="2.4.2"/></header></config>"#;
const FILAMENT_SEQUENCE: &str =
    r#"{"plate_1":{"sequence":[],"nozzle_sequence":[],"optimal_assignment":[]}}"#;

const EDGE_CROSSING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources><object id="2" type="model"><mesh><vertices>
  <vertex x="30" y="0" z="-1"/><vertex x="0" y="-2" z="1"/><vertex x="0" y="2" z="1"/><vertex x="2" y="0" z="1"/>
 </vertices><triangles>
  <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
 </triangles></mesh></object></resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;
const LIMIT_VERTEX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources><object id="2" type="model"><mesh><vertices>
  <vertex x="20" y="0" z="-0.0001"/><vertex x="0" y="-2" z="1"/><vertex x="0" y="2" z="1"/><vertex x="2" y="0" z="1"/>
 </vertices><triangles>
  <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
 </triangles></mesh></object></resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;
const INSIDE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources><object id="2" type="model"><mesh><vertices>
  <vertex x="0" y="-2" z="0"/><vertex x="2" y="0" z="0"/><vertex x="0" y="2" z="0"/><vertex x="0" y="0" z="1"/>
 </vertices><triangles>
  <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/>
 </triangles></mesh></object></resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;

fn circle_area(radius: f64) -> Vec<String> {
    (0..72)
        .map(|index| {
            let angle = index as f64 * std::f64::consts::TAU / 72.0;
            format!("{:.5}x{:.5}", radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

fn project(model: &str) -> Vec<u8> {
    let settings = json!({
        "printer_settings_id": "Test Printer",
        "print_settings_id": "Std",
        "filament_settings_id": ["PLA"],
        "filament_type": ["PLA"],
        "filament_colour": ["#FF0000"],
        "nozzle_diameter": ["0.4"],
        "printable_area": circle_area(15.0),
        "printable_height": "200",
        "print_sequence": "by layer",
        "enable_prime_tower": "0",
        "use_relative_e_distances": "0",
        "layer_change_gcode": ""
    });
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write as _;
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default();
        for (path, bytes) in [
            ("[Content_Types].xml", CONTENT_TYPES.as_bytes().to_vec()),
            ("_rels/.rels", ROOT_RELATIONSHIPS.as_bytes().to_vec()),
            ("3D/root.model", model.as_bytes().to_vec()),
            (
                "Metadata/model_settings.config",
                MODEL_SETTINGS.as_bytes().to_vec(),
            ),
            ("Metadata/slice_info.config", SLICE_INFO.as_bytes().to_vec()),
            (
                "Metadata/filament_sequence.json",
                FILAMENT_SEQUENCE.as_bytes().to_vec(),
            ),
            (
                "Metadata/project_settings.config",
                settings.to_string().into_bytes(),
            ),
        ] {
            writer.start_file(path, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    buffer.into_inner()
}

fn first_message(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn run_case(name: &str, model: &str, expected_success: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("print-volume-object-state-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project(model)).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--slice",
        "1",
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        native.status.success(),
        expected_success,
        "{name}: native exit {:?}, stderr {}",
        native.status.code(),
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{name}: exit; native stderr={}; ares stderr={}",
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        first_message(&ares),
        first_message(&native),
        "{name}: first message; native={} ares={}",
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
}

#[test]
fn round_bed_sinking_edge_limit_and_inside_match_native() {
    run_case("edge-crossing", EDGE_CROSSING, false);
    run_case("limit-vertex", LIMIT_VERTEX, false);
    run_case("inside", INSIDE, true);
}
