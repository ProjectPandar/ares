use std::fmt::Write;

use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{ObjectEntry, SlicedMembers};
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

pub(crate) fn write_package_plates(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    sliced: Option<&[SlicedMembers]>,
    saved_instance_id: Option<u32>,
    skip_model: bool,
) {
    let plates = sliced.map_or_else(|| vec![None], |plates| plates.iter().map(Some).collect());
    for (index, plate) in plates.into_iter().enumerate() {
        let plate_id = index + 1;
        let gcode_file = plate.map_or_else(String::new, |_| plate_gcode_name(plate_id as u32));
        writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>").unwrap();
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
        let saved_object = saved_instance_id.map(|id| (0, 0, id));
        let object_ids = plate.map_or(saved_object.as_slice(), |plate| plate.object_ids.as_slice());
        for &(model_index, instance_index, identify_id) in
            if skip_model { &[][..] } else { object_ids }
        {
            let id = objects[model_index].id;
            writeln!(out, "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"{instance_index}\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>").unwrap();
        }
        out.push_str("  </plate>\n");
    }
}
