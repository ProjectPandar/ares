use std::fmt::Write;

use super::super::super::model_settings::Metadata;
use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{EffectivePlate, ObjectEntry, PlateMaps, SavedPlate, SlicedMembers};
use crate::SlicedArchiveObject;

// Copies are written in source instance order (bbs_3mf.cpp:8828-8845), not
// schedule order: entries sharing one model object sort by their source
// instance index here.
pub(super) fn object_entries(objects: &[&SlicedArchiveObject]) -> String {
    let mut entries: Vec<(usize, usize, u32, String)> = Vec::new();
    for object in objects {
        for (ordinal, identify_id) in object.identify_ids.iter().enumerate() {
            let name = quick_xml::escape::escape(
                object
                    .gcode_names
                    .get(ordinal)
                    .and_then(Option::as_deref)
                    .unwrap_or(&object.name),
            )
            .into_owned();
            let source = object
                .instance_indices
                .get(ordinal)
                .copied()
                .unwrap_or(ordinal);
            entries.push((object.model_index, source, *identify_id, name));
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    let mut object_entries = String::new();
    for (_, _, identify_id, name) in entries {
        writeln!(
            object_entries,
            "    <object identify_id=\"{identify_id}\" name=\"{name}\" skipped=\"false\" />"
        )
        .unwrap();
    }
    object_entries
}

pub(in crate::project::export) fn write_metadata(
    out: &mut String,
    indent: &str,
    records: &[Metadata],
) {
    for Metadata { key, value } in records {
        super::metadata(out, indent, key, value);
    }
}

pub(crate) fn write_package_plates(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    sliced: Option<&[SlicedMembers]>,
    saved: (
        &[SavedPlate],
        bool,
        &PlateMaps,
        Option<usize>,
        Option<&str>,
        &[EffectivePlate],
    ),
    skip_model: bool,
) {
    let (saved_plates, previews, plate_maps, plate_count, fallback_bed_type, plate_settings) =
        saved;
    if let Some(plates) = sliced {
        let count = plate_count.unwrap_or(plates.len());
        for plate_id in 1..=count {
            let plate = plates
                .iter()
                .find(|member| member.plate as usize == plate_id);
            // bbs_3mf.cpp:8446-8454: each plate block carries its own
            // loaded bed type and print sequence, selected or not.
            let record = EffectivePlate::find(plate_settings, plate_id as u32);
            write_plate(
                out,
                objects,
                PlateBlock {
                    plate_id,
                    plater_name: "",
                    locked: false,
                    bed_type: record.map_or(fallback_bed_type, |record| record.bed_type.as_deref()),
                    print_sequence: record.and_then(|record| record.print_sequence.as_deref()),
                    plate,
                    instances: plate.map_or(&[], |plate| plate.object_ids.as_slice()),
                    previews,
                    plate_maps: None,
                },
                skip_model,
            );
        }
        return;
    }
    if saved_plates.is_empty() {
        write_plate(
            out,
            objects,
            PlateBlock {
                plate_id: 1,
                plater_name: "",
                locked: false,
                bed_type: fallback_bed_type,
                print_sequence: None,
                plate: None,
                instances: &[],
                previews,
                plate_maps: Some(plate_maps),
            },
            skip_model,
        );
        return;
    }
    for (index, plate) in saved_plates.iter().enumerate() {
        let instances: Vec<(usize, u32, u32)> = plate
            .instances
            .iter()
            .map(|&(model_index, identify_id)| (model_index, 0, identify_id))
            .collect();
        write_plate(
            out,
            objects,
            PlateBlock {
                plate_id: index + 1,
                plater_name: &plate.name,
                locked: plate.locked,
                bed_type: plate.bed_type.as_deref(),
                print_sequence: None,
                plate: None,
                instances: &instances,
                previews: previews && index == 0,
                plate_maps: (index == 0).then_some(plate_maps),
            },
            skip_model,
        );
    }
}

struct PlateBlock<'a> {
    plate_id: usize,
    plater_name: &'a str,
    locked: bool,
    bed_type: Option<&'a str>,
    print_sequence: Option<&'a str>,
    plate: Option<&'a SlicedMembers>,
    instances: &'a [(usize, u32, u32)],
    previews: bool,
    plate_maps: Option<&'a PlateMaps>,
}

fn write_plate(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    block: PlateBlock<'_>,
    skip_model: bool,
) {
    let plate_id = block.plate_id as u32;
    let plate = block.plate;
    let gcode_file = plate.map_or_else(String::new, |_| plate_gcode_name(plate_id));
    let name = quick_xml::escape::escape(block.plater_name);
    let locked = if block.locked { "true" } else { "false" };
    writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"{name}\"/>\n    <metadata key=\"locked\" value=\"{locked}\"/>").unwrap();
    if let Some(bed_type) = block.bed_type {
        super::metadata(out, "    ", "bed_type", bed_type);
    }
    if let Some(print_sequence) = block.print_sequence {
        super::metadata(out, "    ", "print_sequence", print_sequence);
    }
    writeln!(
        out,
        "    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>"
    )
    .unwrap();
    if let Some(filament_maps) = plate.and_then(|plate| plate.filament_maps.as_deref()) {
        let values = filament_maps
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        super::metadata(out, "    ", "filament_maps", &values);
    }
    if let Some(maps) = block.plate_maps {
        if let Some(value) = &maps.0 {
            super::metadata(out, "    ", "filament_maps", value);
        }
        if let Some(value) = &maps.1 {
            super::metadata(out, "    ", "filament_volume_maps", value);
        }
    }
    writeln!(
        out,
        "    <metadata key=\"gcode_file\" value=\"{gcode_file}\"/>"
    )
    .unwrap();
    if block.previews || plate.is_some_and(|plate| plate.previews.is_some()) {
        for (key, path) in PREVIEW_REFERENCES {
            super::metadata(out, "    ", key, path);
        }
    }
    for &(model_index, instance_index, identify_id) in
        if skip_model { &[][..] } else { block.instances }
    {
        let id = objects[model_index].id;
        writeln!(out, "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"{instance_index}\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>").unwrap();
    }
    out.push_str("  </plate>\n");
}
