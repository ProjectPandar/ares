//! Headless 3MF export for `--assemble` and `--load-assemble-list`
//! (`OrcaSlicer.cpp:4911-4936,5375-5627,6389,7340-7405`, `bbs_3mf.cpp:6418,8585-8601`).

use std::{collections::BTreeMap, path::Path};

mod package;
use package::{
    arrange_project, build_objects, collect_plate_records, load_cli_models,
    saved_plates_for_unsliced, target_plates, unsliced_settings,
};

use crate::{
    CliArrangeMode, GenerationMetadata, Project, SliceError, SliceOptions, SlicedPlate,
    SlicerContext,
    project_slice::{ArchiveSource, ProjectInput, ProjectSource, SavedArchiveConfig},
};

use super::{
    EffectivePlate, MeshResources, Sliced, invalid, project_settings,
    saved_assets::{ImageChanges, PlateImages},
    sliced, write_package, write_project_settings_raw,
};

mod request;
pub use request::{AssembleArchiveAssets, AssembleExportRequest, CliAssembleExportRequest};

/// Loads, validates (refusing UB3), assembles, arranges, optionally slices, and
/// packages a CLI `--assemble --export-3mf` run into 3MF bytes.
pub fn export_cli_assemble_3mf(
    req: CliAssembleExportRequest<'_>,
    context: SlicerContext<'_>,
    completed: &mut Vec<(u32, SlicedPlate)>,
    on_plate: impl FnMut(u32, &[u8], &SlicedPlate) -> Result<(), SliceError>,
) -> Result<Vec<u8>, SliceError> {
    if req.inputs.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    let selected_plate = req.selection.filter(|&plate| plate > 0).map(|p| p as u32);
    let models = load_cli_models(req.inputs, selected_plate, req.load_filament_ids)?;
    let merged = Project::from_cli_models(models);
    let saved_first = merged.merged_saved_first || merged.documents().bbl_family_3mf;
    let single_input = req.inputs.len() == 1;
    let single_3mf_input = single_input
        && Path::new(req.inputs[0].1)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
    let disable = matches!(req.arrange, CliArrangeMode::Disable);
    let auto = matches!(req.arrange, CliArrangeMode::Auto);
    let will_arrange = !disable && (!(saved_first && single_input) || !auto);

    // UB3 (bbs_3mf.cpp:8585-8601): `--assemble` collapses `m_models[0]` to one
    // object without shrinking `partplate_list`; exporting without arrange on a
    // multi-object or multi-plate saved BBL 3MF dereferences `objects_data.end()`
    // and writes garbage `object_id="32767"`. Refuse cleanly instead of porting UB.
    let saved_has_assemble = merged
        .objects()
        .iter()
        .flat_map(|object| object.instances())
        .any(|instance| instance.assemble().is_some());
    if saved_first
        && !will_arrange
        && !saved_has_assemble
        && (merged.objects().len() > 1 || merged.plates().len() > 1)
    {
        merged
            .settings()
            .validate_loaded_config(&merged.documents().project_settings_raw, true)?;
        return Err(SliceError::InvalidInput(
            "cannot export assembled multi-object or multi-plate saved 3MF without --arrange 1"
                .to_owned(),
        ));
    }

    let saved_bed = saved_first
        .then(|| merged.capture_cli_refresh_bed(&merged.documents().project_settings_raw))
        .flatten();
    let has_presets = !req.preset_settings.is_empty() || !req.preset_filaments.is_empty();
    let single_saved_bbl = saved_first && single_input;
    let mixed_saved_bbl = saved_first && !single_input;
    let (mut project, preparation) = if saved_first && !has_presets {
        let mut project = merged;
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            &project.documents().project_settings_raw,
            req.overrides,
            project.documents().bbl_family_3mf,
        )?;
        if let Some(refresh) = req.refresh {
            crate::profiles::ProjectPresetRefresh::native(refresh, false).apply_to_project(
                project,
                preparation,
                req.overrides,
                (
                    false,
                    crate::profiles::RetainedConnectionFields::Preserve,
                    req.inputs[0].1,
                ),
            )?
        } else {
            if let Some(catalog) = req.catalog {
                let (raw, retained_thumbnails) = catalog.refresh_direct(
                    &project.documents().project_settings_raw,
                    (false, single_saved_bbl),
                )?;
                project.apply_project_preset_refresh(raw, req.overrides, retained_thumbnails)?;
            }
            (project, preparation)
        }
    } else {
        let retained_refresh = if saved_first {
            req.refresh
                .map(|refresh| crate::profiles::ProjectPresetRefresh::native(refresh, false))
                .or_else(|| {
                    req.catalog.map(saved_catalog_refresh(
                        merged.documents().bbl_family_3mf,
                        req.uptodate,
                    ))
                })
        } else {
            None
        };
        let unarranged = if saved_first {
            merged
        } else {
            let (settings, raw, _) =
                crate::project_slice::option_stl::default_settings_with_overrides(
                    &SliceOptions::default(),
                    req.overrides,
                )?;
            merged.with_settings_raw(settings, raw)
        };
        let filename = req
            .inputs
            .iter()
            .map(|(_, name)| *name)
            .collect::<Vec<_>>()
            .join(";");
        let preset_request = crate::LoadSettingsSliceRequest {
            filename: &filename,
            catalog_json: None,
            loaded_sources: req.loaded_sources,
            uptodate: req.uptodate,
            settings: req.preset_settings,
            filaments: req.preset_filaments,
            plate: None,
            overrides: req.overrides,
            placement: crate::profiles::Placement::None,
            orient: false,
            sliced_plate: &mut Default::default(),
        };
        crate::profiles::entry::load_settings::compose_export_project_with_preparation(
            saved_first,
            &unarranged,
            preset_request,
            retained_refresh,
            |project, preparation| Ok((project, preparation)),
        )?
    };
    if project.cli_saved_bed.is_none() {
        project.cli_saved_bed = saved_bed;
    }
    project = project.recenter_cli_once(None, false)?;
    project.apply_cli_saved_transforms(None, req.transforms)?;
    if req.orient {
        crate::plater::apply_cli_orientation(&mut project, None, context.orientation_diagnostic)?;
    }
    if !will_arrange && !saved_first && req.selection.is_none() {
        for index in 0..project.plates().len() {
            project.replace_plate_instances(index, Vec::new());
        }
    }
    if will_arrange {
        project = arrange_project(project, &req, saved_first, selected_plate, &preparation)?;
    }
    if req.ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    let archive_assets =
        if single_input && single_3mf_input && saved_first && !will_arrange && !has_presets {
            let extras = super::geometry::saved_extras_from_input(req.inputs[0].0, &project)?;
            let previews = PlateImages::keep(
                extras.previews,
                project.plates().len(),
                ImageChanges {
                    selected: None,
                    oriented: req.orient,
                    arranged: false,
                    recoloured: false,
                    regenerate_thumbnails: false,
                },
            );
            Some(AssembleArchiveAssets {
                previews: Some(previews),
                auxiliary: extras.auxiliary,
            })
        } else {
            None
        };
    export_assembled_project_3mf(
        &project,
        AssembleExportRequest {
            selection: req.selection,
            single_3mf_input,
            arranged: will_arrange,
            is_list: false,
            saved_project: single_saved_bbl,
            mixed_saved_project: mixed_saved_bbl,
            min_save: req.min_save,
            uptodate: req.uptodate,
            catalog: req.catalog,
            model_metadata: req.model_metadata,
            overrides: req.overrides,
            archive_assets,
        },
        context,
        completed,
        on_plate,
    )
}

