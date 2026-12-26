//! Parity tests for per-object multi-region EFC closing radius (`PrintObjectSlice.cpp:1535`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::OrcaRunner;

const BASE_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

fn box_mesh_xml([x0, y0, z0]: [f64; 3], [x1, y1, z1]: [f64; 3]) -> String {
    let verts = [
        (x0, y0, z0),
        (x1, y0, z0),
        (x1, y1, z0),
        (x0, y1, z0),
        (x0, y0, z1),
        (x1, y0, z1),
        (x1, y1, z1),
        (x0, y1, z1),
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
    let mut xml = String::from("        <mesh>\n          <vertices>\n");
    for (x, y, z) in verts {
        xml.push_str(&format!(
            "            <vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>\n"
        ));
    }
    xml.push_str("          </vertices>\n          <triangles>\n");
    for (a, b, c) in tris {
        xml.push_str(&format!(
            "            <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"
        ));
    }
    xml.push_str("          </triangles>\n        </mesh>");
    xml
}

fn build_two_slit_objects_3mf(obj1_meta: &[(&str, &str)], obj2_meta: &[(&str, &str)]) -> Vec<u8> {
    let left_mesh = box_mesh_xml([-10.0, -8.0, 0.0], [-0.15, 8.0, 4.0]);
    let right_mesh = box_mesh_xml([0.15, -8.0, 0.0], [10.0, 8.0, 4.0]);
    let specs = [
        (100u32, 1u32, 2u32, 80.0f64, 110.0f64, obj1_meta),
        (101u32, 3u32, 4u32, 140.0f64, 110.0f64, obj2_meta),
    ];

    let mut sub_objs = String::new();
    let mut root_objs = String::new();
    let mut build_items = String::new();
    let mut ms_objs = String::new();
    let mut ms_instances = String::new();

    for (idx, (oid, p1, p2, tx, ty, meta)) in specs.iter().enumerate() {
        sub_objs.push_str(&format!(
            "    <object id=\"{p1}\" p:UUID=\"00000000-0000-0000-0000-{p1:012}\" type=\"model\">\n{left_mesh}\n    </object>\n\
             <object id=\"{p2}\" p:UUID=\"00000000-0000-0000-0000-{p2:012}\" type=\"model\">\n{right_mesh}\n    </object>\n"
        ));
        root_objs.push_str(&format!(
            "    <object id=\"{oid}\" p:UUID=\"00000002-0000-0000-0000-{oid:012}\" type=\"model\">\n\
             <components>\n\
               <component p:path=\"/3D/Objects/sub.model\" objectid=\"{p1}\" p:UUID=\"00000001-0000-0000-0000-{p1:012}\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
               <component p:path=\"/3D/Objects/sub.model\" objectid=\"{p2}\" p:UUID=\"00000001-0000-0000-0000-{p2:012}\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
             </components>\n    </object>\n"
        ));
        build_items.push_str(&format!(
            "    <item objectid=\"{oid}\" p:UUID=\"00000003-0000-0000-0000-{oid:012}\" transform=\"1 0 0 0 1 0 0 0 1 {tx} {ty} 0\" printable=\"1\"/>\n"
        ));
        let mut ometa = format!(
            "    <metadata key=\"name\" value=\"obj_{oid}\"/>\n    <metadata key=\"extruder\" value=\"1\"/>\n"
        );
        for (k, v) in *meta {
            ometa.push_str(&format!("    <metadata key=\"{k}\" value=\"{v}\"/>\n"));
        }
        ms_objs.push_str(&format!(
            "  <object id=\"{oid}\">\n{ometa}\
             <part id=\"{p1}\" subtype=\"normal_part\">\n\
               <metadata key=\"name\" value=\"left\"/>\n\
               <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
               <metadata key=\"wall_loops\" value=\"2\"/>\n\
             </part>\n\
             <part id=\"{p2}\" subtype=\"normal_part\">\n\
               <metadata key=\"name\" value=\"right\"/>\n\
               <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
               <metadata key=\"wall_loops\" value=\"3\"/>\n\
             </part>\n  </object>\n"
        ));
        let identify_id = 100 + idx;
        ms_instances.push_str(&format!(
            "    <model_instance>\n      <metadata key=\"object_id\" value=\"{oid}\"/>\n\
             <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>\n"
        ));
    }

    let root_model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n\
           <metadata name=\"Application\">OrcaSlicer-2.5.0</metadata>\n\
           <resources>\n{root_objs}  </resources>\n  <build>\n{build_items}  </build>\n</model>\n"
    );
    let sub_model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\">\n\
           <resources>\n{sub_objs}  </resources>\n  <build/>\n</model>\n"
    );
    let model_settings = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n{ms_objs}\
         <plate>\n    <metadata key=\"plater_id\" value=\"1\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n\
           <metadata key=\"locked\" value=\"false\"/>\n{ms_instances}  </plate>\n</config>\n"
    );
    let model_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
          <Relationship Target=\"/3D/Objects/sub.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>\n";

    let mut archive = zip::ZipArchive::new(Cursor::new(BASE_3MF)).unwrap();
    let mut read_member = |name: &str| {
        let mut buf = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut buf)
            .unwrap();
        buf
    };
    let content_types = read_member("[Content_Types].xml");
    let root_rels = read_member("_rels/.rels");
    let proj_cfg = read_member("Metadata/project_settings.config");

    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::DEFAULT;
    for (name, data) in [
        ("[Content_Types].xml", content_types.as_slice()),
        ("_rels/.rels", root_rels.as_slice()),
        ("3D/3dmodel.model", root_model.as_bytes()),
        ("3D/_rels/3dmodel.model.rels", model_rels.as_bytes()),
        ("3D/Objects/sub.model", sub_model.as_bytes()),
        ("Metadata/model_settings.config", model_settings.as_bytes()),
        ("Metadata/project_settings.config", proj_cfg.as_slice()),
    ] {
        out.start_file(name, opts).unwrap();
        out.write_all(data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn slice_bytes(runner: &OrcaRunner, prefix: &str, bytes: &[u8]) {
    let root = temp_root(prefix);
    let project = root.join("input.3mf");
    fs::write(&project, bytes).unwrap();
    let argv = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(runner, &root, &argv);
}

#[test]
fn two_multi_region_objects_keep_per_object_efc_closing_radius() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = build_two_slit_objects_3mf(
        &[
            ("slice_closing_radius", "0.01"),
            ("elefant_foot_compensation", "0.25"),
        ],
        &[
            ("slice_closing_radius", "0.4"),
            ("elefant_foot_compensation", "0.25"),
        ],
    );
    slice_bytes(&runner, "multi-region-efc-closing-radius-both-", &bytes);
}

#[test]
fn negative_xy_object_does_not_override_next_object_efc_closing_radius() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = build_two_slit_objects_3mf(
        &[
            ("slice_closing_radius", "0.01"),
            ("xy_contour_compensation", "-0.1"),
            ("elefant_foot_compensation", "0"),
        ],
        &[
            ("slice_closing_radius", "0.4"),
            ("elefant_foot_compensation", "0.25"),
        ],
    );
    slice_bytes(&runner, "multi-region-efc-closing-radius-neg-xy-", &bytes);
}
