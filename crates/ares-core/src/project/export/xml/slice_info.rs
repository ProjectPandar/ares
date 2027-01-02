use super::super::{DEFAULT_SLICED_FILAMENT_MAP, map_values};
use super::{BAMBU_VERSION, DECL, ORCA_VERSION};
use crate::{PresetCatalogHandle, ProcessedGCode, SlicedArchive, WindowSliceSnapshot};

struct SliceInfoStats {
    prediction: u32,
    first_layer_time: f32,
    weight: f64,
    timelapse_warning_code: u8,
    bed_temperature_too_high: bool,
    nozzle_hrc_too_low: bool,
    traditional_timelapse_unsupported: bool,
}

impl SliceInfoStats {
    fn from_processed(processed: &ProcessedGCode) -> Self {
        Self {
            prediction: processed.result.print_statistics.normal_time as u32,
            first_layer_time: processed.result.initial_layer_time,
            weight: processed.print_statistics.total_weight,
            timelapse_warning_code: processed.result.timelapse_warning_code,
            bed_temperature_too_high: processed.result.bed_temperature_too_high,
            nozzle_hrc_too_low: processed.result.nozzle_hrc_too_low,
            traditional_timelapse_unsupported: processed.result.traditional_timelapse_unsupported,
        }
    }

    fn from_snapshot(snapshot: &WindowSliceSnapshot) -> Self {
        Self {
            prediction: snapshot.normal_time as u32,
            first_layer_time: snapshot.initial_layer_time,
            weight: snapshot.print_statistics.total_weight,
            timelapse_warning_code: snapshot.timelapse_warning_code,
            bed_temperature_too_high: snapshot.bed_temperature_too_high,
            nozzle_hrc_too_low: snapshot.nozzle_hrc_too_low,
            traditional_timelapse_unsupported: snapshot.traditional_timelapse_unsupported,
        }
    }
}

pub(in crate::project::export) fn slice_info(
    archive: &SlicedArchive,
    processed: &ProcessedGCode,
    plate: u32,
    plate_map: Option<&[i32]>,
    catalog: Option<&PresetCatalogHandle>,
) -> String {
    slice_info_with(
        archive,
        &SliceInfoStats::from_processed(processed),
        plate,
        plate_map,
        catalog,
    )
}

pub(in crate::project::export) fn slice_info_snapshot(
    archive: &SlicedArchive,
    snapshot: &WindowSliceSnapshot,
    plate: u32,
    plate_map: Option<&[i32]>,
    catalog: Option<&PresetCatalogHandle>,
) -> String {
    slice_info_with(
        archive,
        &SliceInfoStats::from_snapshot(snapshot),
        plate,
        plate_map,
        catalog,
    )
}

fn slice_info_with(
    archive: &SlicedArchive,
    stats: &SliceInfoStats,
    plate: u32,
    plate_map: Option<&[i32]>,
    catalog: Option<&PresetCatalogHandle>,
) -> String {
    // PartPlate.cpp:8470–8481: integer seconds and std::to_string(float).
    let prediction = stats.prediction;
    let first_layer_time = format!("{:.6}", stats.first_layer_time);
    let label_object_enabled = archive.label_object_enabled;
    let weight = stats.weight;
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
    let mut fallback = Vec::new();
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
        // bbs_3mf.cpp:8907–8909,8957–8965 uses encounter order only when
        // the plate has no grouping result.
        if archive.used_nozzles.is_none()
            && !fallback
                .iter()
                .any(|n: &crate::gcode_processor::SliceNozzle| n.id == head)
        {
            fallback.push(vectors.mapped_nozzle(head));
        }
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
            vectors.configured_diameter(head)
        };
        let volume = if info.nozzle.volume.is_empty() {
            vectors.configured_volume(head)
        } else {
            info.nozzle.volume.as_ref()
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
    let object_entries = super::plates::object_entries(&archive.plate_instances);
    // GCodeProcessor.cpp:8256-8305,8310-8338: warnings in emission
    // order; a not-generate-timelapse warning also drives
    // timelapse_type to -1 (bbs_3mf.cpp:8742-8746).
    let timelapse_code = stats.timelapse_warning_code;
    let mut warning = String::new();
    if stats.bed_temperature_too_high {
        warning.push_str(
            "    <warning msg=\"bed_temperature_too_high_than_filament\" level=\"3\" error_code =\"1000C001\"  />\n",
        );
    }
    if stats.nozzle_hrc_too_low {
        warning.push_str(
            "    <warning msg=\"the_actual_nozzle_hrc_smaller_than_the_required_nozzle_hrc\" level=\"3\" error_code =\"1000C002\"  />\n",
        );
    }
    // GCodeProcessor.cpp:8310–8320 emits the compatibility warning next.
    if stats.traditional_timelapse_unsupported {
        warning.push_str("    <warning msg=\"not_support_traditional_timelapse\" level=\"2\" error_code =\"10018003\"  />\n");
        warning.push_str("    <warning msg=\"not_support_traditional_timelapse\" level=\"3\" error_code =\"1000C003\"  />\n");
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
    // bbs_3mf.cpp:8742-8746: start from config `timelapse_type`, then force -1
    // if a `not_generate_timelapse` warning was emitted.
    let timelapse_type = if timelapse_code & 3 != 0 {
        -1
    } else {
        archive.timelapse_type
    };
    let support_used = archive.support_used;
    let enable_filament_dynamic_map = archive.enable_filament_dynamic_map;
    let has_filament_switcher = archive.has_filament_switcher;
    let mut nozzle_lines = String::new();
    for nozzle in archive.used_nozzles.as_deref().unwrap_or(&fallback) {
        nozzle_lines.push_str(&format!(
            "    <nozzle id=\"{}\" extruder_id=\"{}\" nozzle_diameter=\"{}\" volume_type=\"{}\"/>\n",
            nozzle.id, nozzle.extruder + 1, nozzle.diameter, nozzle.volume,
        ));
    }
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
        "{DECL}<config>\n  <header>\n    <header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\n    <header_item key=\"X-BBL-Client-Version\" value=\"{BAMBU_VERSION}\"/>\n    <header_item key=\"OrcaSlicer-Version\" value=\"{ORCA_VERSION}\"/>\n  </header>\n  <plate>\n    <metadata key=\"index\" value=\"{plate}\"/>\n    <metadata key=\"extruder_type\" value=\"{extruder_types}\"/>\n    <metadata key=\"nozzle_volume_type\" value=\"{nozzle_volume_types}\"/>\n    <metadata key=\"printer_model_id\" value=\"\"/>\n    <metadata key=\"nozzle_diameters\" value=\"{nozzle_diameters}\"/>\n    <metadata key=\"timelapse_type\" value=\"{timelapse_type}\"/>\n    <metadata key=\"prediction\" value=\"{prediction}\"/>\n    <metadata key=\"weight\" value=\"{weight}\"/>\n    <metadata key=\"first_layer_time\" value=\"{first_layer_time}\"/>\n    <metadata key=\"outside\" value=\"false\"/>\n    <metadata key=\"support_used\" value=\"{support_used}\"/>\n    <metadata key=\"label_object_enabled\" value=\"{label_object_enabled}\"/>\n    <metadata key=\"enable_filament_dynamic_map\" value=\"{enable_filament_dynamic_map}\"/>\n    <metadata key=\"has_filament_switcher\" value=\"{has_filament_switcher}\"/>\n    <metadata key=\"filament_maps\" value=\"{filament_maps}\"/>\n{limit_line}{object_entries}{filament_lines}{warning}{nozzle_lines}{layer_lists}  </plate>\n</config>\n",
    )
}
