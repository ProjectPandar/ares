//! `OrcaSlicer.cpp:557-559,6560-6574,6925-6932,7047-7055`: `result.json`
//! carries `layer_height`, `wall_loops`, and `sparse_infill_density` from
//! `m_print_config` on post-apply `CLI_NO_SUITABLE_OBJECTS` (`-50`, exit `206`),
//! while pre-apply empty/out-of-bounds plates keep zero summary fields.
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use crate::{
    artifacts,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const BASE_3MF: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-change-filament-extruder.3mf"
);

fn box_submodel_xml(object_id: u32) -> String {
    let verts = [
        (0.0, 0.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 10.0, 0.0),
        (0.0, 10.0, 0.0),
        (0.0, 0.0, 2.0),
        (10.0, 0.0, 2.0),
        (10.0, 10.0, 2.0),
        (0.0, 10.0, 2.0),
    ];
    let tris = [
        (0, 2, 1),
        (0, 3, 2),
        (4, 5, 6),
        (4, 6, 7),
        (0, 1, 5),
        (0, 5, 4),
        (2, 3, 7),
        (2, 7, 6),
        (0, 4, 7),
        (0, 7, 3),
        (1, 2, 6),
        (1, 6, 5),
    ];
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="{object_id}" type="model">
   <mesh>
    <vertices>
"#
    );
    for (x, y, z) in verts {
        xml.push_str(&format!(r#"     <vertex x="{x}" y="{y}" z="{z}"/>"#));
        xml.push('\n');
    }
    xml.push_str("    </vertices>\n    <triangles>\n");
    for (v1, v2, v3) in tris {
        xml.push_str(&format!(
            r#"     <triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#
        ));
        xml.push('\n');
    }
    xml.push_str("    </triangles>\n   </mesh>\n  </object>\n </resources>\n</model>\n");
    xml
}

fn build_two_plate_3mf(plate1_item_xml: &str, plate1_instance_xml: &str) -> Vec<u8> {
    let mut base = zip::ZipArchive::new(Cursor::new(BASE_3MF)).unwrap();
    let mut settings_bytes = Vec::new();
    base.by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut settings_bytes)
        .unwrap();
    let mut settings: serde_json::Value = serde_json::from_slice(&settings_bytes).unwrap();
    settings.as_object_mut().unwrap().insert(
        "change_filament_gcode".to_owned(),
        serde_json::Value::String("; toolchange T[next_extruder]\n".to_owned()),
    );

    let sub1 = box_submodel_xml(1);
    let sub2 = box_submodel_xml(1);
    let root_model = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="Application">OrcaSlicer-2.5.0</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="2" p:UUID="00000000-0000-0000-0000-000000000002" type="model">
   <components>
    <component p:path="/3D/Objects/object_1.model" objectid="1" p:UUID="00000000-0000-0000-0000-000000000012" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>
  <object id="4" p:UUID="00000000-0000-0000-0000-000000000004" type="model">
   <components>
    <component p:path="/3D/Objects/object_2.model" objectid="1" p:UUID="00000000-0000-0000-0000-000000000014" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>
 </resources>
 <build p:UUID="00000000-0000-0000-0000-000000000099">
{plate1_item_xml}
  <item objectid="4" p:UUID="00000000-0000-0000-0000-000000000104" transform="1 0 0 0 1 0 0 0 1 435.2 128 0" printable="1"/>
 </build>
</model>
"#
    );

    let model_settings = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
 <object id="2">
  <metadata key="name" value="plate1_box"/>
  <metadata key="extruder" value="1"/>
  <part id="1" subtype="normal_part">
   <metadata key="name" value="plate1_box"/>
   <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
  </part>
 </object>
 <object id="4">
  <metadata key="name" value="plate2_box"/>
  <metadata key="extruder" value="1"/>
  <part id="1" subtype="normal_part">
   <metadata key="name" value="plate2_box"/>
   <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
  </part>
 </object>
 <plate>
  <metadata key="plater_id" value="1"/>
  <metadata key="plater_name" value=""/>
  <metadata key="locked" value="false"/>
{plate1_instance_xml}
 </plate>
 <plate>
  <metadata key="plater_id" value="2"/>
  <metadata key="plater_name" value=""/>
  <metadata key="locked" value="false"/>
  <model_instance>
   <metadata key="object_id" value="4"/>
   <metadata key="instance_id" value="0"/>
   <metadata key="identify_id" value="102"/>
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
 <Relationship Target="/3D/Objects/object_1.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
 <Relationship Target="/3D/Objects/object_2.model" Id="rel-2" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in [
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("3D/3dmodel.model", root_model.as_bytes()),
        ("3D/_rels/3dmodel.model.rels", model_rels.as_bytes()),
        ("3D/Objects/object_1.model", sub1.as_bytes()),
        ("3D/Objects/object_2.model", sub2.as_bytes()),
        ("Metadata/model_settings.config", model_settings.as_bytes()),
    ] {
        writer.start_file(name, opts).unwrap();
        writer.write_all(body).unwrap();
    }
    writer
        .start_file("Metadata/project_settings.config", opts)
        .unwrap();
    writer
        .write_all(&serde_json::to_vec_pretty(&settings).unwrap())
        .unwrap();
    writer.finish().unwrap().into_inner()
}

