use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, PlaterValidation,
    SlicerContext, slice_plater_plate, validate_plater_plate,
};
use serde_json::json;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>"#;
const ROOT_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/root.model" Id="r1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;
const MODEL_SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
 <object id="2">
  <metadata key="name" value="tetra"/>
  <part id="1" subtype="normal_part"><metadata key="name" value="tetra"/><metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/></part>
 </object>
 <plate>
  <metadata key="plater_id" value="1"/>
  <model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="133"/></model_instance>
 </plate>
 <assemble><assemble_item object_id="2" instance_id="0" transform="1 0 0 0 1 0 0 0 1 0 0 0" offset="0 0 0"/></assemble>
</config>"#;
const SLICE_INFO: &str =
    r#"<config><header><header_item key="OrcaSlicer-Version" value="2.4.2"/></header></config>"#;
const FILAMENT_SEQUENCE: &str =
    r#"{"plate_1":{"sequence":[],"nozzle_sequence":[],"optimal_assignment":[]}}"#;

const SINKING_TETRA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="2" type="model"><mesh><vertices>
   <vertex x="20" y="0" z="-0.0001"/>
   <vertex x="0" y="-2" z="1"/>
   <vertex x="0" y="2" z="1"/>
   <vertex x="2" y="0" z="1"/>
  </vertices><triangles>
   <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
   <triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
  </triangles></mesh></object>
 </resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;

const SINKING_TETRA_EDGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="2" type="model"><mesh><vertices>
   <vertex x="30" y="0" z="-1"/>
   <vertex x="0" y="-2" z="1"/>
   <vertex x="0" y="2" z="1"/>
   <vertex x="2" y="0" z="1"/>
  </vertices><triangles>
   <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
   <triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
  </triangles></mesh></object>
 </resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;

const ABOVE_TETRA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="2" type="model"><mesh><vertices>
   <vertex x="20" y="0" z="0"/>
   <vertex x="0" y="-2" z="1"/>
   <vertex x="0" y="2" z="1"/>
   <vertex x="2" y="0" z="1"/>
  </vertices><triangles>
   <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
   <triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
  </triangles></mesh></object>
 </resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="1"/></build>
</model>"#;

fn circle_area(radius: f64) -> Vec<String> {
    (0..72)
        .map(|index| {
            let angle = index as f64 * std::f64::consts::TAU / 72.0;
            format!("{:.5}x{:.5}", radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

fn project_3mf(model: &str, settings: serde_json::Value) -> Vec<u8> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write as _;
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default();
        for (path, bytes) in [
            ("[Content_Types].xml", CONTENT_TYPES.as_bytes().to_vec()),
            ("_rels/.rels", ROOT_RELATIONSHIPS.as_bytes().to_vec()),
            ("3D/root.model", model.as_bytes().to_vec()),
            (
                "Metadata/model_settings.config",
                MODEL_SETTINGS.as_bytes().to_vec(),
            ),
            ("Metadata/slice_info.config", SLICE_INFO.as_bytes().to_vec()),
            (
                "Metadata/filament_sequence.json",
                FILAMENT_SEQUENCE.as_bytes().to_vec(),
            ),
            (
                "Metadata/project_settings.config",
                settings.to_string().into_bytes(),
            ),
        ] {
            writer.start_file(path, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    buffer.into_inner()
}

fn base_settings(area: Vec<String>) -> serde_json::Value {
    json!({
        "printer_settings_id": "Test Printer",
        "print_settings_id": "Std",
        "filament_settings_id": ["PLA"],
        "filament_type": ["PLA"],
        "filament_colour": ["#FF0000"],
        "nozzle_diameter": ["0.4"],
        "printable_area": area,
        "printable_height": "200",
        "print_sequence": "by layer",
        "enable_prime_tower": "0",
        "use_relative_e_distances": "0",
        "layer_change_gcode": ""
    })
}

async fn placement_for(model: &str, settings: serde_json::Value) -> ares_core::PlacementNotices {
    let session = PlaterSession::load(project_3mf(model, settings)).unwrap();
    let result = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: Some(1),
            overrides: &ConfigOverrides::default(),
        },
        SlicerContext::new(0),
    )
    .await;
    match result {
        Ok(outcome) => outcome.placement,
        Err(error) => error.validation_placement().cloned().unwrap_or_default(),
    }
}

#[tokio::test]
async fn vertex_at_scene_epsilon_limit_is_checked_on_circle_convex_and_custom_beds() {
    let beds = [
        circle_area(15.0),
        vec!["0x-15".into(), "15x0".into(), "0x15".into(), "-15x0".into()],
        vec![
            "-15x-15".into(),
            "15x-15".into(),
            "15x15".into(),
            "-15x15".into(),
            "-10x0".into(),
        ],
    ];
    for area in beds {
        let placement = placement_for(SINKING_TETRA, base_settings(area)).await;
        assert!(
            placement
                .object_clashed
                .as_deref()
                .is_some_and(|text| text.contains("tetra")),
            "{placement:?}"
        );
    }
}

#[tokio::test]
async fn circle_extruder_area_excludes_the_object_on_a_round_bed() {
    let mut settings = base_settings(circle_area(100.0));
    settings["nozzle_diameter"] = json!(["0.4", "0.4"]);
    settings["extruder_printable_area"] =
        json!([circle_area(15.0).join(","), circle_area(15.0).join(",")]);
    settings["extruder_printable_height"] = json!(["200", "200"]);
    let mut session = PlaterSession::load(project_3mf(ABOVE_TETRA, settings)).unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2]))
        .unwrap();
    let outcome = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: Some(1),
            overrides: &ConfigOverrides::default(),
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert!(
        outcome.placement.right_extruder_unprintable.is_some(),
        "{:?}",
        outcome.placement
    );
}

#[tokio::test]
async fn sinking_edge_crossing_also_blocks_the_window_slice() {
    let mut session =
        PlaterSession::load(project_3mf(SINKING_TETRA, base_settings(circle_area(15.0)))).unwrap();
    let error = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &ConfigOverrides::default(),
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(error, ares_core::SliceError::EmptyVolumeBeforeApply),
        "{error:?}"
    );
}

#[tokio::test]
async fn sinking_edge_crossing_outside_round_convex_and_custom_beds_is_colliding() {
    let beds = [
        circle_area(15.0),
        vec!["0x-15".into(), "15x0".into(), "0x15".into(), "-15x0".into()],
        vec![
            "-15x-15".into(),
            "15x-15".into(),
            "15x15".into(),
            "-15x15".into(),
            "-10x0".into(),
        ],
    ];
    for area in beds {
        let placement = placement_for(SINKING_TETRA_EDGE, base_settings(area)).await;
        assert!(
            placement
                .object_clashed
                .as_deref()
                .is_some_and(|text| text.contains("tetra")),
            "{placement:?}"
        );
    }
}
