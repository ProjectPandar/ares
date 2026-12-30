use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, PlaterSession, PlaterValidation, SliceError, SlicerContext,
    validate_plater_plate,
};

pub const CANTILEVER: &[u8] =
    include_bytes!("../../../../tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf");
pub const TWO_EXTRUDER: &[u8] =
    include_bytes!("../../../../tests/parity/prime-tower-warning/two-extruder.3mf");
pub const H2D: &[u8] =
    include_bytes!("../../../../tests/parity/brim-extruder-printable/single-pla-right.3mf");
pub const IDEX_COPY: &[u8] =
    include_bytes!("../../../../tests/parity/imex-plate-routing/whole-file/idex-copy-standard.3mf");

pub fn rewrite(source: &[u8], edit: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let bytes = edit(entry.name(), bytes);
        output
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub fn one_instance_two_extruder() -> Vec<u8> {
    rewrite(TWO_EXTRUDER, |name, bytes| {
        let mut text = String::from_utf8(bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let start = text
                .find("  <item objectid=\"2\" p:UUID=\"0000000f")
                .unwrap();
            let end = start + text[start..].find("/>\n").unwrap() + 3;
            text.replace_range(start..end, "");
        } else if name == "Metadata/model_settings.config" {
            let start = text.find("    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"1\"/>").unwrap();
            let end = start + text[start..].find("</model_instance>\n").unwrap() + 18;
            text.replace_range(start..end, "");
        }
        text.into_bytes()
    })
}

pub fn one_instance_two_extruder_at_tower(x: u32, y: u32) -> Vec<u8> {
    let base = one_instance_two_extruder();
    rewrite(&base, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut text = String::from_utf8(bytes).unwrap();
        text = text.replace(
            r#""wipe_tower_x": ["15"]"#,
            &format!(r#""wipe_tower_x": ["{x}"]"#),
        );
        text = text.replace(
            r#""wipe_tower_y": ["220"]"#,
            &format!(r#""wipe_tower_y": ["{y}"]"#),
        );
        text.into_bytes()
    })
}

pub fn two_same_name_objects() -> Vec<u8> {
    rewrite(CANTILEVER, |name, bytes| {
        let mut text = String::from_utf8(bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let object = text
                .find("  <object id=\"2\"")
                .and_then(|start| {
                    text[start..]
                        .find("  </object>\n")
                        .map(|len| (start, start + len + 11))
                })
                .unwrap();
            let duplicated = text[object.0..object.1]
                .replace("id=\"2\"", "id=\"4\"")
                .replace("00000001-61cb", "00000004-61cb");
            text.insert_str(object.1, &duplicated);
            text = text.replace(
                "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\" printable=\"1\" auto_drop=\"1\"/>",
                "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 215 110 0\" printable=\"1\" auto_drop=\"1\"/>\n  <item objectid=\"4\" p:UUID=\"00000004-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 215 110 0\" printable=\"1\" auto_drop=\"1\"/>",
            );
        } else if name == "Metadata/model_settings.config" {
            let object = text
                .find("  <object id=\"2\">")
                .and_then(|start| {
                    text[start..]
                        .find("  </object>\n")
                        .map(|len| (start, start + len + 11))
                })
                .unwrap();
            let duplicated = text[object.0..object.1].replace("id=\"2\"", "id=\"4\"");
            text.insert_str(object.1, &duplicated);
            text = text.replace(
                "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>",
                "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>\n    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"15\"/>\n    </model_instance>",
            );
        }
        text.into_bytes()
    })
}

pub fn two_plates_straddling() -> Vec<u8> {
    rewrite(CANTILEVER, |name, bytes| {
        if name == "Metadata/project_settings.config" {
            let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            value["printable_area"] = serde_json::json!(["0x0", "50x0", "50x50", "0x50"]);
            value["printable_height"] = serde_json::json!("100");
            return serde_json::to_vec(&value).unwrap();
        }
        let mut text = String::from_utf8(bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let object = text
                .find("  <object id=\"2\"")
                .and_then(|start| {
                    text[start..]
                        .find("  </object>\n")
                        .map(|len| (start, start + len + 11))
                })
                .unwrap();
            let duplicated = text[object.0..object.1]
                .replace("id=\"2\"", "id=\"4\"")
                .replace("00000001-61cb", "00000004-61cb");
            text.insert_str(object.1, &duplicated);
            text = text.replace(
                "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\" printable=\"1\" auto_drop=\"1\"/>",
                "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 85 25 0\" printable=\"1\" auto_drop=\"1\"/>\n  <item objectid=\"4\" p:UUID=\"00000004-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 55 25 0\" printable=\"1\" auto_drop=\"1\"/>",
            );
        } else if name == "Metadata/model_settings.config" {
            let object = text
                .find("  <object id=\"2\">")
                .and_then(|start| {
                    text[start..]
                        .find("  </object>\n")
                        .map(|len| (start, start + len + 11))
                })
                .unwrap();
            let mut duplicated = text[object.0..object.1].replace("id=\"2\"", "id=\"4\"");
            duplicated = duplicated.replace(
                "<metadata key=\"name\" value=\"cantilever-with-gap\"/>",
                "<metadata key=\"name\" value=\"straddler\"/>",
            );
            text.insert_str(object.1, &duplicated);
            text = text.replace(
                "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>",
                "    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"15\"/>\n    </model_instance>",
            );
            let plate_end = text.find("  </plate>\n").unwrap();
            text.insert_str(plate_end, "  </plate>\n  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    <metadata key=\"gcode_file\" value=\"\"/>\n    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>\n");
        }
        text.into_bytes()
    })
}

pub fn sinking_cantilever() -> Vec<u8> {
    rewrite(CANTILEVER, |name, bytes| {
        let mut text = String::from_utf8(bytes).unwrap();
        if name == "3D/3dmodel.model" {
            text = text.replace(
                "transform=\"1 0 0 0 1 0 0 0 1 110 110 0\"",
                "transform=\"0 0 -1 0 1 0 1 0 0 222 110 -5\"",
            );
        }
        text.into_bytes()
    })
}

pub fn two_extruder_areas(area: &str) -> ConfigOverrides {
    ConfigOverrides::from_json(
        format!(
            r#"{{"extruder_printable_area":["0x0,350x0,350x320,0x320","{}"],"extruder_printable_height":["320","325"]}}"#,
            area
        )
        .as_bytes(),
    )
    .unwrap()
}

pub async fn validate(
    session: &PlaterSession,
    overrides: &ConfigOverrides,
) -> Result<ares_core::PlateValidationOutcome, SliceError> {
    validate_plater_plate(
        session,
        PlaterValidation {
            plate: None,
            overrides,
        },
        SlicerContext::new(0),
    )
    .await
}

pub fn placement_of(
    result: Result<ares_core::PlateValidationOutcome, SliceError>,
) -> ares_core::PlacementNotices {
    match result {
        Ok(outcome) => outcome.placement,
        Err(error) => error.validation_placement().cloned().unwrap_or_default(),
    }
}

pub fn idex_by_object_two_colours() -> Vec<u8> {
    const IDEX_TWO: &[u8] =
        include_bytes!("../../../../tests/parity/imex-plate-routing/idex-two-colours.3mf");
    rewrite(IDEX_TWO, |name, bytes| {
        if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let text = text.replace(
                "<metadata key=\"imex_parallel_mode\" value=\"primary\" />",
                "<metadata key=\"imex_parallel_mode\" value=\"copy\" /><metadata key=\"print_sequence\" value=\"by object\" />",
            );
            return text
                .replace(
                    "<metadata key=\"imex_parallel_mode\" value=\"primary\" /><model_instance>",
                    "<metadata key=\"imex_parallel_mode\" value=\"copy\" /><metadata key=\"print_sequence\" value=\"by object\" /><model_instance>",
                )
                .into_bytes();
        }
        bytes
    })
}

pub const IDEX_TWO_COLOURS: &[u8] =
    include_bytes!("../../../../tests/parity/imex-plate-routing/idex-two-colours.3mf");

pub fn idex_second_below_bed() -> Vec<u8> {
    rewrite(IDEX_TWO_COLOURS, |name, bytes| {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            return text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 174 263 0\" printable=\"1\" auto_drop=\"1\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 174 263 -2.00005\" printable=\"1\" auto_drop=\"0\"",
                )
                .into_bytes();
        }
        bytes
    })
}
