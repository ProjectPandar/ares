use std::fmt::Write;

use super::{BAMBU_VERSION, DECL, ORCA_VERSION};
use crate::gcode_processor::SavedSlotProjection;
use crate::{PresetCatalogHandle, ProcessedGCode, SlicedArchive};

pub(in crate::project::export) fn slice_info(
    archive: &SlicedArchive,
    processed: &ProcessedGCode,
    plate: u32,
    filament_map: &[i32],
    (slot, catalog): (Option<SavedSlotProjection>, Option<&PresetCatalogHandle>),
) -> String {
    // PartPlate.cpp:8470–8481: integer seconds and std::to_string(float).
    let prediction = processed.result.print_statistics.normal_time as u32;
    let first_layer_time = format!("{:.6}", processed.result.initial_layer_time);
    let label_object_enabled = archive.label_object_enabled;
    let weight = processed.print_statistics.total_weight;
    let weight = if weight == 0.0 {
        String::new()
    } else {
        format!("{weight:.2}")
    };
    let (layer_filament, used_m, used_g) = slot.map_or(
        (
            0,
            processed.print_statistics.total_used_filament / 1000.0,
            processed.print_statistics.total_weight,
        ),
        |slot| (slot.logical_filament, slot.used_m, slot.used_g),
    );
    // OrcaSlicer.cpp:7417–7426 translates the plate record, not the project config.
    let filament_id = archive.filament_id.as_str();
    let tray_id = catalog
        .filter(|_| archive.bbl_printer)
        .map_or(filament_id, |catalog| {
            catalog.bambu_filament_id(filament_id)
        });
    let last_layer = archive.layer_count.saturating_sub(1);
    let filament_maps = archive
        .saved_filament_maps
        .as_deref()
        .unwrap_or(filament_map)
        .iter()
        .map(i32::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    let limit_filament_maps = std::iter::repeat_n("0", filament_map.len())
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = archive.objects.iter().collect::<Vec<_>>();
    objects.sort_by_key(|object| object.model_index);
    let mut object_entries = String::new();
    for object in objects {
        for (ordinal, identify_id) in object.identify_ids.iter().enumerate() {
            let name = quick_xml::escape::escape(
                object
                    .gcode_names
                    .get(ordinal)
                    .and_then(Option::as_deref)
                    .unwrap_or(&object.name),
            );
            writeln!(
                object_entries,
                "    <object identify_id=\"{identify_id}\" name=\"{name}\" skipped=\"false\" />"
            )
            .unwrap();
        }
    }
    let warning = if processed.result.bed_temperature_too_high {
        "    <warning msg=\"bed_temperature_too_high_than_filament\" level=\"3\" error_code =\"1000C001\"  />\n"
    } else {
        ""
    };
    format!(
        "{DECL}<config>\n  <header>\n    <header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\n    <header_item key=\"X-BBL-Client-Version\" value=\"{BAMBU_VERSION}\"/>\n    <header_item key=\"OrcaSlicer-Version\" value=\"{ORCA_VERSION}\"/>\n  </header>\n  <plate>\n    <metadata key=\"index\" value=\"{plate}\"/>\n    <metadata key=\"extruder_type\" value=\"0\"/>\n    <metadata key=\"nozzle_volume_type\" value=\"0\"/>\n    <metadata key=\"printer_model_id\" value=\"\"/>\n    <metadata key=\"nozzle_diameters\" value=\"{:.1}\"/>\n    <metadata key=\"timelapse_type\" value=\"0\"/>\n    <metadata key=\"prediction\" value=\"{prediction}\"/>\n    <metadata key=\"weight\" value=\"{weight}\"/>\n    <metadata key=\"first_layer_time\" value=\"{first_layer_time}\"/>\n    <metadata key=\"outside\" value=\"false\"/>\n    <metadata key=\"support_used\" value=\"false\"/>\n    <metadata key=\"label_object_enabled\" value=\"{label_object_enabled}\"/>\n    <metadata key=\"enable_filament_dynamic_map\" value=\"false\"/>\n    <metadata key=\"has_filament_switcher\" value=\"false\"/>\n    <metadata key=\"filament_maps\" value=\"{filament_maps}\"/>\n    <metadata key=\"limit_filament_maps\" value=\"{limit_filament_maps}\"/>\n{object_entries}    <filament id=\"1\" tray_info_idx=\"{}\" type=\"{}\" color=\"{}\" used_m=\"{used_m:.2}\" used_g=\"{used_g:.2}\" group_id=\"0\" nozzle_diameter=\"{:.2}\" volume_type=\"Standard\" used_for_object=\"true\" used_for_support=\"false\"/>\n{warning}    <nozzle id=\"0\" extruder_id=\"1\" nozzle_diameter=\"{:.1}\" volume_type=\"Standard\"/>\n    <layer_filament_lists>\n      <layer_filament_list filament_list=\"{layer_filament}\" layer_ranges=\"0 {last_layer}\" />\n    </layer_filament_lists>\n  </plate>\n</config>\n",
        archive.nozzle_diameter,
        tray_id,
        archive.filament_type,
        archive.filament_color,
        archive.nozzle_diameter,
        archive.nozzle_diameter,
    )
}
