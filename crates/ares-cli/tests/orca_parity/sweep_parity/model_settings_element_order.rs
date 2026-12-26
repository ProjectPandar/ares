//! Parity tests for non-contiguous top-level `<config>` element ordering
//! in `Metadata/model_settings.config` (`bbs_3mf.cpp:4488-5040`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::OrcaRunner;

const BASE_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

fn box_mesh_xml() -> String {
    let verts = [
        (-8.0, -8.0, 0.0),
        (8.0, -8.0, 0.0),
        (8.0, 8.0, 0.0),
        (-8.0, 8.0, 0.0),
        (-8.0, -8.0, 4.0),
        (8.0, -8.0, 4.0),
        (8.0, 8.0, 4.0),
        (-8.0, 8.0, 4.0),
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

fn build_two_box_3mf(model_settings: &str) -> Vec<u8> {
    let mesh = box_mesh_xml();
    let sub_model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\">\n\
           <resources>\n\
             <object id=\"1\" p:UUID=\"00000000-0000-0000-0000-000000000001\" type=\"model\">\n{mesh}\n    </object>\n\
             <object id=\"2\" p:UUID=\"00000000-0000-0000-0000-000000000002\" type=\"model\">\n{mesh}\n    </object>\n\
           </resources>\n  <build/>\n</model>\n"
    );
    let root_model = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n\
           <metadata name=\"Application\">OrcaSlicer-2.5.0</metadata>\n\
           <resources>\n\
             <object id=\"100\" p:UUID=\"00000002-0000-0000-0000-000000000100\" type=\"model\">\n\
               <components>\n\
                 <component p:path=\"/3D/Objects/sub.model\" objectid=\"1\" p:UUID=\"00000001-0000-0000-0000-000000000001\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
               </components>\n\
             </object>\n\
             <object id=\"101\" p:UUID=\"00000002-0000-0000-0000-000000000101\" type=\"model\">\n\
               <components>\n\
                 <component p:path=\"/3D/Objects/sub.model\" objectid=\"2\" p:UUID=\"00000001-0000-0000-0000-000000000002\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
               </components>\n\
             </object>\n\
           </resources>\n\
           <build>\n\
             <item objectid=\"100\" p:UUID=\"00000003-0000-0000-0000-000000000100\" transform=\"1 0 0 0 1 0 0 0 1 80 110 0\" printable=\"1\"/>\n\
             <item objectid=\"101\" p:UUID=\"00000003-0000-0000-0000-000000000101\" transform=\"1 0 0 0 1 0 0 0 1 140 110 0\" printable=\"1\"/>\n\
           </build>\n</model>\n";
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
fn model_settings_object_after_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let model_settings = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n\
         <object id=\"100\">\n\
           <metadata key=\"name\" value=\"box_a\"/>\n\
           <metadata key=\"extruder\" value=\"1\"/>\n\
           <part id=\"1\" subtype=\"normal_part\">\n\
             <metadata key=\"name\" value=\"part_1\"/>\n\
             <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
           </part>\n\
         </object>\n\
         <plate>\n\
           <metadata key=\"plater_id\" value=\"1\"/>\n\
           <metadata key=\"plater_name\" value=\"\"/>\n\
           <metadata key=\"locked\" value=\"false\"/>\n\
           <model_instance>\n\
             <metadata key=\"object_id\" value=\"100\"/>\n\
             <metadata key=\"instance_id\" value=\"0\"/>\n\
             <metadata key=\"identify_id\" value=\"100\"/>\n\
           </model_instance>\n\
           <model_instance>\n\
             <metadata key=\"object_id\" value=\"101\"/>\n\
             <metadata key=\"instance_id\" value=\"0\"/>\n\
             <metadata key=\"identify_id\" value=\"101\"/>\n\
           </model_instance>\n\
         </plate>\n\
         <object id=\"101\">\n\
           <metadata key=\"name\" value=\"box_b\"/>\n\
           <metadata key=\"extruder\" value=\"1\"/>\n\
           <metadata key=\"wall_loops\" value=\"3\"/>\n\
           <part id=\"2\" subtype=\"normal_part\">\n\
             <metadata key=\"name\" value=\"part_2\"/>\n\
             <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
           </part>\n\
         </object>\n</config>\n";
    slice_bytes(
        &runner,
        "model-settings-object-after-plate-",
        &build_two_box_3mf(model_settings),
    );
}

#[test]
fn model_settings_object_after_assemble_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let model_settings = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n\
         <object id=\"100\">\n\
           <metadata key=\"name\" value=\"box_a\"/>\n\
           <metadata key=\"extruder\" value=\"1\"/>\n\
           <part id=\"1\" subtype=\"normal_part\">\n\
             <metadata key=\"name\" value=\"part_1\"/>\n\
             <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
           </part>\n\
         </object>\n\
         <assemble>\n\
           <assemble_item object_id=\"100\" instance_id=\"0\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\" offset=\"0 0 0\"/>\n\
         </assemble>\n\
         <object id=\"101\">\n\
           <metadata key=\"name\" value=\"box_b\"/>\n\
           <metadata key=\"extruder\" value=\"1\"/>\n\
           <metadata key=\"wall_loops\" value=\"3\"/>\n\
           <part id=\"2\" subtype=\"normal_part\">\n\
             <metadata key=\"name\" value=\"part_2\"/>\n\
             <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
           </part>\n\
         </object>\n\
         <plate>\n\
           <metadata key=\"plater_id\" value=\"1\"/>\n\
           <metadata key=\"plater_name\" value=\"\"/>\n\
           <metadata key=\"locked\" value=\"false\"/>\n\
           <model_instance>\n\
             <metadata key=\"object_id\" value=\"100\"/>\n\
             <metadata key=\"instance_id\" value=\"0\"/>\n\
             <metadata key=\"identify_id\" value=\"100\"/>\n\
           </model_instance>\n\
           <model_instance>\n\
             <metadata key=\"object_id\" value=\"101\"/>\n\
             <metadata key=\"instance_id\" value=\"0\"/>\n\
             <metadata key=\"identify_id\" value=\"101\"/>\n\
           </model_instance>\n\
         </plate>\n\
         <assemble>\n\
           <assemble_item object_id=\"101\" instance_id=\"0\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\" offset=\"0 0 0\"/>\n\
         </assemble>\n</config>\n";
    slice_bytes(
        &runner,
        "model-settings-object-after-assemble-",
        &build_two_box_3mf(model_settings),
    );
}
