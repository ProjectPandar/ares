//! Parity test for floating object with `layer_config_ranges.xml`
//! (empty leading `layer_candidates[0].model_parts` must not panic in `island_print_order`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_refusal, temp_root};
use crate::runner::OrcaRunner;

const BASE_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

fn build_floating_with_lcr_3mf() -> Vec<u8> {
    let verts = [
        (-8.0, -8.0, 0.0),
        (8.0, -8.0, 0.0),
        (8.0, 8.0, 0.0),
        (-8.0, 8.0, 0.0),
        (-8.0, -8.0, 4.33),
        (8.0, -8.0, 4.33),
        (8.0, 8.0, 4.33),
        (-8.0, 8.0, 4.33),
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
    let mut mesh = String::from("        <mesh>\n          <vertices>\n");
    for (x, y, z) in verts {
        mesh.push_str(&format!(
            "            <vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>\n"
        ));
    }
    mesh.push_str("          </vertices>\n          <triangles>\n");
    for (a, b, c) in tris {
        mesh.push_str(&format!(
            "            <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"
        ));
    }
    mesh.push_str("          </triangles>\n        </mesh>");

    let sub_model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\">\n\
           <resources>\n\
             <object id=\"1\" p:UUID=\"00000000-0000-0000-0000-000000000001\" type=\"model\">\n{mesh}\n    </object>\n\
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
           </resources>\n\
           <build>\n\
             <item objectid=\"100\" p:UUID=\"00000003-0000-0000-0000-000000000100\" transform=\"1 0 0 0 1 0 0 0 1 110 110 2.165\" printable=\"1\"/>\n\
           </build>\n</model>\n";
    let model_settings = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n\
         <object id=\"100\">\n\
           <metadata key=\"name\" value=\"box_float\"/>\n\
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
         </plate>\n</config>\n";
    let model_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
          <Relationship Target=\"/3D/Objects/sub.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>\n";
    let lcr_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <objects><object id=\"1\"><range min_z=\"1.000000\" max_z=\"2.500000\">\
        <option opt_key=\"layer_height\">0.12</option></range></object></objects>\n";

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
        ("Metadata/layer_config_ranges.xml", lcr_xml.as_bytes()),
    ] {
        out.start_file(name, opts).unwrap();
        out.write_all(data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn floating_object_with_layer_config_ranges_returns_native_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("floating-object-layer-config-ranges-");
    let project = root.join("input.3mf");
    fs::write(&project, build_floating_with_lcr_3mf()).unwrap();
    let argv = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 156);
}
