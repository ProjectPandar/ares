use std::fmt::Write;

use super::super::super::model_settings::Metadata;
use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{ObjectEntry, SavedPlate, SlicedMembers};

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
    saved_plates: &[SavedPlate],
    skip_model: bool,
) {
    if let Some(plates) = sliced {
        for (index, plate) in plates.iter().enumerate() {
            write_plate(
                out,
                objects,
                PlateBlock {
                    plate_id: index + 1,
                    plater_name: "",
                    locked: false,
                    bed_type: None,
                    plate: Some(plate),
                    instances: &plate.object_ids,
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
                bed_type: None,
                plate: None,
                instances: &[],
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
                plate: None,
                instances: &instances,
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
    plate: Option<&'a SlicedMembers>,
    instances: &'a [(usize, u32, u32)],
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
    writeln!(
        out,
        "    <metadata key=\"gcode_file\" value=\"{gcode_file}\"/>"
    )
    .unwrap();
    if plate.is_some_and(|plate| plate.previews.is_some()) {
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
