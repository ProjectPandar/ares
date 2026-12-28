//! Post-export G-code check warnings (`GLCanvas3D.cpp:12324-12538`,
//! `GCode.cpp:3011-3021,8165-8170`): last-layer Z, first-layer filaments from
//! the object/support emission, and belt designed-view containment.

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _, Write as _};

use ares_core::gcode_processor::GCodeCheckResult;
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

const CLASS: &[u8] = include_bytes!("../../../tests/parity/config-float-header/class.3mf");
const BELT: &[u8] = include_bytes!("../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const ENDPOINT: &[u8] =
    include_bytes!("../../../tests/parity/acceleration-jerk-variants/endpoint-contact.3mf");

fn rewrite_3mf(
    input: &[u8],
    edit: impl FnOnce(&mut Value, &mut BTreeMap<String, Vec<u8>>),
) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut entries = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        entries.insert(file.name().to_owned(), bytes);
    }
    let mut config: Value =
        serde_json::from_slice(entries.get("Metadata/project_settings.config").unwrap()).unwrap();
    edit(&mut config, &mut entries);
    entries.insert(
        "Metadata/project_settings.config".to_owned(),
        serde_json::to_vec(&config).unwrap(),
    );
    let mut output = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut output);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(name, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    output.into_inner()
}

fn replace_entry(entries: &mut BTreeMap<String, Vec<u8>>, name: &str, from: &str, to: &str) {
    let text = String::from_utf8(entries.get(name).unwrap().clone()).unwrap();
    assert!(text.contains(from), "{name} lacks {from:?}");
    entries.insert(name.to_owned(), text.replace(from, to).into_bytes());
}

async fn slice(project: Vec<u8>) -> GCodeCheckResult {
    ares_core::slice_project_plate_processed(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap()
    .result
    .gcode_check_result
}

#[tokio::test]
async fn by_object_uses_the_last_layer_not_the_highest_layer() {
    let project = rewrite_3mf(CLASS, |config, entries| {
        config["print_sequence"] = json!("by object");
        config["print_order"] = json!("as_obj_list");
        config["enable_prime_tower"] = json!("0");
        config["printable_height"] = json!("9.99995");
        // Object 4 is printed last and is 5 mm tall: scale its component Z by
        // 0.5 around -5 so the build transform's Z=5 puts it on the bed at 0..5.
        replace_entry(
            entries,
            "3D/3dmodel.model",
            "<component p:path=\"/3D/Objects/cube10.stl_2.model\" objectid=\"3\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>",
            "<component p:path=\"/3D/Objects/cube10.stl_2.model\" objectid=\"3\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 0.5 0 0 -2.5\"/>",
        );
        replace_entry(
            entries,
            "3D/3dmodel.model",
            "transform=\"1 0 0 0 1 0 0 0 1 110 104 5\"",
            "transform=\"1 0 0 0 1 0 0 0 1 6 6 5\"",
        );
    });
    let check = slice(project).await;
    assert_eq!(check.error_code, 0);
    assert!(
        !check.tool_height_outside,
        "the last object's last layer is 5 mm; the earlier 10 mm object must not set the warning"
    );
    assert!(
        check.toolpath_outside,
        "the plate-boundary warning is allowed by the low last-layer Z"
    );
}

#[tokio::test]
async fn by_object_first_layer_filaments_include_the_second_object() {
    let project = rewrite_3mf(CLASS, |config, _entries| {
        config["print_sequence"] = json!("by object");
        config["print_order"] = json!("as_obj_list");
        config["enable_prime_tower"] = json!("0");
        config["cool_plate_temp_initial_layer"] = json!(["60", "0"]);
    });
    let check = slice(project).await;
    assert_eq!(check.error_code, 0);
    assert_eq!(check.filament_printable_conflict, vec![1]);
}

#[tokio::test]
async fn primed_unused_filament_is_not_a_first_layer_conflict() {
    let project = rewrite_3mf(ENDPOINT, |config, entries| {
        config["enable_prime_tower"] = json!("1");
        config["wipe_tower_type"] = json!("type2");
        config["single_extruder_multi_material_priming"] = json!("1");
        config["cool_plate_temp_initial_layer"] = json!(["60", "0"]);
        config["wipe_tower_x"] = json!(["200"]);
        config["wipe_tower_y"] = json!(["0"]);
        // The filament-2 part starts at z=5: it is used above layer 1, so Type 2
        // priming prints it on the first layer, but no object/support on layer 1
        // uses it.
        replace_entry(
            entries,
            "Metadata/model_settings.config",
            "value=\"1 0 0 12 0 1 0 0 0 0 1 7.5 0 0 0 1\"",
            "value=\"1 0 0 12 0 1 0 0 0 0 1 12.5 0 0 0 1\"",
        );
        replace_entry(
            entries,
            "3D/3dmodel.model",
            "transform=\"1 0 0 0 1 0 0 0 1 12 0 7.5\"",
            "transform=\"1 0 0 0 1 0 0 0 1 12 0 12.5\"",
        );
    });
    let check = slice(project).await;
    assert_eq!(check.error_code, 0);
    assert!(
        check.filament_printable_conflict.is_empty(),
        "tower-only priming is not in m_initial_layer_extruders: {:?}",
        check.filament_printable_conflict
    );
}

#[tokio::test]
async fn long_belt_object_uses_designed_view_and_last_layer_print_z() {
    let project = rewrite_3mf(BELT, |config, entries| {
        config["belt_slice_rotation_angle"] = json!("30");
        replace_entry(
            entries,
            "3D/3dmodel.model",
            "transform=\"1 0 0 0 1 0 0 0 1 155 100 0\"",
            "transform=\"1 0 0 0 10 0 0 0 1 155 300 0\"",
        );
    });
    let check = slice(project).await;
    assert_eq!(check.error_code, 0);
    assert!(
        !check.toolpath_outside,
        "the designed-view box is inside the bed; slicing-frame Y is not the bed frame"
    );
    assert!(!check.tool_height_outside);
}
