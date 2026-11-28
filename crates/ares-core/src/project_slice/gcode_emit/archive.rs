use super::{brim, footprint, layers};
use crate::SliceError;
use crate::project_slice::{ArchivePlate, ArchiveSource};

pub(super) fn facts(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    schedule: &layers::Schedule,
    brim: &[Option<brim::BrimPlan>],
    source: ArchiveSource,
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
                index,
            )
            .ok_or_else(|| {
                SliceError::InvalidInput(
                    "sliced 3MF requires one printable instance per object".into(),
                )
            })?;
            Ok(crate::SlicedArchiveObject {
                model_index,
                name: traversal.project.objects()[model_index].name().to_owned(),
                gcode_name: use_gcode_name.then(|| {
                    footprint::instance_name(
                        traversal.project.objects()[model_index].name(),
                        index as u32,
                        0,
                    )
                }),
                identify_id: schedule.instances[index][0].label_id,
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
    // Print.cpp:4913–4918 leaves the restriction masks unset for one nozzle.
    let saved_single_nozzle_filament_map = (matches!(source, ArchiveSource::Saved)
        && traversal.project.documents().bbl_family_3mf
        && settings.project.print.nozzle_diameter.0.len() == 1)
        .then(|| {
            settings
                .project
                .gcode
                .filament_map
                .0
                .iter()
                .map(|id| id.0)
                .collect()
        });
    let (project_settings, stl_model) = match source {
        ArchiveSource::Saved => (saved_settings(raw), None),
        ArchiveSource::DirectStl => (
            crate::project::export::direct_stl_settings(&traversal.project),
            Some(crate::project::export::placed_stl_model(
                &traversal.project,
            )?),
        ),
    };
    Ok(ArchivePlate {
        objects,
        layer_count: schedule.layer_count(),
        filament_color: setting("filament_colour"),
        filament_type: settings.filament.gcode.filament_type.0[0].clone(),
        filament_id: setting("filament_ids"),
        nozzle_diameter,
        label_object_enabled: bbl || settings.process.print.exclude_object.0,
        saved_single_nozzle_filament_map,
        project_settings,
        stl_model,
    })
}

pub(super) fn sliced_archive(facts: ArchivePlate) -> Result<crate::SlicedArchive, SliceError> {
    Ok(crate::SlicedArchive {
        objects: facts.objects,
        layer_count: facts.layer_count,
        filament_color: facts.filament_color,
        filament_type: facts.filament_type,
        filament_id: facts.filament_id,
        nozzle_diameter: facts.nozzle_diameter,
        label_object_enabled: facts.label_object_enabled,
        saved_single_nozzle_filament_map: facts.saved_single_nozzle_filament_map,
        project_settings: crate::project::export::write_project_settings_raw(
            &facts.project_settings,
            facts.stl_model.is_none(),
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
