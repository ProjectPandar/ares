use serde::Serialize;
use std::fmt::Write;

use super::super::ObjectEntry;
use super::super::SlicedMembers;
use super::super::saved_assets::PREVIEW_REFERENCES;
use super::metadata;
use crate::SlicedArchive;

pub(in crate::project::export) fn plate_json(
    archive: &SlicedArchive,
    first_print_object_id: u32,
    logical_filament: u32,
) -> Vec<u8> {
    #[derive(Serialize)]
    struct Object<'a> {
        area: f64,
        bbox: [f64; 4],
        id: u32,
        layer_height: f64,
        name: &'a str,
    }
    #[derive(Serialize)]
    struct Plate<'a> {
        bbox_all: [f64; 4],
        bbox_objects: Vec<Object<'a>>,
        bed_type: &'static str,
        filament_colors: [String; 1],
        filament_ids: [u32; 1],
        first_extruder: u32,
        first_layer_time: f32,
        is_seq_print: bool,
        nozzle_diameter: f64,
        version: u32,
    }
    let bbox_all = archive
        .objects
        .iter()
        .map(|object| object.bounds)
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        .expect("sliced plate has objects");
    let bbox_objects = archive
        .objects
        .iter()
        .enumerate()
        .map(|(index, object)| Object {
            area: f64::from(object.area),
            bbox: object.bounds,
            id: first_print_object_id + index as u32,
            layer_height: f64::from(object.layer_height),
            name: &object.name,
        })
        .collect();
    let mut bytes = Vec::new();
    Plate {
        bbox_all,
        bbox_objects,
        bed_type: "cool_plate",
        filament_colors: [archive.filament_color.clone()],
        filament_ids: [0],
        first_extruder: logical_filament,
        first_layer_time: 0.0,
        is_seq_print: false,
        nozzle_diameter: f64::from(archive.nozzle_diameter),
        version: 2,
    }
    .serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes,
        super::super::json_float::PlateJsonFormatter,
    ))
    .expect("plate metadata is serializable");
    bytes
}

pub(super) fn write_package_plates(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    sliced: Option<&[SlicedMembers]>,
    (saved_instance_ids, previews, plate_maps): (&[(usize, u32)], bool, &super::super::PlateMaps),
    skip_model: bool,
) {
    let plates = sliced.map_or_else(|| vec![None], |plates| plates.iter().map(Some).collect());
    for (index, plate) in plates.into_iter().enumerate() {
        let plate_id = index + 1;
        let gcode_file = plate
            .map(|_| format!("Metadata/plate_{plate_id}.gcode"))
            .unwrap_or_default();
        writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>").unwrap();
        if let Some(bed_type) = &plate_maps.2 {
            metadata(out, "    ", "bed_type", bed_type);
        }
        writeln!(
            out,
            "    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>"
        )
        .unwrap();
        if let Some(maps) = &plate_maps.0 {
            metadata(out, "    ", "filament_maps", maps);
        }
        if let Some(maps) = &plate_maps.1 {
            metadata(out, "    ", "filament_volume_maps", maps);
        }
        writeln!(
            out,
            "    <metadata key=\"gcode_file\" value=\"{gcode_file}\"/>"
        )
        .unwrap();
        if previews || plate.is_some_and(|plate| plate.previews.is_some()) {
            for (key, path) in PREVIEW_REFERENCES {
                metadata(out, "    ", key, path);
            }
        }
        let object_ids = plate.map_or(saved_instance_ids, |plate| plate.object_ids.as_slice());
        for &(model_index, identify_id) in if skip_model { &[][..] } else { object_ids } {
            let id = objects[model_index].id;
            writeln!(out, "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>").unwrap();
        }
        out.push_str("  </plate>\n");
    }
}
