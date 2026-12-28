//! Parity for `PrintObject.cpp:4135-4222` when Region 0 has no slice on the
//! first internal bridge layer: the second internal bridge pass still resolves
//! Region 0's solid infill width (`layer->regions().front()->flow(frSolidInfill)`),
//! not `0.0` and not a higher region's override.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
};

use serde_json::json;

use super::{compare_slice, temp_root};
use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

#[test]
fn extra_bridge_empty_region0_internal_only_matches_native() {
    check_case("internal_bridge_only", -1.0, 19.0);
}

#[test]
fn extra_bridge_empty_region0_apply_to_all_matches_native() {
    check_case("apply_to_all", -1.0, 19.0);
}

#[test]
fn extra_bridge_partial_region0_control_matches_native() {
    check_case("internal_bridge_only", 6.0, 19.0);
}

fn check_case(mode: &str, mod_x0: f32, mod_x1: f32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-extra-bridge-r0-{mode}-"));
    let presets = preset_files(&root, "Prusa", "Prusa MK4 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["wall_loops"] = json!("2");
    process["bottom_shell_layers"] = json!("3");
    process["top_shell_layers"] = json!("4");
    process["sparse_infill_density"] = json!("15%");
    process["sparse_infill_pattern"] = json!("crosshatch");
    process["internal_solid_infill_line_width"] = json!("180%");
    process["dont_filter_internal_bridges"] = json!("disabled");
    process["enable_extra_bridge_layer"] = json!(mode);
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    let project_path = root.join("input.3mf");
    fs::write(&project_path, build_stepped_modifier_3mf(mod_x0, mod_x1)).unwrap();

    let settings = format!("{};{}", presets[0], process_path.display());
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        project_path.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

fn build_stepped_modifier_3mf(mod_x0: f32, mod_x1: f32) -> Vec<u8> {
    let body_mesh = stepped_block_mesh_xml(2.0, 3.0, 3.6);
    let mod_mesh = box_mesh_xml([mod_x0, -1.0, 1.0], [mod_x1, 17.0, 4.0]);
    let objects_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
 <resources>
  <object id="1" p:UUID="00010000-0000-4000-8000-000000000001" type="model">
   {body_mesh}
  </object>
  <object id="2" p:UUID="00010000-0000-4000-8000-000000000002" type="model">
   {mod_mesh}
  </object>
 </resources>
</model>
"#
    );
    let root_model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="Application">BambuStudio-02.08.01.55</metadata>
 <metadata name="OrcaSlicer">2.5.0</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="3" p:UUID="00030000-0000-4000-8000-000000000003" type="model">
   <components>
    <component p:path="/3D/Objects/stepped.model" objectid="1" p:UUID="00020000-0000-4000-8000-000000000001" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
    <component p:path="/3D/Objects/stepped.model" objectid="2" p:UUID="00020000-0000-4000-8000-000000000002" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>
 </resources>
 <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">
  <item objectid="3" p:UUID="00040000-0000-4000-8000-000000000003" transform="1 0 0 0 1 0 0 0 1 100 100 0" printable="1"/>
 </build>
</model>
"#;
    let model_settings_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="3">
    <metadata key="name" value="stepped_block"/>
    <metadata key="extruder" value="1"/>
    <part id="1" subtype="normal_part">
      <metadata key="name" value="body"/>
      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
    </part>
    <part id="2" subtype="modifier_part">
      <metadata key="name" value="upper_mod"/>
      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
      <metadata key="internal_solid_infill_line_width" value="80%"/>
      <metadata key="top_shell_layers" value="4"/>
    </part>
  </object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <metadata key="plater_name" value=""/>
    <metadata key="locked" value="false"/>
    <metadata key="gcode_file" value=""/>
    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="1"/>
    </model_instance>
  </plate>
</config>
"#;
    let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="config" ContentType="text/xml"/>
</Types>
"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;
    let model_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/Objects/stepped.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("3D/_rels/3dmodel.model.rels", model_rels.as_bytes()),
        ("3D/Objects/stepped.model", objects_xml.as_bytes()),
        ("3D/3dmodel.model", root_model_xml.as_bytes()),
        (
            "Metadata/model_settings.config",
            model_settings_xml.as_bytes(),
        ),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn stepped_block_mesh_xml(step_x: f32, low_z: f32, high_z: f32) -> String {
    let profile = [
        (0.0_f32, 0.0_f32),
        (18.0, 0.0),
        (18.0, low_z),
        (step_x, low_z),
        (step_x, high_z),
        (0.0, high_z),
    ];
    let rects = [
        [(0.0, 0.0), (18.0, 0.0), (18.0, low_z), (0.0, low_z)],
        [
            (0.0, low_z),
            (step_x, low_z),
            (step_x, high_z),
            (0.0, high_z),
        ],
    ];
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    let mut push_quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| {
        let base = verts.len();
        verts.extend_from_slice(&[a, b, c, d]);
        tris.push([base, base + 1, base + 2]);
        tris.push([base, base + 2, base + 3]);
    };
    for rect in rects {
        let front = rect.map(|(x, z)| [x, 0.0_f32, z]);
        push_quad(front[0], front[1], front[2], front[3]);
        let back = rect.map(|(x, z)| [x, 16.0_f32, z]);
        push_quad(back[0], back[3], back[2], back[1]);
    }
    for index in 0..profile.len() {
        let (x0, z0) = profile[index];
        let (x1, z1) = profile[(index + 1) % profile.len()];
        push_quad([x0, 0.0, z0], [x0, 16.0, z0], [x1, 16.0, z1], [x1, 0.0, z1]);
    }
    mesh_xml(&verts, &tris)
}

fn box_mesh_xml([x0, y0, z0]: [f32; 3], [x1, y1, z1]: [f32; 3]) -> String {
    let verts = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let tris = [
        [0, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    mesh_xml(&verts, &tris)
}

fn mesh_xml(verts: &[[f32; 3]], tris: &[[usize; 3]]) -> String {
    let mut xml = String::from("<mesh><vertices>");
    for [x, y, z] in verts {
        xml.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"));
    }
    xml.push_str("</vertices><triangles>");
    for [a, b, c] in tris {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    xml.push_str("</triangles></mesh>");
    xml
}
