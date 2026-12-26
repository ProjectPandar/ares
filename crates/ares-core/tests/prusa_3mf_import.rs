//! PrusaSlicer `.3mf` archive import (`Format/3mf.cpp:396-415, 842, 2233-2289`).

use std::io::{Cursor, Write};

use ares_core::{
    ConfigOverrides, LoadStrategy, ProfileSliceRequest, ProjectVolumeType, ThreeMfOrigin,
};
use serde_json::json;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

fn catalog() -> String {
    json!({"vendors": [{
        "id": "SyntheticCurrent",
        "index": {
            "name": "SyntheticCurrent",
            "machine_model_list": [{"name": "SyntheticCube", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}]
        },
        "files": {
            "model.json": {"name": "SyntheticCube", "nozzle_diameter": "0.4"},
            "machine.json": {
                "type": "machine",
                "name": "current-machine",
                "from": "system",
                "instantiation": "true",
                "printer_model": "SyntheticCube",
                "printer_variant": "0.4",
                "nozzle_diameter": [0.4],
                "layer_change_gcode": "G92 E0",
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process",
                "name": "current-process",
                "from": "system",
                "instantiation": "true",
                "layer_height": "0.2"
            },
            "filament.json": {
                "type": "filament",
                "name": "current-filament",
                "from": "system",
                "instantiation": "true",
                "filament_diameter": [1.75]
            }
        }
    }], "imports": []})
    .to_string()
}

