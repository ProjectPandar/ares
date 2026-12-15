use super::super::{DEFAULT_SLICED_FILAMENT_MAP, map_values};
use super::{BAMBU_VERSION, DECL, ORCA_VERSION};
use crate::{PresetCatalogHandle, ProcessedGCode, SlicedArchive};

pub(in crate::project::export) fn slice_info(
    archive: &SlicedArchive,
    processed: &ProcessedGCode,
    plate: u32,
    plate_map: Option<&[i32]>,
    catalog: Option<&PresetCatalogHandle>,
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
    // bbs_3mf.cpp:8905-8928: one <filament> line per used-filament
    // record, in record order. OrcaSlicer.cpp:7417-7426 translates
    // the tray id of each plate record, not the project config.
    let vectors = &archive.slice_info_vectors;
    // bbs_3mf.cpp:8802–8807 uses the plate map before the config fallback.
    let heads = plate_map
        .filter(|map| !map.is_empty())
        .or(archive.saved_filament_maps.as_deref())
        .unwrap_or(DEFAULT_SLICED_FILAMENT_MAP);
    let mut filament_lines = String::new();
    for info in &archive.slice_filaments_info {
        let tray_id = catalog
            .filter(|_| archive.bbl_printer)
            .map_or(info.filament_id.as_str(), |catalog| {
                catalog.bambu_filament_id(&info.filament_id)
            });
        // bbs_3mf.cpp:8876–8915. The mapped head supplies the exact
        // configured diameter unless a cluster has a stamped diameter.
        let head = heads
            .get(info.id as usize)
            .copied()
            .filter(|&v| v > 0)
            .map_or(0, |v| (v - 1) as usize);
        let groups = if info.nozzle.group_ids.is_empty() {
            head.to_string()
        } else {
            info.nozzle
                .group_ids
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        let diameter = if vectors.has_multi_nozzle_extruder && info.nozzle.diameter > 0.0 {
            info.nozzle.diameter
        } else {
            vectors
                .nozzle_diameters
                .get(head)
                .or_else(|| vectors.nozzle_diameters.first())
                .copied()
                .unwrap_or_default()
        };
        let volume = if info.nozzle.volume.is_empty() {
            vectors
                .nozzle_volume_types
                .get(head)
                .or_else(|| vectors.nozzle_volume_types.first())
                .map_or("", |&id| crate::NozzleVolumeType::name_for_id(id))
        } else {
            info.nozzle.volume
        };
        filament_lines.push_str(&format!(
            "    <filament id=\"{}\" tray_info_idx=\"{tray_id}\" type=\"{}\" color=\"{}\" used_m=\"{:.2}\" used_g=\"{:.2}\" group_id=\"{groups}\" nozzle_diameter=\"{diameter:.2}\" volume_type=\"{volume}\" used_for_object=\"{}\" used_for_support=\"{}\"/>\n",
            info.id + 1,
            info.filament_type,
            info.color,
            info.used_m,
            info.used_g,
            info.used_for_object,
            info.used_for_support,
        ));
    }
    // bbs_3mf.cpp:8930–8943 writes virtual slots between physical records and warnings.
    for info in &archive.mixed_filaments_info {
        filament_lines.push_str(&format!(
            "    <mixed_filament id=\"{}\" type=\"{}\" color=\"{}\" components=\"{}\"/>\n",
            info.id, info.filament_type, info.color, info.components,
        ));
    }
    let extruder_types = map_values(&vectors.extruder_types);
    let nozzle_volume_types = map_values(&vectors.nozzle_volume_types);
    let nozzle_diameters = vectors.diameter_list();
    let filament_maps = map_values(heads);
    let limit_line = if vectors.limit_filament_maps.is_empty() {
        String::new()
    } else {
        let limits = vectors
            .limit_filament_maps
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        format!("    <metadata key=\"limit_filament_maps\" value=\"{limits}\"/>\n")
    };
    let mut objects = archive.objects.iter().collect::<Vec<_>>();
    objects.sort_by_key(|object| object.model_index);
    let object_entries = super::plates::object_entries(&objects);
    // GCodeProcessor.cpp:8256-8270,8325-8338: warnings in emission
    // order; a not-generate-timelapse warning also drives
    // timelapse_type to -1 (bbs_3mf.cpp:8742-8746).
    let timelapse_code = processed.result.timelapse_warning_code;
    let mut warning = String::new();
    if processed.result.bed_temperature_too_high {
        warning.push_str(
            "    <warning msg=\"bed_temperature_too_high_than_filament\" level=\"3\" error_code =\"1000C001\"  />\n",
        );
    }
    if timelapse_code & 1 != 0 {
        warning.push_str(
            "    <warning msg=\"not_generate_timelapse\" level=\"1\" error_code =\"10014001\"  />\n",
        );
    }
    if timelapse_code & 2 != 0 {
        warning.push_str(
            "    <warning msg=\"not_generate_timelapse\" level=\"1\" error_code =\"10014002\"  />\n",
        );
    }
    if timelapse_code & 4 != 0 {
        warning.push_str(
            "    <warning msg=\"smooth_timelapse_without_prime_tower\" level=\"2\" error_code =\"10018004\"  />\n",
        );
    }
    let timelapse_type = if timelapse_code & 3 != 0 { -1 } else { 0 };
    let support_used = archive.support_used;
    // bbs_3mf.cpp:8967-8989: emitted only when the plate carries
    // layer entries (GCode.cpp:4964-5015), one line per entry.
    let mut layer_lists = String::new();
    if !archive.layer_filaments.is_empty() {
        layer_lists.push_str("    <layer_filament_lists>\n");
        for (filaments, ranges) in &archive.layer_filaments {
            let list = filaments
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            let ranges = ranges
                .iter()
                .map(|(first, last)| format!("{first} {last}"))
                .collect::<Vec<_>>()
                .join(",");
            layer_lists.push_str(&format!(
                "      <layer_filament_list filament_list=\"{list}\" layer_ranges=\"{ranges}\" />\n"
            ));
        }
        layer_lists.push_str("    </layer_filament_lists>\n");
    }
    format!(
        "{DECL}<config>\n  <header>\n    <header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\n    <header_item key=\"X-BBL-Client-Version\" value=\"{BAMBU_VERSION}\"/>\n    <header_item key=\"OrcaSlicer-Version\" value=\"{ORCA_VERSION}\"/>\n  </header>\n  <plate>\n    <metadata key=\"index\" value=\"{plate}\"/>\n    <metadata key=\"extruder_type\" value=\"{extruder_types}\"/>\n    <metadata key=\"nozzle_volume_type\" value=\"{nozzle_volume_types}\"/>\n    <metadata key=\"printer_model_id\" value=\"\"/>\n    <metadata key=\"nozzle_diameters\" value=\"{nozzle_diameters}\"/>\n    <metadata key=\"timelapse_type\" value=\"{timelapse_type}\"/>\n    <metadata key=\"prediction\" value=\"{prediction}\"/>\n    <metadata key=\"weight\" value=\"{weight}\"/>\n    <metadata key=\"first_layer_time\" value=\"{first_layer_time}\"/>\n    <metadata key=\"outside\" value=\"false\"/>\n    <metadata key=\"support_used\" value=\"{support_used}\"/>\n    <metadata key=\"label_object_enabled\" value=\"{label_object_enabled}\"/>\n    <metadata key=\"enable_filament_dynamic_map\" value=\"false\"/>\n    <metadata key=\"has_filament_switcher\" value=\"false\"/>\n    <metadata key=\"filament_maps\" value=\"{filament_maps}\"/>\n{limit_line}{object_entries}{filament_lines}{warning}    <nozzle id=\"0\" extruder_id=\"1\" nozzle_diameter=\"{:.1}\" volume_type=\"Standard\"/>\n{layer_lists}  </plate>\n</config>\n",
        archive.nozzle_diameter,
    )
}
