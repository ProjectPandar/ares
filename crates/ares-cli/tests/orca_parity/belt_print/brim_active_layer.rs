//! Multi-object belt brim retraction checks use the live `m_layer`
//! (`GCode.cpp:6735,7556-7563,7608-7629,10821`).

use serde_json::{Value, json};
use std::{
    f64::consts::TAU,
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const ACROSS_BRIM: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/across-brim.3mf");

#[test]
fn staggered_belt_objects_use_active_layer_for_infill_retraction_check() {
    let project = staggered_box_and_cylinder_project(&[
        ("reduce_infill_retraction", json!("1")),
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
        ("retraction_minimum_travel", json!(["1"])),
    ]);
    super::compare_project_with_native("belt-brim-active-layer-retract", project, |gcode| {
        assert!(gcode.contains(";TYPE:Brim\n"));
        assert!(gcode.contains(";TYPE:Outer wall\n"));
    });
}

#[test]
fn staggered_belt_objects_without_reduce_infill_retraction_match_control() {
    let project = staggered_box_and_cylinder_project(&[
        ("reduce_infill_retraction", json!("0")),
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
        ("retraction_minimum_travel", json!(["1"])),
    ]);
    super::compare_project_with_native("belt-brim-active-layer-control", project, |gcode| {
        assert!(gcode.contains(";TYPE:Brim\n"));
    });
}

fn staggered_box_and_cylinder_project(edits: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(ACROSS_BRIM)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..reader.len() {
        let mut member = reader.by_index(i).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut cfg: serde_json::Map<String, Value> =
                    serde_json::from_slice(&bytes).unwrap();
                for (key, value) in [
                    ("sparse_infill_density", json!("15%")),
                    ("wipe", json!(["1"])),
                    ("wipe_distance", json!(["2"])),
                    ("retract_before_wipe", json!(["0%"])),
                ] {
                    cfg.insert(key.to_owned(), value);
                }
                for (key, value) in edits {
                    cfg.insert((*key).to_owned(), value.clone());
                }
                serde_json::to_vec(&cfg).unwrap()
            }
            "3D/Objects/cube10.stl_1.model" => box_model(20.0).into_bytes(),
            "3D/_rels/3dmodel.model.rels" => String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "</Relationships>",
                    " <Relationship Target=\"/3D/Objects/cyl.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n</Relationships>",
                )
                .into_bytes(),
            "3D/3dmodel.model" => String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "</resources>",
                    "  <object id=\"3\" p:UUID=\"00000002-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\"><components><component p:path=\"/3D/Objects/cyl.model\" objectid=\"1\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components></object>\n </resources>",
                )
                .replace(
                    "objectid=\"2\" p:UUID=\"00000010-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 155 100 0\"",
                    "objectid=\"3\" p:UUID=\"00000010-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 155 102.828427 0\"",
                )
                .into_bytes(),
            "Metadata/model_settings.config" => String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "  <plate>",
                    "  <object id=\"3\"><metadata key=\"name\" value=\"cyl\"/><metadata key=\"extruder\" value=\"1\"/><part id=\"1\" subtype=\"normal_part\"><metadata key=\"name\" value=\"cyl\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/></part></object>\n  <plate>",
                )
                .replace(
                    "<model_instance><metadata key=\"object_id\" value=\"2\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"14\"/></model_instance>",
                    "<model_instance><metadata key=\"object_id\" value=\"3\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"14\"/></model_instance>",
                )
                .replace(
                    "<model_instance><metadata key=\"object_id\" value=\"2\"/><metadata key=\"instance_id\" value=\"1\"/><metadata key=\"identify_id\" value=\"15\"/></model_instance>",
                    "<model_instance><metadata key=\"object_id\" value=\"2\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"15\"/></model_instance>",
                )
                .into_bytes(),
            _ => bytes,
        };
        writer.start_file(name, SimpleFileOptions::DEFAULT).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file("3D/Objects/cyl.model", SimpleFileOptions::DEFAULT)
        .unwrap();
    writer
        .write_all(cylinder_model(10.0, 15.0, 24).as_bytes())
        .unwrap();
    writer.finish().unwrap().into_inner()
}

fn box_model(size: f64) -> String {
    let h = size / 2.0;
    let verts = [
        (-h, -h, 0.0),
        (h, -h, 0.0),
        (h, h, 0.0),
        (-h, h, 0.0),
        (-h, -h, size),
        (h, -h, size),
        (h, h, size),
        (-h, h, size),
    ];
    let tris = [
        (0, 2, 1),
        (0, 3, 2),
        (4, 5, 6),
        (4, 6, 7),
        (0, 1, 5),
        (0, 5, 4),
        (1, 2, 6),
        (1, 6, 5),
        (2, 3, 7),
        (2, 7, 6),
        (3, 0, 4),
        (3, 4, 7),
    ];
    wrap_submodel(&verts, &tris)
}

fn cylinder_model(radius: f64, height: f64, segments: usize) -> String {
    let mut verts = vec![(0.0, 0.0, 0.0), (0.0, 0.0, height)];
    for &z in &[0.0, height] {
        for i in 0..segments {
            let angle = TAU * (i as f64) / (segments as f64);
            verts.push((radius * angle.cos(), radius * angle.sin(), z));
        }
    }
    let mut tris = Vec::with_capacity(segments * 4);
    let bot = 2;
    let top = 2 + segments;
    for i in 0..segments {
        let j = (i + 1) % segments;
        tris.push((0, bot + j, bot + i));
        tris.push((1, top + i, top + j));
        tris.push((bot + i, bot + j, top + j));
        tris.push((bot + i, top + j, top + i));
    }
    wrap_submodel(&verts, &tris)
}

fn wrap_submodel(verts: &[(f64, f64, f64)], tris: &[(usize, usize, usize)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n\
<resources><object id=\"1\" p:UUID=\"00010000-81cb-4c03-9d28-80fed5dfa1dc\" type=\"model\"><mesh><vertices>",
    );
    for &(x, y, z) in verts {
        out.push_str(&format!("<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>"));
    }
    out.push_str("</vertices><triangles>");
    for &(a, b, c) in tris {
        out.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    out.push_str("</triangles></mesh></object></resources><build/></model>");
    out
}
