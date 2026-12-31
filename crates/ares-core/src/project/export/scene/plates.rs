//! The `<plate>` entries of a saved scene, written as the GUI writes them.

use std::borrow::Cow;

use crate::ProjectBedType;
use crate::project::model_settings::Metadata;
use crate::project::plate_config::{
    own_imex_mode, own_locked, own_skirt_start_angle, parse_bed_type, parse_plate_filament_map,
    parse_plate_volume_map,
};

use super::super::saved_assets::PlateImages;
use super::{ObjectEntry, SceneLayout, xml};

impl SceneLayout<'_> {
    pub(in crate::project::export) fn write_plates(
        &self,
        out: &mut String,
        objects: &[ObjectEntry<'_>],
        images: Option<&PlateImages>,
    ) {
        // A plate's G-code paths and thumbnails belong to a sliced or rendered result, not to this model.
        const PLATE_FIELDS: &[&str] = &[
            "bed_type",
            "print_sequence",
            "first_layer_print_sequence",
            "other_layers_print_sequence",
            "other_layers_print_sequence_nums",
            "spiral_mode",
            "skirt_start_angle",
            "imex_parallel_mode",
            "imex_head_filament_map",
            "filament_map_mode",
            "filament_maps",
            "filament_volume_maps",
        ];
        for plate in &self.plates {
            let value = |key| {
                plate
                    .metadata
                    .iter()
                    .find(|item| item.key == key)
                    .map(|item| item.value.as_str())
            };
            out.push_str("  <plate>\n");
            xml::metadata(out, "    ", "plater_id", &plate.id.to_string());
            xml::metadata(
                out,
                "    ",
                "plater_name",
                value("plater_name").unwrap_or(""),
            );
            let locked = if own_locked(&plate.metadata) {
                "true"
            } else {
                "false"
            };
            xml::metadata(out, "    ", "locked", locked);
            let fields = PLATE_FIELDS.iter().filter_map(|&key| {
                plate_field(key, value(key), &plate.metadata).map(|value| (key, value))
            });
            for (key, value) in fields {
                xml::metadata(out, "    ", key, &value);
            }
            if let Some(images) = images {
                write_pictures(out, images, plate.id);
            }
            for instance in &plate.instances {
                out.push_str("    <model_instance>\n");
                xml::metadata(
                    out,
                    "      ",
                    "object_id",
                    &objects[instance.object].id.to_string(),
                );
                xml::metadata(out, "      ", "instance_id", &instance.ordinal.to_string());
                xml::metadata(out, "      ", "identify_id", &instance.identify.to_string());
                out.push_str("    </model_instance>\n");
            }
            out.push_str("  </plate>\n");
        }
    }
}

fn write_pictures(out: &mut String, images: &PlateImages, plate: u32) {
    for (key, path) in images.records(plate) {
        xml::metadata(out, "    ", key, &path);
    }
}

fn plate_field<'a>(
    key: &str,
    value: Option<&'a str>,
    metadata: &'a [Metadata],
) -> Option<Cow<'a, str>> {
    let wire = match key {
        "bed_type" => bed_type_wire(value?),
        "print_sequence" if value == Some("by default") => "by layer",
        "imex_parallel_mode" => own_imex_mode(metadata)?,
        "filament_map_mode" => match value {
            Some("Auto") | None => "Auto For Flush",
            Some(mode) => mode,
        },
        "filament_maps" => return Some(plate_map_wire(value?, parse_plate_filament_map)),
        "filament_volume_maps" => return Some(plate_map_wire(value?, parse_plate_volume_map)),
        "skirt_start_angle" => {
            return Some(Cow::Owned(crate::options::format_number(
                own_skirt_start_angle(metadata)?,
            )));
        }
        _ => value?,
    };
    Some(Cow::Borrowed(wire))
}

fn bed_type_wire(value: &str) -> &'static str {
    match parse_bed_type(value).unwrap_or(ProjectBedType::CoolPlate) {
        ProjectBedType::SupertackPlate => "Supertack Plate",
        ProjectBedType::CoolPlate => "Cool Plate",
        ProjectBedType::EngineeringPlate => "Engineering Plate",
        ProjectBedType::HighTempPlate => "High Temp Plate",
        ProjectBedType::TexturedPeiPlate => "Textured PEI Plate",
        ProjectBedType::TexturedCoolPlate => "Textured Cool Plate",
        ProjectBedType::DefaultPlate => "Default Plate",
    }
}

fn plate_map_wire(value: &str, parse: fn(&str) -> Option<Vec<i32>>) -> Cow<'_, str> {
    let Some(map) = parse(value) else {
        return Cow::Borrowed(value);
    };
    Cow::Owned(map.iter().map(i32::to_string).collect::<Vec<_>>().join(" "))
}
