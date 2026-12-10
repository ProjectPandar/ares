use std::fmt::Write;

use super::super::super::model_settings::Metadata;
use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{ObjectEntry, SlicedMembers};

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
    saved: (&[(usize, u32)], Option<&str>),
    skip_model: bool,
) {
    let (saved_instance_ids, plate_bed_type) = saved;
    let plates = sliced.map_or_else(|| vec![None], |plates| plates.iter().map(Some).collect());
    for (index, plate) in plates.into_iter().enumerate() {
        let plate_id = index + 1;
        let gcode_file = plate.map_or_else(String::new, |_| plate_gcode_name(plate_id as u32));
        writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>").unwrap();
        if let Some(bed_type) = plate_bed_type {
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
        let saved: Vec<(usize, u32, u32)> = saved_instance_ids
            .iter()
            .map(|&(index, id)| (index, 0, id))
            .collect();
        let object_ids = plate.map_or(saved.as_slice(), |plate| plate.object_ids.as_slice());
        for &(model_index, instance_index, identify_id) in
            if skip_model { &[][..] } else { object_ids }
        {
            let id = objects[model_index].id;
            writeln!(out, "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"{instance_index}\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>").unwrap();
        }
        out.push_str("  </plate>\n");
    }
}
