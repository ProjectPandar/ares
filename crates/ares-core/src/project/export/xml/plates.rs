use std::fmt::Write;

use super::super::super::model_settings::Metadata;
use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{ObjectEntry, PlateMaps, SlicedMembers};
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
    (saved_instance_ids, previews, plate_maps, plate_count, plate_bed_type): (
        &[(usize, u32)],
        bool,
        &PlateMaps,
        Option<usize>,
        Option<&str>,
    ),
    skip_model: bool,
) {
    let count = plate_count.unwrap_or_else(|| sliced.map_or(1, <[_]>::len));
    for plate_id in 1..=count {
        let plate = sliced.and_then(|members| {
            members
                .iter()
                .find(|member| member.plate as usize == plate_id)
        });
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
        if let Some(maps) = &plate_maps.0 {
            super::metadata(out, "    ", "filament_maps", maps);
        }
        if let Some(maps) = &plate_maps.1 {
            super::metadata(out, "    ", "filament_volume_maps", maps);
        }
        writeln!(
            out,
            "    <metadata key=\"gcode_file\" value=\"{gcode_file}\"/>"
        )
        .unwrap();
        if previews || plate.is_some_and(|plate| plate.previews.is_some()) {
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
