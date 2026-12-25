//! PrintApply.cpp:2188-2206 / GCode.cpp:4346: extrusion-width header blocks
//! reflect each object's own PrintObjectRegions rather than shared toolpath regions.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_lcr(base: &[u8], lcr_xml: Option<&str>) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if name == "Metadata/layer_config_ranges.xml" && lcr_xml.is_some() {
                continue;
            }
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        if let Some(xml) = lcr_xml {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer
                .start_file("Metadata/layer_config_ranges.xml", options)
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, lcr_xml: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("header-print-regions-{label}-"));
    let base = fs::read(repo_root().join("tests/parity/per-object-skirt/disjoint.3mf")).unwrap();
    let project = patch_lcr(&base, lcr_xml);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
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
fn header_print_regions_two_objects_single_lcr_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1">
    <range min_z="2" max_z="6">
      <option opt_key="layer_height">0.2</option>
      <option opt_key="wall_loops">3</option>
    </range>
  </object>
</objects>
"#;
    check_case("single-lcr", Some(xml));
}

#[test]
fn header_print_regions_two_objects_distinct_lcr_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1">
    <range min_z="2" max_z="6">
      <option opt_key="layer_height">0.2</option>
      <option opt_key="wall_loops">3</option>
    </range>
  </object>
  <object id="2">
    <range min_z="1" max_z="3">
      <option opt_key="layer_height">0.2</option>
      <option opt_key="wall_loops">4</option>
    </range>
  </object>
</objects>
"#;
    check_case("distinct-lcr", Some(xml));
}

#[test]
fn header_print_regions_two_objects_no_lcr_control_matches_native() {
    check_case("no-lcr", None);
}
