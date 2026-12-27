mod filaments;
mod instances;
mod slice_info;

use super::{brim, footprint, layers};
use crate::project::export::{
    erase_private_print_host_fields, normalize_export_settings, write_project_settings_raw,
};
use crate::project_slice::{ArchivePlate, ArchiveSource, SavedArchiveConfig};
use crate::{ProjectSettings, SliceError};
use filaments::slice_filaments_info;

pub(super) fn facts(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    schedule: &layers::Schedule,
    brim: &[Option<brim::BrimPlan>],
    support_spacing: &[Vec<crate::geometry::Point>],
    (source, tower_corners): (ArchiveSource, &[crate::geometry::Point]),
) -> Result<ArchivePlate, SliceError> {
    let settings = &traversal.resolved.views.full;
    let bbl = super::tags::Tags::of(traversal).is_bbl();
    let use_gcode_name =
        !bbl && footprint::EXCLUDE_FLAVORS.contains(&settings.printer.gcode.gcode_flavor);
    let objects = traversal
        .objects
        .iter()
        .enumerate()
        .map(|(index, prepared)| {
            let (model_index, _) = prepared
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object
                .identity();
            let footprint = footprint::export_object_footprint(
                traversal,
                schedule,
                brim[index].as_ref(),
                &support_spacing[index],
                index,
            )?
            .ok_or_else(|| {
                SliceError::InvalidInput(
                    "sliced 3MF requires printable instances per object".into(),
                )
            })?;
            let projected = &traversal.project.objects()[model_index];
            let copies = &schedule.instances[index];
            Ok(crate::SlicedArchiveObject {
                model_index,
                name: projected.name().to_owned(),
                identify_ids: copies.iter().map(|copy| copy.label_id).collect(),
                bounds: footprint.bounds,
                area: footprint.area,
                layer_height: footprint.layer_height,
            })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    let plate_instances = instances::capture(
        &traversal.project,
        &objects,
        schedule,
        source,
        use_gcode_name,
    )?;
    let raw = &traversal.project.documents().project_settings_raw;
    let setting = |key: &str| {
        raw.get(key)
            .and_then(|value| value.element(0))
            .and_then(crate::project::raw_settings::RawConfigValue::token)
            .unwrap_or_default()
    };
    let nozzle_diameter = settings.project.print.nozzle_diameter.0[0].0 as f32;
    let saved_single_nozzle = matches!(source, ArchiveSource::Saved { .. })
        && traversal.project.documents().bbl_family_3mf
        && settings.project.print.nozzle_diameter.0.len() == 1;
    // Print.cpp:4913–4918 leaves the restriction masks unset for one nozzle.
    let saved_single_nozzle_filament_map = saved_single_nozzle.then(|| {
        settings
            .project
            .gcode
            .filament_map
            .0
            .iter()
            .map(|id| id.0)
            .collect()
    });
    // bbs_3mf.cpp:8802–8806 uses the export config when the final plate map is empty.
    // A CLI `--filament-map` is written to the applied raw config; keep that
    // plate map for single-extruder exports even though the runtime map is
    // normalized to 1 (`OrcaSlicer.cpp:6808,7123-7130`).
    let saved_filament_maps = {
        let value = raw.get("filament_map");
        value
            .and_then(|value| {
                (0..value.len())
                    .map(|index| value.element(index)?.token()?.parse::<i32>().ok())
                    .collect::<Option<Vec<i32>>>()
            })
            .filter(|values| !values.is_empty())
    };
    // OrcaSlicer.cpp:7117-7126 reads the resolved grouping back onto the
    // plate after processing (`Print::get_filament_maps`, Print.cpp:4893);
    // the runtime G-code view carries it after ToolOrdering.
    let resolved_filament_map: Vec<i32> = traversal
        .resolved
        .views
        .runtime_gcode
        .filament_map
        .0
        .iter()
        .map(|id| id.0)
        .collect();
    // OrcaSlicer.cpp:6866–6867 stores the manual assignment before processing.
    // Only the automatic paths take the final grouping at :7125–7127.
    let filament_map_mode = settings.project.gcode.filament_map_mode;
    let volumes = match filament_map_mode {
        crate::ProjectFilamentMapMode::Manual | crate::ProjectFilamentMapMode::NozzleManual => {
            &traversal
                .project
                .settings()
                .project
                .gcode
                .filament_volume_map
        }
        _ => &traversal.resolved.views.runtime_gcode.filament_volume_map,
    };
    let resolved_volume_map = volumes.0.iter().map(|id| id.0).collect();
    let extruder_count = traversal.resolved.new_extruder_count;
    // Print.cpp:3612–3627,5250–5253. Sequential plates without a tower
    // build only the per-object orderings. The plate ordering stays empty.
    let sequential = settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject;
    let first_extruder = if sequential && super::wipe_tower::requested(settings, bbl).is_none() {
        -1
    } else {
        schedule
            .tool_ordering
            .first_extruder
            .map_or(-1, |id| id as i32)
    };
    // OrcaSlicer.cpp:8027–8040 takes two opposite corners before the cone.
    let wipe_tower = tower_corners.first().map(|min| {
        let max = tower_corners[2];
        let origin = traversal.project.plate_origin();
        let bounds = [
            traversal.scale.unscale(min.x()) - origin.0,
            traversal.scale.unscale(min.y()) - origin.1,
            traversal.scale.unscale(max.x()) - origin.0,
            traversal.scale.unscale(max.y()) - origin.1,
        ];
        (
            1000 + traversal.project.current_plate_index() as u32,
            bounds,
        )
    });
    let (project_settings, stl_model) = match source {
        // bbs_3mf.cpp:8198-8204 writes the loaded config; options outside
        // FullPrintConfig stay absent unless a preset load supplied them.
        ArchiveSource::Saved { config, .. } => {
            let mut raw = traversal.project.cli_global_settings_raw();
            if !matches!(config, SavedArchiveConfig::Secure) {
                if traversal.project.documents().bbl_family_3mf {
                    crate::project::export::complete_preset_groups(
                        &mut raw,
                        traversal.project.cli_filament_count(),
                    );
                }
                crate::project::write_flush(&mut raw, settings, traversal.project.settings());
                // OrcaSlicer.cpp:4250-4259 completes absent filament variant
                // defaults and lays singletons out to the variant map.
                raw.complete_filament_variant_defaults(false)?;
            }
            (raw, None)
        }
        ArchiveSource::PlainThreeMf | ArchiveSource::DirectStl => {
            let mut raw = crate::project::export::direct_stl_settings(&traversal.project);
            // OrcaSlicer.cpp:4250–4259 completes and normalizes defaults after slot ownership is set.
            raw.complete_filament_variant_defaults(false)?;
            let model = if matches!(source, ArchiveSource::PlainThreeMf) {
                crate::project::export::placed_plain_model(&traversal.project)?
            } else {
                crate::project::export::placed_stl_model(&traversal.project, None, true)?
            };
            (raw, Some(model))
        }
    };
    // GCode.cpp:3284: the sequential by-object pass, only without a
    // wipe tower (mirrors the emission drive in layers.rs).
    let by_object = sequential && schedule.tower.is_none();
    let (layer_filaments, filament_sequence) =
        super::layer_filaments::layer_filaments(schedule, by_object);
    // PrintApply.cpp:1389-1392,2273: the plate record is support-used when
    // the full config or any object config enables support.
    let support_used = settings.process.object.enable_support.0
        || traversal
            .resolved
            .objects
            .iter()
            .any(|resolved| resolved.object.enable_support.0);
    let slice_info_vectors = slice_info::vectors(traversal);
    let filament_nozzles = slice_info::filament_nozzles(
        traversal,
        schedule,
        slice_info_vectors.has_multi_nozzle_extruder,
    );
    let used_nozzles =
        slice_info::used_nozzles(traversal, schedule, &filament_nozzles, &slice_info_vectors);
    let layered_group = schedule
        .tool_ordering
        .layered_group
        .as_ref()
        .filter(|group| group.is_dynamic());
    let last_layer_id = if by_object {
        schedule.object_layer_counts().iter().sum::<usize>()
    } else {
        schedule.layer_count()
    }
    .saturating_sub(1) as i32;
    Ok(ArchivePlate {
        source,
        cli_plate_placement: traversal.project.cli_plate_placement,
        project_presets: traversal.project.documents().project_presets.clone(),
        objects,
        model_order: traversal
            .project
            .objects()
            .iter()
            .map(crate::ProjectObject::id)
            .collect(),
        plate_instances,
        layer_count: schedule.layer_count(),
        filament_color: setting("filament_colour"),
        filament_type: crate::options::vector_at::str_def(
            &settings.filament.gcode.filament_type.0,
            0,
            "filament_type",
        )
        .to_owned(),
        filament_id: setting("filament_ids"),
        nozzle_diameter,
        json_bed_type: crate::project::export::json_bed_type(settings.project.print.curr_bed_type),
        label_object_enabled: super::object::bbl_exclude_object_enabled(traversal, bbl),
        enable_filament_dynamic_map: layered_group.is_some(),
        gcode_object_names: use_gcode_name,
        support_used,
        bbl_printer: bbl,
        saved_single_nozzle_filament_map,
        saved_filament_maps,
        filament_nozzles,
        used_nozzles,
        slice_info_vectors,
        resolved_filament_map,
        resolved_volume_map,
        filament_sequence,
        // GCode.cpp:6732-6733,10900-10919,4969-5037: dynamic map plates keep
        // the last emitted layer's extruder map in m_config for export; static
        // plates use the grouping's physical assignment for every slot.
        sequence_map: layered_group
            .map(|group| group.extruder_map_1based(last_layer_id))
            .or_else(|| {
                traversal
                    .resolved
                    .process_nozzle_assignments
                    .as_ref()
                    .map(|assignments| {
                        assignments
                            .iter()
                            .map(|slot| {
                                slot.as_ref().map_or(0, |nozzle| nozzle.physical as i32 + 1)
                            })
                            .collect()
                    })
            }),
        filament_map_mode,
        extruder_count,
        first_extruder,
        wipe_tower,
        layer_filaments,
        mixed_filaments_info: slice_info::mixed_filaments(settings, raw, schedule),
        project_settings,
        stl_model,
        custom_gcodes: crate::project::export::sliced::custom_gcodes::archive_inputs(
            &traversal.project,
        ),
    })
}

pub(super) fn fill_limits(
    facts: &mut ArchivePlate,
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    used_filaments: &[usize],
    geometric: &[u64],
) {
    let map_len = facts.resolved_filament_map.len();
    slice_info::fill_limits(
        &mut facts.slice_info_vectors,
        &traversal.resolved.views.full,
        used_filaments,
        map_len,
        geometric,
    );
}

pub(super) fn sliced_archive(
    mut facts: ArchivePlate,
    (result, export_statistics): (&crate::GCodeProcessorResult, bool),
    settings: &ProjectSettings,
) -> Result<crate::SlicedArchive, SliceError> {
    if matches!(
        facts.source,
        ArchiveSource::Saved {
            config: SavedArchiveConfig::Secure,
            ..
        }
    ) {
        erase_private_print_host_fields(&mut facts.project_settings);
    }
    // OrcaSlicer.cpp:4226: `m_print_config.normalize_fdm()` runs before
    // slicing and the exported project settings are that normalized config.
    crate::options::project_fdm_normalization::normalize_fdm(&mut facts.project_settings);
    let print_sequence_by_object = facts
        .project_settings
        .get("print_sequence")
        .and_then(|value| value.token())
        .is_some_and(|token| token == "by object");
    // bbs_3mf.cpp:8797-8800 reads the plate export config's switcher flag.
    let has_filament_switcher = facts
        .project_settings
        .get("has_filament_switcher")
        .and_then(|value| value.token())
        .is_some_and(|token| matches!(token.as_str(), "1" | "true"));
    let statistics = export_statistics
        .then(|| {
            result
                .statistics()
                .to_json_bytes()
                .map_err(|error| SliceError::InvalidInput(error.to_string()))
        })
        .transpose()?;
    Ok(crate::SlicedArchive {
        objects: facts.objects,
        model_order: facts.model_order,
        plate_instances: facts.plate_instances,
        cli_plate_placement: facts.cli_plate_placement,
        project_presets: facts.project_presets,
        layer_count: facts.layer_count,
        filament_color: facts.filament_color,
        filament_type: facts.filament_type,
        filament_id: facts.filament_id,
        nozzle_diameter: facts.nozzle_diameter,
        json_bed_type: facts.json_bed_type,
        label_object_enabled: facts.label_object_enabled,
        gcode_object_names: facts.gcode_object_names,
        timelapse_type: match settings.process.print.timelapse_type {
            crate::ProcessTimelapseType::Traditional => 0,
            crate::ProcessTimelapseType::Smooth => 1,
        },
        support_used: facts.support_used,
        bbl_printer: facts.bbl_printer,
        saved_single_nozzle_filament_map: facts.saved_single_nozzle_filament_map,
        saved_filament_maps: facts.saved_filament_maps,
        slice_info_vectors: facts.slice_info_vectors,
        used_nozzles: facts.used_nozzles,
        resolved_filament_map: facts.resolved_filament_map,
        resolved_volume_map: facts.resolved_volume_map,
        filament_sequence: facts.filament_sequence,
        sequence_map: facts.sequence_map,
        filament_map_mode: facts.filament_map_mode,
        extruder_count: facts.extruder_count,
        first_extruder: facts.first_extruder,
        wipe_tower: facts.wipe_tower,
        layer_filaments: facts.layer_filaments,
        slice_filaments_info: slice_filaments_info(
            &result.print_statistics,
            settings,
            facts.filament_nozzles,
        ),
        mixed_filaments_info: facts.mixed_filaments_info,
        print_sequence_by_object,
        enable_filament_dynamic_map: facts.enable_filament_dynamic_map,
        has_filament_switcher,
        project_settings: {
            let mut raw = facts.project_settings;
            normalize_export_settings(&mut raw);
            write_project_settings_raw(&raw)?
        },
        stl_model: facts.stl_model,
        arranged_layout: None,
        custom_gcodes: facts.custom_gcodes,
        statistics,
    })
}
