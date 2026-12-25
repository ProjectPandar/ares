use std::fmt::Write;

use super::super::super::model_settings::Metadata;
use super::super::saved_assets::{PREVIEW_KEYS, PreviewPolicy, plate_gcode_name, preview_paths};
use super::super::{EffectivePlate, ObjectEntry, PlateMaps, SavedPlates, SlicedMembers};
use crate::{ProjectFilamentMapMode, gcode_processor::PlateInstance};

pub(super) fn object_entries(instances: &[PlateInstance]) -> String {
    let mut object_entries = String::new();
    for instance in instances {
        let identify_id = instance.identify_id;
        let name = quick_xml::escape::escape(&instance.name);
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
    saved: SavedPlates<'_>,
    skip_model: bool,
) {
    let (saved_plates, preview, plate_count, fallback_bed_type, plate_settings) = saved;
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
                    plater_name: record.map_or("", |record| &record.name),
                    locked: record.is_some_and(|record| record.locked),
                    bed_type: record.map_or(fallback_bed_type, |record| record.bed_type.as_deref()),
                    print_sequence: record.and_then(|record| record.print_sequence.as_deref()),
                    plate,
                    instances: plate.map_or_else(
                        || record.map_or(&[][..], |record| &record.instances),
                        |plate| &plate.object_ids,
                    ),
                    preview: preview
                        .filter(|(plate, _)| *plate == plate_id as u32)
                        .map(|(_, mode)| mode),
                    options: record.map_or(&[], |r| r.options.as_slice()),
                    plate_maps: plate
                        .map(|member| &member.plate_maps)
                        .or_else(|| record.map(|record| &record.maps)),
                    map_mode: record.map_or(ProjectFilamentMapMode::AutoForFlush, |record| {
                        record.map_mode
                    }),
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
                preview: None,
                options: &[],
                plate_maps: None,
                map_mode: ProjectFilamentMapMode::AutoForFlush,
            },
            skip_model,
        );
        return;
    }
    for (index, plate) in saved_plates.iter().enumerate() {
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
                instances: &plate.instances,
                preview: preview
                    .filter(|(plate, _)| *plate == index as u32 + 1)
                    .map(|(_, mode)| mode),
                options: &plate.options,
                plate_maps: Some(&plate.maps),
                map_mode: plate.map_mode,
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
    preview: Option<PreviewPolicy>,
    options: &'a [(&'static str, String)],
    plate_maps: Option<&'a PlateMaps>,
    map_mode: ProjectFilamentMapMode,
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
    for (key, value) in block.options {
        // utils.cpp:1661–1681 preserves IMEX attribute whitespace across XML parsing.
        write!(out, "    <metadata key=\"{key}\" value=\"").unwrap();
        for ch in value.chars() {
            match ch {
                '"' => out.push_str("&quot;"),
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '\r' => out.push_str("&#xD;"),
                '\n' => out.push_str("&#xA;"),
                '\t' => out.push_str("&#x9;"),
                _ => out.push(ch),
            }
        }
        out.push_str("\"/>\n");
    }
    let map_mode = serde_json::to_value(block.map_mode).unwrap();
    super::metadata(out, "    ", "filament_map_mode", map_mode.as_str().unwrap());
    if let Some(maps) = block.plate_maps {
        if let Some(value) = &maps.0 {
            super::metadata(
                out,
                "    ",
                "filament_maps",
                &super::super::map_values(value),
            );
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
    if let Some(mode) = block.preview {
        for (index, (key, path)) in PREVIEW_KEYS
            .into_iter()
            .zip(preview_paths(plate_id))
            .enumerate()
        {
            if mode.writes_field(index) {
                super::metadata(out, "    ", key, &path);
            }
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
