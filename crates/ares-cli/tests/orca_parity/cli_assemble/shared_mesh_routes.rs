use std::{
    fs,
    io::{Cursor, Read},
};

use super::{
    route_harness::parity_fixture,
    shared_mesh::{compare_export_case, zip_members},
};
use crate::runner::OrcaRunner;

fn member(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut output)
        .unwrap();
    output
}

fn inline_saved_shared() -> Vec<u8> {
    let source = fs::read(parity_fixture("saved-painted/pshared.3mf")).unwrap();
    let model = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021">
 <metadata name="Application">BambuStudio-02.06.00.51</metadata>
 <metadata name="OrcaSlicer">2.4.2</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="1" type="model"><mesh>{}</mesh></object>
  <object id="2" type="model"><components><component objectid="1"/></components></object>
  <object id="3" type="model"><components><component objectid="1"/></components></object>
 </resources>
 <build>
  <item objectid="2" transform="1 0 0 0 1 0 0 0 1 110 110 0" printable="1" auto_drop="1"/>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 130 130 0" printable="1" auto_drop="1"/>
 </build>
</model>"#,
        shared_mesh_fragment(),
    );
    let settings = String::from_utf8(member(&source, "Metadata/model_settings.config")).unwrap();
    let settings = settings.replace(
        r#"<metadata key="source_file" value="cube10.stl"/>"#,
        r#"<metadata key="source_file" value="inline.stl"/>"#,
    );
    zip_members(&[
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", &model),
        ("Metadata/model_settings.config", settings.as_str()),
        (
            "Metadata/project_settings.config",
            std::str::from_utf8(&member(&source, "Metadata/project_settings.config")).unwrap(),
        ),
    ])
}

fn shared_mesh_fragment() -> &'static str {
    concat!(
        r#"<vertices>"#,
        r#"<vertex x="-5" y="-5" z="-5"/><vertex x="5" y="-5" z="-5"/>"#,
        r#"<vertex x="5" y="5" z="-5"/><vertex x="-5" y="5" z="-5"/>"#,
        r#"<vertex x="-5" y="-5" z="5"/><vertex x="5" y="-5" z="5"/>"#,
        r#"<vertex x="5" y="5" z="5"/><vertex x="-5" y="5" z="5"/>"#,
        r#"</vertices><triangles>"#,
        r#"<triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="3" v3="2"/>"#,
        r#"<triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/>"#,
        r#"<triangle v1="0" v2="1" v3="5"/><triangle v1="0" v2="5" v3="4"/>"#,
        r#"<triangle v1="1" v2="2" v3="6"/><triangle v1="1" v2="6" v3="5"/>"#,
        r#"<triangle v1="2" v2="3" v3="7"/><triangle v1="2" v2="7" v3="6"/>"#,
        r#"<triangle v1="3" v2="0" v3="4"/><triangle v1="3" v2="4" v3="7"/>"#,
        r#"</triangles>"#,
    )
}

#[test]
fn saved_main_model_shared_meshes_match_native_and_round_trip() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = inline_saved_shared();
    for (label, args, sliced) in [
        (
            "inline-saved-unsliced",
            &["--export-3mf", "out.3mf", "input.3mf"][..],
            false,
        ),
        (
            "inline-saved-sliced",
            &["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"][..],
            true,
        ),
    ] {
        compare_export_case(
            &runner,
            label,
            args,
            &[("input.3mf", input.as_slice())],
            sliced,
        );
    }
}