/// Packages an assembled or assemble-list `Project` into an unsliced or sliced 3MF.
pub fn export_assembled_project_3mf(
    project: &Project,
    mut request: AssembleExportRequest<'_>,
    context: SlicerContext<'_>,
    completed: &mut Vec<(u32, SlicedPlate)>,
    mut on_plate: impl FnMut(u32, &[u8], &SlicedPlate) -> Result<(), SliceError>,
) -> Result<Vec<u8>, SliceError> {
    let objects = build_objects(project)?;
    let plate_records = collect_plate_records(project);
    let empty_metadata = BTreeMap::new();
    let loaded_metadata = if request.is_list {
        &project.documents().model_metadata
    } else {
        &empty_metadata
    };
    let stored_members = crate::project::layer_height_profiles::stored_members(project.objects())?;
    let Some(selection) = request.selection else {
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        let saved_plates = saved_plates_for_unsliced(project, plate_records, request.overrides);
        let settings = unsliced_settings(project, &request)?;
        let assets = request.archive_assets.take().unwrap_or_default();
        return write_package(
            &objects,
            (settings, &[]),
            None,
            (
                loaded_metadata,
                saved_plates,
                assets.previews,
                &assets.auxiliary,
                stored_members,
                MeshResources::for_project(project, true),
                None,
                None,
                Vec::new(),
                None,
            ),
            (None, request.min_save, true),
        );
    };
    let plate_count = plate_records.len().max(1);
    let mut plate_settings = EffectivePlate::for_project(project, request.overrides);
    for (index, saved) in plate_records.iter().enumerate() {
        if let Some(record) = plate_settings.get_mut(index) {
            if record.name.is_empty() && !saved.name.is_empty() {
                record.name.clone_from(&saved.name);
            }
            record.instances.clone_from(&saved.instances);
        }
    }
    let max_ident = plate_records
        .iter()
        .flat_map(|plate| plate.instances.iter().map(|(_, _, id)| *id))
        .max()
        .unwrap_or(0);
    let mut next_print_object_id = (if request.is_list {
        max_ident + 10 + 4 * plate_count as u32
    } else {
        max_ident
            + 4
            + sliced::arranged_plate_object_offset(request.arranged)
            + if request.single_3mf_input { 2 } else { 0 }
    }) + project.cli_repair_id_offset;
    let targets = target_plates(selection, plate_count, &plate_records);
    let mut members = Vec::with_capacity(targets.len());
    let mut settings = None;
    for plate_id in targets {
        let mut plate_report = SlicedPlate::default();
        let source = ProjectSource {
            filename: "",
            loaded: None,
            input: ProjectInput::Model(project, 1),
            plate: Some(plate_id),
            profile: None,
            refresh: None,
            system_catalog: request.catalog,
            overrides: request.overrides,
            validate_print: true,
            validate_post_process: false,
            validate_config: true,
            validate_loaded_config: true,
            skip_modified_gcodes: false,
            allow_mix_temp: context.allow_mix_temp(),
            cli: true,
            cli_mixed_filament_checks: false,
            orient: false,
            orientation_diagnostic: None,
            transforms: Vec::new(),
            upward: None,
            sliced_plate: Some(&mut plate_report),
            max_triangle_count: context.max_triangle_count,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
        };
        let mut processed = crate::project_slice::slice_source_with_archive(
            source,
            GenerationMetadata::default(),
            false,
            SlicerContext::new(0)
                .with_no_check(context.no_check)
                .with_allow_mix_temp(context.allow_mix_temp())
                .with_max_triangle_count(context.max_triangle_count),
            Some(ArchiveSource::saved(SavedArchiveConfig::Cli)),
        )?;
        on_plate(plate_id, &processed.gcode, &plate_report)?;
        let mut archive = processed
            .archive
            .take()
            .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
        if archive.filament_color.is_empty()
            && let Some(color) = processed.result.extruder_colors.first()
        {
            archive.filament_color.clone_from(color);
        }
        let object_count = archive.objects.len() as u32;
        let (plate_settings_bytes, mut member) = sliced::sliced_member(
            processed,
            archive,
            (plate_id, next_print_object_id),
            (
                request.saved_project,
                false,
                request.catalog,
                EffectivePlate::find(&plate_settings, plate_id),
            ),
        );
        if let Some(record) = EffectivePlate::find(&plate_settings, plate_id)
            && !record.instances.is_empty()
        {
            member.object_ids.clone_from(&record.instances);
        }
        next_print_object_id += object_count;
        if settings.is_none() {
            settings = Some(if request.saved_project {
                plate_settings_bytes
            } else if request.mixed_saved_project {
                unsliced_settings(project, &request)?
            } else {
                let mut raw = project_settings::unsliced_stl_settings(
                    project,
                    request.uptodate,
                    request.overrides,
                )?;
                raw.complete_filament_variant_defaults(false)?;
                project_settings::normalize_export_settings(&mut raw);
                write_project_settings_raw(&raw)?
            });
        }
        members.push(member);
        completed.push((plate_id, plate_report));
    }
    let settings = match settings {
        Some(bytes) => bytes,
        None => unsliced_settings(project, &request)?,
    };
    write_package(
        &objects,
        (settings, &[]),
        Some(Sliced {
            members,
            plate_count: Some(plate_count),
            custom_gcodes: None,
            cover_targets: Default::default(),
            model_metadata: request.model_metadata.to_vec(),
            skip_model: request.min_save,
            mesh_resources: MeshResources::for_project(project, true),
            plate_settings,
        }),
        (
            loaded_metadata,
            Vec::new(),
            None,
            &[],
            stored_members,
            None,
            None,
            None,
            Vec::new(),
            None,
        ),
        (None, request.min_save, true),
    )
}

fn saved_catalog_refresh(
    bbl_family_3mf: bool,
    uptodate: bool,
) -> impl for<'a> Fn(&'a crate::profiles::PresetCatalogHandle) -> crate::profiles::ProjectPresetRefresh<'a>
{
    move |catalog| {
        crate::profiles::ProjectPresetRefresh::saved_catalog(catalog, bbl_family_3mf)
            .with_cli_uptodate(uptodate)
    }
}
