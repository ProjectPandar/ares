use serde::Serialize;

use crate::SlicedArchive;

pub(in crate::project::export) fn plate_json(
    archive: &SlicedArchive,
    first_print_object_id: u32,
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
    let mut bbox_objects: Vec<_> = archive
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
    if let Some((id, bbox)) = archive.wipe_tower {
        // OrcaSlicer.cpp:8027–8040 supplies only name, id and bbox for the tower.
        bbox_objects.push(Object {
            area: 0.0,
            bbox,
            id,
            layer_height: 0.0,
            name: "wipe_tower",
        });
    }
    let bbox_all = bbox_objects
        .iter()
        .map(|object| object.bbox)
        // BoundingBox.hpp:25–26 and BoundingBox.cpp:99–111 skip reversed corners.
        .filter(|[x0, y0, x1, y1]| x0 < x1 && y0 < y1)
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        // BoundingBox.hpp:25 defaults min = max = 0 and BoundingBox.cpp:98-111
        // ignores undefined boxes, so an empty union is written as zeros.
        .unwrap_or([0.0; 4]);
    let mut bytes = Vec::new();
    // OrcaSlicer.cpp:7982-7992 resolves a plate's own sequence first, then
    // the refreshed global preset carried by the sliced archive.
    let is_seq_print = match plate_setting {
        Some(plate) => match plate.print_sequence.as_deref() {
            Some("by object") => true,
            Some(_) => false,
            None => archive.print_sequence_by_object,
        },
        None => archive.print_sequence_by_object,
    };
    let bed_type = match plate_setting {
        Some(plate) => plate.json_bed_type,
        None => archive.json_bed_type.as_ref(),
    };
    Plate {
        bbox_all,
        bbox_objects,
        bed_type,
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
        first_extruder: archive.first_extruder,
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
