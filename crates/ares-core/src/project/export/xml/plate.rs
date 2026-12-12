use serde::Serialize;

use crate::SlicedArchive;

pub(in crate::project::export) fn plate_json(
    archive: &SlicedArchive,
    first_print_object_id: u32,
    logical_filament: u32,
    plate_setting: Option<&super::super::package::EffectivePlate>,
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
        bed_type: &'a str,
        filament_colors: Vec<String>,
        filament_ids: Vec<u32>,
        first_extruder: i32,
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
    // OrcaSlicer.cpp:7982-8005: the plate's effective bed type and
    // sequential state; a sequential plate has no single first
    // extruder (ToolOrdering.cpp:1247).
    let is_seq_print = plate_setting.is_some_and(|plate| plate.is_seq_print);
    Plate {
        bbox_all,
        bbox_objects,
        bed_type: plate_setting.map_or("cool_plate", |plate| plate.json_bed_type),
        // OrcaSlicer.cpp:8045-8049: the plate's used-filament
        // records, in ascending processor filament id order.
        filament_colors: archive
            .slice_filaments_info
            .iter()
            .map(|info| info.color.clone())
            .collect(),
        filament_ids: archive
            .slice_filaments_info
            .iter()
            .map(|info| info.id)
            .collect(),
        first_extruder: if is_seq_print {
            -1
        } else {
            logical_filament as i32
        },
        first_layer_time: 0.0,
        is_seq_print,
        nozzle_diameter: f64::from(archive.nozzle_diameter),
        version: 2,
    }
    .serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes,
        crate::project::json_float::PlateJsonFormatter,
    ))
    .expect("plate metadata is serializable");
    bytes
}
