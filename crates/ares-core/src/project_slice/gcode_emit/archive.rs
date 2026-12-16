mod slice_info;

use super::{brim, footprint, layers};
use crate::gcode_processor::FilamentInfo;
use crate::project::export::{erase_private_print_host_fields, write_project_settings_raw};
use crate::project_slice::{ArchivePlate, ArchiveSource, SavedArchiveConfig};
use crate::{PrintEstimatedStatistics, ProjectSettings, SliceError};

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
            )
            .ok_or_else(|| {
                SliceError::InvalidInput(
                    "sliced 3MF requires printable instances per object".into(),
                )
            })?;
            let projected = &traversal.project.objects()[model_index];
            let copies = &schedule.instances[index];
            Ok(crate::SlicedArchiveObject {
                model_index,
                instance_transforms: match source {
                    ArchiveSource::Saved(_) => projected
                        .instances()
                        .iter()
                        .map(|instance| instance.transform())
                        .collect(),
                    ArchiveSource::DirectStl | ArchiveSource::PlainThreeMf => Vec::new(),
                },
                name: projected.name().to_owned(),
                gcode_names: copies
                    .iter()
                    .enumerate()
                    .map(|(ordinal, _)| {
                        use_gcode_name.then(|| {
                            footprint::instance_name(projected.name(), index as u32, ordinal as u32)
                        })
                    })
                    .collect(),
                identify_ids: copies.iter().map(|copy| copy.label_id).collect(),
                instance_indices: copies.iter().map(|copy| copy.source_instance).collect(),
                bounds: footprint.bounds,
                area: footprint.area,
                layer_height: footprint.layer_height,
            })
        })
        .collect::<Result<_, SliceError>>()?;
    let raw = &traversal.project.documents().project_settings_raw;
    let setting = |key: &str| {
        raw.get(key)
            .and_then(|value| value.element(0))
            .and_then(crate::project::raw_settings::RawConfigValue::token)
            .unwrap_or_default()
    };
    let nozzle_diameter = settings.project.print.nozzle_diameter.0[0].0 as f32;
    let saved_single_nozzle = matches!(source, ArchiveSource::Saved(_))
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
    let saved_filament_maps = matches!(source, ArchiveSource::Saved(_))
        .then(|| {
            let value = raw.get("filament_map")?;
            (0..value.len())
                .map(|index| value.element(index)?.token()?.parse::<i32>().ok())
                .collect::<Option<Vec<i32>>>()
        })
        .flatten()
        .filter(|values| !values.is_empty());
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
    let extruder_count = settings.project.print.nozzle_diameter.0.len();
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
        // Native refresh already determines which sparse options are present.
        ArchiveSource::Saved(SavedArchiveConfig::CliRefreshed) => (raw.clone(), None),
        ArchiveSource::Saved(_) => (saved_settings(raw), None),
        ArchiveSource::PlainThreeMf | ArchiveSource::DirectStl => {
            let mut raw = crate::project::export::direct_stl_settings(&traversal.project);
            // OrcaSlicer.cpp:4250–4259 completes and normalizes defaults after slot ownership is set.
            raw.complete_filament_variant_defaults(false)?;
            let model = if matches!(source, ArchiveSource::PlainThreeMf) {
                crate::project::export::placed_plain_model(&traversal.project)?
            } else {
                crate::project::export::placed_stl_model(&traversal.project, None, false)?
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
    let slice_info_vectors = slice_info::vectors(traversal, schedule, resolved_filament_map.len());
    let filament_nozzles = slice_info::filament_nozzles(
        traversal,
        schedule,
        slice_info_vectors.has_multi_nozzle_extruder,
    );
    let used_nozzles =
        slice_info::used_nozzles(traversal, schedule, &filament_nozzles, &slice_info_vectors);
    Ok(ArchivePlate {
        source,
        cli_plate_arranged: traversal.project.cli_plate_arranged,
        objects,
        layer_count: schedule.layer_count(),
        filament_color: setting("filament_colour"),
        filament_type: settings.filament.gcode.filament_type.0[0].clone(),
        filament_id: setting("filament_ids"),
        nozzle_diameter,
        label_object_enabled: bbl || settings.process.print.exclude_object.0,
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
        // GCode.cpp:10900–10919,4969 uses the grouping's physical assignment
        // for every slot, including entries skipped by print config write-back.
        sequence_map: traversal
            .resolved
            .process_nozzle_assignments
            .as_ref()
            .map(|assignments| {
                assignments
                    .iter()
                    .map(|slot| slot.as_ref().map_or(0, |nozzle| nozzle.physical as i32 + 1))
                    .collect()
            }),
        filament_map_mode,
        extruder_count,
        first_extruder,
        wipe_tower,
        layer_filaments,
        mixed_filaments_info: slice_info::mixed_filaments(settings, raw, schedule),
        project_settings,
        stl_model,
    })
}

fn slice_filaments_info(
    statistics: &PrintEstimatedStatistics,
    settings: &ProjectSettings,
    mut nozzles: Vec<crate::gcode_processor::FilamentNozzles>,
) -> Vec<FilamentInfo> {
    // bbs_3mf.cpp:729-785: one record per processor filament with a
    // nonzero accumulated volume; OrcaSlicer.cpp:7417-7426 stamps
    // each colour as filament_colour.get_at(id) (Config.hpp:676-680:
    // front element for an out-of-range id; the list is non-empty
    // because an empty palette is rejected at load).
    let filament = &settings.filament.gcode;
    let colours = &filament.filament_colour.0;
    let get_at = |values: &[crate::OrcaFloat], id: usize| {
        f64::from(values.get(id).unwrap_or(&values[0]).0 as f32)
    };
    statistics
        .total_volumes_per_extruder
        .iter()
        .enumerate()
        .filter(|(_, volume)| **volume != 0.0)
        .map(|(id, &volume)| {
            // bbs_3mf.cpp:736-741: per-filament diameter/density
            // from the processor vectors, which are these config
            // vectors read with the same get_at fallback
            // (GCodeProcessor.cpp:3207-3209; gcode_processor.rs
            // apply_filament_config). Section below EPSILON
            // (libslic3r.h:57) yields zero metres.
            let diameter = get_at(&filament.filament_diameter.0, id);
            let density = get_at(&filament.filament_density.0, id);
            let section = std::f64::consts::PI * (0.5 * diameter).powi(2);
            FilamentInfo {
                id: id as u32,
                nozzle: nozzles.get_mut(id).map(std::mem::take).unwrap_or_default(),
                filament_type: record_filament_type(
                    &filament.filament_type.0,
                    &filament.filament_is_support.0,
                    id,
                ),
                color: colours.get(id).unwrap_or(&colours[0]).clone(),
                filament_id: settings
                    .project
                    .gcode
                    .filament_ids
                    .0
                    .get(id)
                    .or_else(|| settings.project.gcode.filament_ids.0.first())
                    .cloned()
                    .unwrap_or_default(),
                used_m: if section < 1e-4 {
                    0.0
                } else {
                    0.001 * volume / section
                },
                used_g: volume * density * 0.001,
                used_for_object: statistics
                    .model_volumes_per_extruder
                    .get(id)
                    .is_some_and(|volume| *volume > 1e-4),
                used_for_support: statistics
                    .support_volumes_per_extruder
                    .get(id)
                    .is_some_and(|volume| *volume > 1e-4),
            }
        })
        .collect()
}

fn record_filament_type(types: &[String], supports: &[crate::OrcaBool], id: usize) -> String {
    // PrintConfig.cpp:10696-10768 get_filament_type, reachable
    // arms from the typed settings: raw type at get_at(id)
    // (empty list yields ""), with the support-material remap
    // PLA -> PLA-S and PA -> PA-S when filament_is_support says
    // support (an empty support list counts as not support).
    // The GFS00/GFS01 arm reads a singular "filament_id" option
    // that is never registered (only "filament_ids" is, at
    // PrintConfig.cpp:3640), so no loaded config reaches it.
    let Some(raw) = types.get(id).or_else(|| types.first()) else {
        return String::new();
    };
    let is_support = supports
        .get(id)
        .or_else(|| supports.first())
        .is_some_and(|support| support.0);
    match (is_support, raw.as_str()) {
        (true, "PLA") => "PLA-S".to_owned(),
        (true, "PA") => "PA-S".to_owned(),
        _ => raw.clone(),
    }
}

pub(super) fn sliced_archive(
    mut facts: ArchivePlate,
    statistics: &PrintEstimatedStatistics,
    settings: &ProjectSettings,
) -> Result<crate::SlicedArchive, SliceError> {
    if matches!(
        facts.source,
        ArchiveSource::Saved(SavedArchiveConfig::Secure)
    ) {
        erase_private_print_host_fields(&mut facts.project_settings);
    }
    Ok(crate::SlicedArchive {
        objects: facts.objects,
        cli_plate_arranged: facts.cli_plate_arranged,
        layer_count: facts.layer_count,
        filament_color: facts.filament_color,
        filament_type: facts.filament_type,
        filament_id: facts.filament_id,
        nozzle_diameter: facts.nozzle_diameter,
        label_object_enabled: facts.label_object_enabled,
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
        slice_filaments_info: slice_filaments_info(statistics, settings, facts.filament_nozzles),
        mixed_filaments_info: facts.mixed_filaments_info,
        project_settings: write_project_settings_raw(
            &facts.project_settings,
            matches!(
                facts.source,
                ArchiveSource::Saved(SavedArchiveConfig::Cli | SavedArchiveConfig::Secure)
            ),
        )?,
        stl_model: facts.stl_model,
    })
}

fn saved_settings(
    settings: &crate::project::raw_settings::ProjectSettingsRaw,
) -> crate::project::raw_settings::ProjectSettingsRaw {
    let mut settings = settings.clone();
    // OrcaSlicer.cpp:3723–3728 fills the per-filament compatibility vector
    // from the loaded filament preset; its unset condition is an empty string.
    if !settings.contains_key("compatible_process_expression_group") {
        settings.insert_strings("compatible_process_expression_group", &[String::new()]);
    }
    // PrintConfig.cpp:3275–3281, OrcaSlicer.cpp:4250–4256: the default
    // material-flow vector is present even for an ordinary filament printer.
    if !settings.contains_key("pellet_flow_coefficient") {
        let key = "pellet_flow_coefficient";
        let default = crate::option_definition(key).unwrap();
        settings.insert_strings(key, &[default.default_wire_value.to_owned()]);
    }
    settings
}