fn cube_mesh_xml(count: usize) -> String {
    let mut vertices = String::new();
    let mut triangles = String::new();
    let box_tris: [(usize, usize, usize); 12] = [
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
    for i in 0..count {
        let ox = (i * 15) as f32;
        let pts = [
            (ox, 0.0, 0.0),
            (ox + 10.0, 0.0, 0.0),
            (ox + 10.0, 10.0, 0.0),
            (ox, 10.0, 0.0),
            (ox, 0.0, 10.0),
            (ox + 10.0, 0.0, 10.0),
            (ox + 10.0, 10.0, 10.0),
            (ox, 10.0, 10.0),
        ];
        for (x, y, z) in pts {
            vertices.push_str(&format!(
                "          <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"
            ));
        }
        let base = i * 8;
        for (a, b, c) in box_tris {
            triangles.push_str(&format!(
                "          <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
                base + a,
                base + b,
                base + c
            ));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" xmlns:slic3rpe=\"http://schemas.slic3r.org/3mf/2017/06\">\n\
           <metadata name=\"Application\">PrusaSlicer-2.8.0</metadata>\n\
           <metadata name=\"slic3rpe:Version3mf\">1</metadata>\n\
           <resources>\n\
             <object id=\"1\" type=\"model\">\n\
               <mesh>\n\
                 <vertices>\n{vertices}        </vertices>\n\
                 <triangles>\n{triangles}        </triangles>\n\
               </mesh>\n\
             </object>\n\
           </resources>\n\
           <build>\n\
             <item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 50 50 0\" printable=\"1\"/>\n\
           </build>\n\
         </model>\n"
    )
}

fn build_prusa_3mf(cube_count: usize, config_entry_path: &str, model_config_xml: &str) -> Vec<u8> {
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
                  <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
                </Relationships>\n";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
                           <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
                           <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\n\
                         </Types>\n";
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(content_types.as_bytes()).unwrap();
        zip.start_file("_rels/.rels", opts).unwrap();
        zip.write_all(rels.as_bytes()).unwrap();
        zip.start_file("3D/3dmodel.model", opts).unwrap();
        zip.write_all(cube_mesh_xml(cube_count).as_bytes()).unwrap();
        zip.start_file(config_entry_path, opts).unwrap();
        zip.write_all(model_config_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

async fn import_prusa(bytes: Vec<u8>) -> ares_core::ThreeMfImport {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    ares_core::import_three_mf(
        bytes,
        LoadStrategy::LOAD_MODEL,
        ProfileSliceRequest {
            filename: "prusa_case.3mf",
            catalog_json: &catalog,
            selection_json: SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .expect("Prusa 3MF import should succeed")
}

#[tokio::test]
async fn prusa_3mf_parses_upstream_volume_types_case_insensitive_config_and_unnamed_dedup() {
    let config = "\
<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<config>
  <object id=\"1\">
    <metadata type=\"object\" key=\"name\" value=\"Assembly\"/>
    <volume firstid=\"0\" lastid=\"11\">
      <metadata type=\"volume\" key=\"volume_type\" value=\"ModelPart\"/>
    </volume>
    <volume firstid=\"12\" lastid=\"23\">
      <metadata type=\"volume\" key=\"name\" value=\"Cutout\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"NegativeVolume\"/>
    </volume>
    <volume firstid=\"24\" lastid=\"35\">
      <metadata type=\"volume\" key=\"name\" value=\"\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"ParameterModifier\"/>
    </volume>
    <volume firstid=\"36\" lastid=\"47\">
      <metadata type=\"volume\" key=\"volume_type\" value=\"SupportEnforcer\"/>
    </volume>
    <volume firstid=\"48\" lastid=\"59\">
      <metadata type=\"volume\" key=\"name\" value=\"Blocker\"/>
      <metadata type=\"volume\" key=\"modifier\" value=\"1\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"SupportBlocker\"/>
    </volume>
    <volume firstid=\"60\" lastid=\"71\">
      <metadata type=\"volume\" key=\"name\" value=\"LegacyMod\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"1\"/>
    </volume>
    <volume firstid=\"72\" lastid=\"83\">
      <metadata type=\"volume\" key=\"name\" value=\"ModifierFlag\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"NegativeVolume\"/>
      <metadata type=\"volume\" key=\"modifier\" value=\"1\"/>
    </volume>
    <volume firstid=\"84\" lastid=\"95\">
      <metadata type=\"volume\" key=\"name\" value=\"UnknownFallback\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"FutureCustomType\"/>
    </volume>
    <volume firstid=\"96\" lastid=\"107\">
      <metadata type=\"volume\" key=\"name\" value=\"InlineSeam\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"precise_seam_center\"/>
    </volume>
    <volume firstid=\"108\" lastid=\"119\">
      <metadata type=\"volume\" key=\"name\" value=\"DeferredSeam\"/>
      <metadata type=\"volume\" key=\"precise_seam_type\" value=\"precise_seam_enforced\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"ParameterModifier\"/>
    </volume>
    <volume firstid=\"120\" lastid=\"131\">
      <metadata type=\"volume\" key=\"name\" value=\"IgnoredSeamOnPart\"/>
      <metadata type=\"volume\" key=\"precise_seam_type\" value=\"precise_seam_blocked\"/>
      <metadata type=\"volume\" key=\"volume_type\" value=\"ModelPart\"/>
    </volume>
  </object>
</config>
";
    let bytes = build_prusa_3mf(11, "Metadata/slic3r_pe_model.config", config);
    let imported = import_prusa(bytes).await;
    assert_eq!(imported.info.origin, ThreeMfOrigin::Prusa);
    let objects = imported.model.objects();
    assert_eq!(objects.len(), 1);
    let volumes = objects[0].volumes();
    assert_eq!(volumes.len(), 11);

    let observed: Vec<(&str, ProjectVolumeType, Option<String>)> = volumes
        .iter()
        .map(|v| {
            (
                v.name(),
                v.volume_type(),
                v.precise_seam().map(|s| format!("{s:?}")),
            )
        })
        .collect();
    assert_eq!(
        observed,
        vec![
            ("Assembly", ProjectVolumeType::ModelPart, None),
            ("Cutout", ProjectVolumeType::NegativeVolume, None),
            ("Assembly_2", ProjectVolumeType::ParameterModifier, None),
            ("Assembly_3", ProjectVolumeType::SupportEnforcer, None),
            ("Blocker", ProjectVolumeType::SupportBlocker, None),
            ("LegacyMod", ProjectVolumeType::ParameterModifier, None),
            ("ModifierFlag", ProjectVolumeType::ParameterModifier, None),
            ("UnknownFallback", ProjectVolumeType::ModelPart, None),
            (
                "InlineSeam",
                ProjectVolumeType::ParameterModifier,
                Some("Center".to_owned()),
            ),
            (
                "DeferredSeam",
                ProjectVolumeType::ParameterModifier,
                Some("Enforced".to_owned()),
            ),
            ("IgnoredSeamOnPart", ProjectVolumeType::ModelPart, None),
        ]
    );
}
