use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::cli_no_check::run;
use super::{PROJECT, compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

const OVERHANG_SUBMODEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">
   <mesh>
    <vertices>
     <vertex x="-7" y="-4.5" z="-5"/>
     <vertex x="7" y="-4.5" z="-5"/>
     <vertex x="7" y="-4.5" z="-2"/>
     <vertex x="-2" y="-4.5" z="-2"/>
     <vertex x="-2" y="-4.5" z="2"/>
     <vertex x="5" y="-4.5" z="2"/>
     <vertex x="5" y="-4.5" z="5"/>
     <vertex x="-7" y="-4.5" z="5"/>
     <vertex x="-5" y="4.5" z="-5"/>
     <vertex x="9" y="4.5" z="-5"/>
     <vertex x="9" y="4.5" z="-2"/>
     <vertex x="0" y="4.5" z="-2"/>
     <vertex x="0" y="4.5" z="2"/>
     <vertex x="7" y="4.5" z="2"/>
     <vertex x="7" y="4.5" z="5"/>
     <vertex x="-5" y="4.5" z="5"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="1" v3="2"/><triangle v1="0" v2="2" v3="3"/>
     <triangle v1="0" v2="3" v3="7"/><triangle v1="3" v2="4" v3="7"/>
     <triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/>
     <triangle v1="8" v2="10" v3="9"/><triangle v1="8" v2="11" v3="10"/>
     <triangle v1="8" v2="15" v3="11"/><triangle v1="11" v2="15" v3="12"/>
     <triangle v1="12" v2="14" v3="13"/><triangle v1="12" v2="15" v3="14"/>
     <triangle v1="0" v2="9" v3="1"/><triangle v1="0" v2="8" v3="9"/>
     <triangle v1="1" v2="10" v3="2"/><triangle v1="1" v2="9" v3="10"/>
     <triangle v1="2" v2="11" v3="3"/><triangle v1="2" v2="10" v3="11"/>
     <triangle v1="3" v2="12" v3="4"/><triangle v1="3" v2="11" v3="12"/>
     <triangle v1="4" v2="13" v3="5"/><triangle v1="4" v2="12" v3="13"/>
     <triangle v1="5" v2="14" v3="6"/><triangle v1="5" v2="13" v3="14"/>
     <triangle v1="6" v2="15" v3="7"/><triangle v1="6" v2="14" v3="15"/>
     <triangle v1="7" v2="8" v3="0"/><triangle v1="7" v2="15" v3="8"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build/>
</model>
"#;

fn two_plate_tree_support_project() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().to_owned();
        if name == "3D/Objects/cube10.stl_1.model" {
            bytes = OVERHANG_SUBMODEL.as_bytes().to_vec();
        } else if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["enable_support"] = json!("1");
            settings["support_type"] = json!("tree(auto)");
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn verify(selection: &str, gcode_name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("tree-support-plate-origin-s{selection}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("two-plates-tree.3mf");
    fs::write(&input, two_plate_tree_support_project()).unwrap();
    let argv: [OsString; 5] = [
        "--slice".into(),
        selection.into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let expected = outputs(&root.join("native/cwd"), true, &[gcode_name]);
    let actual = outputs(&root.join("ares/cwd"), true, &[gcode_name]);
    compare(&expected, &actual, false, &root);
}

#[test]
fn tree_support_on_first_plate_matches_native() {
    verify("1", "plate_1.gcode");
}

#[test]
fn tree_support_on_second_plate_translates_machine_border_by_plate_origin() {
    verify("2", "plate_2.gcode");
}
