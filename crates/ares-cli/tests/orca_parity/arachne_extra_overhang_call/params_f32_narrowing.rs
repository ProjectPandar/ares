//! `Arachne/WallToolPaths.hpp:29-36` & `WallToolPaths.cpp:52-75,98-101,529`:
//! `WallToolPathsParams` narrows percentage-derived mm parameters through `float`
//! (`f32`) before `scaled<coord_t>(float)` truncation.

use std::io::{Cursor, Read, Write};

use serde_json::json;

use crate::{
    OrcaRunner,
    runner::native_api_cli::{NativeCase, sha},
};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-extra-overhang/arachne-control.3mf");

const WEDGE_MODEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">
   <mesh>
    <vertices>
     <vertex x="-20" y="-1.5" z="-0.6"/>
     <vertex x="20" y="-0.07" z="-0.6"/>
     <vertex x="20" y="0.07" z="-0.6"/>
     <vertex x="-20" y="1.5" z="-0.6"/>
     <vertex x="-20" y="-1.5" z="0.6"/>
     <vertex x="20" y="-0.07" z="0.6"/>
     <vertex x="20" y="0.07" z="0.6"/>
     <vertex x="-20" y="1.5" z="0.6"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1"/>
     <triangle v1="0" v2="3" v3="2"/>
     <triangle v1="4" v2="5" v3="6"/>
     <triangle v1="4" v2="6" v3="7"/>
     <triangle v1="0" v2="1" v3="5"/>
     <triangle v1="0" v2="5" v3="4"/>
     <triangle v1="2" v2="3" v3="7"/>
     <triangle v1="2" v2="7" v3="6"/>
     <triangle v1="0" v2="4" v3="7"/>
     <triangle v1="0" v2="7" v3="3"/>
     <triangle v1="1" v2="2" v3="6"/>
     <triangle v1="1" v2="6" v3="5"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build/>
</model>
"#;

fn project(min_bead_width: &str, min_feature_size: &str, wall_transition_length: &str) -> Vec<u8> {
    assert_eq!(
        sha(BASE),
        "0f6cac9cd2e66be4b28ca80edfeab5bcc713609d99ddebd08dbedb364ed6d8cc"
    );
    let mut reader = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "3D/Objects/cube10.stl_1.model" {
            bytes = WEDGE_MODEL.as_bytes().to_vec();
        } else if file.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings["wall_generator"] = json!("arachne");
            settings["min_bead_width"] = json!(min_bead_width);
            settings["min_feature_size"] = json!(min_feature_size);
            settings["wall_transition_length"] = json!(wall_transition_length);
            bytes = serde_json::to_vec_pretty(&settings).unwrap();
        }
        writer
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default()
                    .last_modified_time(zip::DateTime::default())
                    .compression_method(file.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, min_bead_width: &str, min_feature_size: &str, wall_transition_length: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = project(min_bead_width, min_feature_size, wall_transition_length);
    let case = NativeCase::slice(&runner, &input, &format!("arachne-f32-params-{label}-"));
    for (key, value) in [
        ("wall_generator", "arachne"),
        ("min_bead_width", min_bead_width),
        ("min_feature_size", min_feature_size),
        ("wall_transition_length", wall_transition_length),
    ] {
        assert!(
            case.native.contains(&format!("; {key} = {value}\n")),
            "{label}: missing expected config header {key} = {value} at {:?}",
            case.root
        );
    }
    assert!(
        case.native.contains(";WIDTH:") || case.native.contains("; LINE_WIDTH: "),
        "{label}: expected variable-width Arachne width markers at {:?}",
        case.root
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 10, 20, 0, 0, 0,
    ));
}

#[test]
fn arachne_min_bead_width_65_matches_f32_narrowed_scaling() {
    check("mbw65-mfs10-wtl40", "65%", "10%", "40%");
}

#[test]
fn arachne_min_bead_width_75_control_matches_exact_scaling() {
    check("mbw75-mfs25-wtl50", "75%", "25%", "50%");
}
