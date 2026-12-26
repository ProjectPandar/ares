//! Parity for `RetractWhenCrossingPerimeters.cpp:41-59`: near-boundary
//! internal-region containment pre-clips candidate `ExPolygon`s against
//! `bbox_travel.offset(SCALED_EPSILON)` before `diff_pl`, while support-island
//! containment (`ExPolygon.cpp:87-96`) stays unclipped.

use std::{
    fs,
    io::{Cursor, Write},
};

use super::compare_changed_process_file;
use crate::{
    case_support::sweep_parity::temp_root,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn retract_crossing_internal_collinear_boundary_matches_native() {
    run_case("collinear-no-support", "1", "0");
}

#[test]
fn retract_crossing_internal_with_support_matches_native() {
    run_case("collinear-with-support", "1", "1");
}

#[test]
fn retract_crossing_disabled_control_matches_native() {
    run_case("reduce-retract-off-control", "0", "0");
}

fn run_case(label: &str, reduce_infill_retraction: &str, enable_support: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-retract-bbox-{label}-"));
    let project = root.join("input.3mf");
    fs::write(&project, build_extruder_idler_modifier_3mf()).unwrap();
    compare_changed_process_file(
        &runner,
        &root,
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "arachne"),
            ("sparse_infill_density", "15%"),
            ("reduce_infill_retraction", reduce_infill_retraction),
            ("enable_support", enable_support),
        ],
        &project,
    );
}

fn build_extruder_idler_modifier_3mf() -> Vec<u8> {
    let (body_mesh, half_size) = centered_obj_mesh_xml("extruder_idler.obj");
    let mod_mesh = box_mesh_xml([-8.9160, -6.2437, -9.4878], [8.9160, 6.2437, 9.4878]);
    let [hx, hy, hz] = half_size;
    let mod_tx = hx - 0.8106;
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
    let root_model_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="Application">BambuStudio-02.08.01.55</metadata>
 <metadata name="OrcaSlicer">2.5.0</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="3" p:UUID="00030000-0000-4000-8000-000000000003" type="model">
   <components>
    <component p:path="/3D/Objects/idler.model" objectid="1" p:UUID="00020000-0000-4000-8000-000000000001" transform="1 0 0 0 1 0 0 0 1 {hx:.4} {hy:.4} {hz:.4}"/>
    <component p:path="/3D/Objects/idler.model" objectid="2" p:UUID="00020000-0000-4000-8000-000000000002" transform="1 0 0 0 1 0 0 0 1 {mod_tx:.4} {hy:.4} {hz:.4}"/>
   </components>
  </object>
 </resources>
 <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">
  <item objectid="3" p:UUID="00040000-0000-4000-8000-000000000003" transform="1 0 0 0 1 0 0 0 1 45.0000 70.0000 0" printable="1"/>
 </build>
</model>
"#
    );
    let model_settings_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="3" auto_drop="1">
    <metadata key="name" value="extruder_idler_0"/>
    <metadata key="extruder" value="1"/>
    <metadata key="wall_generator" value="classic"/>
    <metadata key="ensure_vertical_shell_thickness" value="none"/>
    <metadata key="wall_loops" value="2"/>
    <metadata key="top_shell_layers" value="0"/>
    <metadata key="bottom_shell_layers" value="3"/>
    <metadata key="top_shell_thickness" value="0"/>
    <metadata key="bottom_shell_thickness" value="0"/>
    <metadata key="only_one_wall_top" value="0"/>
    <metadata key="min_width_top_surface" value="300%"/>
    <metadata key="interface_shells" value="1"/>
    <part id="1" subtype="normal_part">
      <metadata key="name" value="extruder_idler"/>
      <metadata key="matrix" value="1 0 0 {hx:.4} 0 1 0 {hy:.4} 0 0 1 {hz:.4} 0 0 0 1"/>
    </part>
    <part id="2" subtype="modifier_part">
      <metadata key="name" value="modifier_part_0"/>
      <metadata key="matrix" value="1 0 0 {mod_tx:.4} 0 1 0 {hy:.4} 0 0 1 {hz:.4} 0 0 0 1"/>
      <metadata key="ensure_vertical_shell_thickness" value="ensure_moderate"/>
      <metadata key="wall_loops" value="2"/>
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
      <metadata key="identify_id" value="20"/>
    </model_instance>
  </plate>
</config>
"#
    );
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
 <Relationship Target="/3D/Objects/idler.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("3D/_rels/3dmodel.model.rels", model_rels.as_bytes()),
        ("3D/Objects/idler.model", objects_xml.as_bytes()),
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

fn centered_obj_mesh_xml(filename: &str) -> (String, [f64; 3]) {
    let text = fs::read_to_string(repo_root().join("OrcaSlicer/tests/data").join(filename))
        .expect("read upstream test OBJ");
    let mut verts = Vec::<[f64; 3]>::new();
    let mut tris = Vec::<[usize; 3]>::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let x = parts.next().unwrap().parse::<f64>().unwrap();
                let y = parts.next().unwrap().parse::<f64>().unwrap();
                let z = parts.next().unwrap().parse::<f64>().unwrap();
                verts.push([x, y, z]);
            }
            Some("f") => {
                let idx = |tok: &str| tok.split('/').next().unwrap().parse::<usize>().unwrap() - 1;
                let a = idx(parts.next().unwrap());
                let b = idx(parts.next().unwrap());
                let c = idx(parts.next().unwrap());
                tris.push([a, b, c]);
            }
            _ => {}
        }
    }
    let mut min = verts[0];
    let mut max = verts[0];
    for v in &verts[1..] {
        for axis in 0..3 {
            min[axis] = min[axis].min(v[axis]);
            max[axis] = max[axis].max(v[axis]);
        }
    }
    let center = [
        0.5 * (min[0] + max[0]),
        0.5 * (min[1] + max[1]),
        0.5 * (min[2] + max[2]),
    ];
    let half = [
        0.5 * (max[0] - min[0]),
        0.5 * (max[1] - min[1]),
        0.5 * (max[2] - min[2]),
    ];
    let mut xml = String::from("<mesh><vertices>");
    for v in &verts {
        xml.push_str(&format!(
            "<vertex x=\"{:.6}\" y=\"{:.6}\" z=\"{:.6}\"/>",
            v[0] - center[0],
            v[1] - center[1],
            v[2] - center[2]
        ));
    }
    xml.push_str("</vertices><triangles>");
    for [a, b, c] in tris {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    xml.push_str("</triangles></mesh>");
    (xml, half)
}

fn box_mesh_xml([x0, y0, z0]: [f64; 3], [x1, y1, z1]: [f64; 3]) -> String {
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
    let mut xml = String::from("<mesh><vertices>");
    for [x, y, z] in verts {
        xml.push_str(&format!("<vertex x=\"{x:.4}\" y=\"{y:.4}\" z=\"{z:.4}\"/>"));
    }
    xml.push_str("</vertices><triangles>");
    for [a, b, c] in tris {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    xml.push_str("</triangles></mesh>");
    xml
}
