use std::fmt::Write;

use super::super::saved_assets::{PREVIEW_REFERENCES, plate_gcode_name};
use super::super::{ObjectEntry, PlateMaps, SlicedMembers};

pub(crate) fn write_package_plates(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    sliced: Option<&[SlicedMembers]>,
    (saved_instance_id, previews, plate_maps, plate_count): (
        Option<u32>,
        bool,
        &PlateMaps,
        Option<usize>,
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
        writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>").unwrap();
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