fn assert_no_suitable_objects_matches_native(
    runner: &OrcaRunner,
    prefix: &str,
    archive: &[u8],
    slice_arg: &str,
    expect_populated_summary: bool,
) {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("project.3mf");
    fs::write(&input, archive).unwrap();
    let argv: [OsString; 5] = [
        "--slice".into(),
        slice_arg.into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(206),
        "expected Native exit 206 for {prefix}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        inventory(&native_cwd.join("out")),
        "{root:?}"
    );
    let native_bytes = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_bytes = fs::read(ares_cwd.join("out/result.json")).unwrap();
    let native_json: serde_json::Value = serde_json::from_slice(&native_bytes).unwrap();
    let has_summary = native_json["wall_loops"].as_i64().unwrap() > 0;
    assert_eq!(
        has_summary, expect_populated_summary,
        "unexpected Native summary state in {native_json}"
    );
    assert_eq!(
        result_comparison_bytes(&ares_bytes),
        result_comparison_bytes(&native_bytes),
        "result.json differs at {root:?}"
    );
}

#[test]
fn unprintable_plate_populates_result_json_summary_fields_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let archive = build_two_plate_3mf(
        r#"  <item objectid="2" p:UUID="00000000-0000-0000-0000-000000000102" transform="1 0 0 0 1 0 0 0 1 128 128 0" printable="0"/>"#,
        r#"  <model_instance>
   <metadata key="object_id" value="2"/>
   <metadata key="instance_id" value="0"/>
   <metadata key="identify_id" value="101"/>
  </model_instance>"#,
    );
    assert_no_suitable_objects_matches_native(&runner, "unprintable-slice0-", &archive, "0", true);
    assert_no_suitable_objects_matches_native(&runner, "unprintable-slice1-", &archive, "1", true);
}

#[test]
fn empty_and_out_of_bounds_plates_keep_zero_result_json_summary_fields_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let empty_plate = build_two_plate_3mf("", "");
    assert_no_suitable_objects_matches_native(&runner, "empty-plate1-", &empty_plate, "0", false);

    let oob_plate = build_two_plate_3mf(
        r#"  <item objectid="2" p:UUID="00000000-0000-0000-0000-000000000102" transform="1 0 0 0 1 0 0 0 1 900 128 0" printable="1"/>"#,
        r#"  <model_instance>
   <metadata key="object_id" value="2"/>
   <metadata key="instance_id" value="0"/>
   <metadata key="identify_id" value="101"/>
  </model_instance>"#,
    );
    assert_no_suitable_objects_matches_native(&runner, "oob-plate1-", &oob_plate, "1", false);
}
