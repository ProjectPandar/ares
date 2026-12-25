//! Native CLI's apply and process passes for fresh positional models.

use crate::{
    CliModel, GenerationMetadata, LoadSettingsSliceRequest, ProcessedGCode, Project, ProjectObject,
    ProjectVolumeType, SliceError, SlicedPlate, SlicerContext,
    profiles::{ProjectPresetRefresh, entry::load_settings::with_load_settings_source},
};

use super::{
    ProjectInput, ProjectSource, perimeters, profile_entry, slice_plate, source::PlateInput, state,
};

/// The output and report of one plate from the direct STL slice action.
pub struct SlicedStlPlate {
    pub id: u32,
    pub processed: ProcessedGCode,
    pub report: SlicedPlate,
}

#[derive(Debug)]
pub struct StlPlateFailure {
    pub error: Box<SliceError>,
    /// Zero if the error occurred before a plate was selected.
    pub plate: u32,
    /// The action's layer height, wall loops and sparse infill density.
    pub print_settings: Option<(f64, i32, f64)>,
    /// The failing plate's report, available once its print was applied.
    pub report: Option<Box<SlicedPlate>>,
}

impl StlPlateFailure {
    fn before_process(
        error: SliceError,
        plate: u32,
        print_settings: Option<(f64, i32, f64)>,
        upward_machines: Vec<String>,
    ) -> Self {
        let report = (!upward_machines.is_empty()).then(|| {
            Box::new(SlicedPlate {
                upward_machines,
                ..SlicedPlate::default()
            })
        });
        Self {
            error: Box::new(error),
            plate,
            print_settings,
            report,
        }
    }
}

/// Arrange and precheck the requested plates before processing any of them.
/// Pull each result in turn to process that plate and stop after the first error.
pub fn slice_stl_models_with_load_settings<'a, M: Into<CliModel>>(
    models: Vec<M>,
    request: LoadSettingsSliceRequest<'_>,
    (system_catalog, selection): (Option<&crate::PresetCatalogHandle>, u32),
    mut context: SlicerContext<'a>,
    (record_moves, capture_archive): (bool, bool),
) -> Result<
    impl Iterator<Item = Result<SlicedStlPlate, StlPlateFailure>> + use<'a, M>,
    StlPlateFailure,
> {
    if models.is_empty() {
        return Err(StlPlateFailure::before_process(
            SliceError::EmptyInput,
            0,
            None,
            Vec::new(),
        ));
    }
    let single_input = models.len() == 1;
    let models: Vec<_> = models.into_iter().map(Into::into).collect();
    let ensure_on_bed = models
        .iter()
        .any(|model| matches!(model, CliModel::Stl(stl) if stl.cli_ensure_on_bed));
    let skip_fresh_stl = models
        .iter()
        .any(|model| matches!(model, CliModel::Stl(stl) if stl.cli_skip_fresh_stl));
    let all_stl = models.iter().all(|model| matches!(model, CliModel::Stl(_)));
    let saved_first = matches!(models.first(), Some(CliModel::Saved(_)));
    if saved_first
        && selection > 0
        && let Some(CliModel::Saved(saved)) = models.first()
        && let Err(error) = saved.check_selected_import(selection)
    {
        return Err(StlPlateFailure::before_process(error, 0, None, Vec::new()));
    }
    let project;
    let single_obj = match models.as_slice() {
        [CliModel::Obj(volume, slot)] if slot.is_none() => Some(volume),
        _ => None,
    };
    let (mut bbl_family_3mf, mut cli_bbl_3mf) = (false, false);
    let mut embedded_raw: Option<&crate::project::raw_settings::ProjectSettingsRaw> = None;
    let input = if let Some(volume) = single_obj {
        ProjectInput::ImportedObj(volume)
    } else {
        project = Project::from_cli_models(models);
        if saved_first {
            bbl_family_3mf = project.documents().bbl_family_3mf;
            cli_bbl_3mf = project.documents().cli_bbl_3mf;
            embedded_raw = Some(&project.documents().project_settings_raw);
            ProjectInput::SavedModel(&project)
        } else {
            ProjectInput::Model(&project)
        }
    };
    let mut print_settings = None;
    let mut plate = 0;
    let LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        uptodate,
        settings,
        filaments,
        plate: request_plate,
        overrides,
        placement,
        orient,
        sliced_plate: report_target,
    } = request;
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        // OrcaSlicer.cpp:2778,3510 refresh a saved project; a fresh model has no presets.
        uptodate: uptodate && saved_first,
        settings,
        filaments,
        plate: request_plate,
        overrides,
        placement,
        orient,
        sliced_plate: &mut *report_target,
    };
    // OrcaSlicer.cpp:1759,1820: only a BBL-family 3MF names retained system presets.
    let retained = system_catalog.filter(|_| bbl_family_3mf).map(|catalog| {
        ProjectPresetRefresh::saved_catalog(catalog, cli_bbl_3mf).with_cli_uptodate(uptodate)
    });
    let (prechecked, upward) = with_load_settings_source(
        (input, &[], embedded_raw),
        request,
        retained,
        all_stl,
        |source| {
            precheck(
                source,
                (selection, single_input, ensure_on_bed, skip_fresh_stl),
                &mut context,
                (&mut plate, &mut print_settings),
            )
        },
    )
    .map_err(|error| {
        StlPlateFailure::before_process(
            error,
            plate,
            print_settings,
            report_target.upward_machines.clone(),
        )
    })?;
    Ok(prechecked
        .into_iter()
        .scan(false, move |failed, (plate, state)| {
            if *failed {
                return None;
            }
            let mut report = SlicedPlate::default();
            report.upward_machines.clone_from(&upward);
            state.report(&mut report);
            let result = slice_plate(
                (GenerationMetadata::default(), record_moves),
                &mut context,
                (Some(&mut report), None),
                capture_archive.then_some(super::ArchiveSource::DirectStl),
                |_, context| {
                    perimeters::prepare_post_layer_region_perimeters(
                        PlateInput::Applied(Box::new(state)),
                        context,
                    )
                },
            );
            *failed = result.is_err();
            Some(match result {
                Ok(processed) => Ok(SlicedStlPlate {
                    id: plate,
                    processed,
                    report,
                }),
                Err(error) => Err(StlPlateFailure {
                    error: Box::new(error),
                    plate,
                    print_settings,
                    report: Some(Box::new(report)),
                }),
            })
        }))
}

type PrecheckResult = (Vec<(u32, state::AppliedPlate)>, Vec<String>);

fn precheck(
    mut source: ProjectSource<'_>,
    (selection, single_input, ensure_on_bed, skip_fresh_stl): (u32, bool, bool, bool),
    context: &mut SlicerContext<'_>,
    (current, print_settings): (&mut u32, &mut Option<(f64, i32, f64)>),
) -> Result<PrecheckResult, SliceError> {
    source.transforms = context.cli_saved_transforms().to_vec();
    let profile = source.profile.expect("loaded settings supply a profile");
    let mut upward = Vec::new();
    let loaded = profile_entry::load_profile_slice(
        &mut source,
        profile,
        Some(&mut upward),
        (
            context.cli_arrange_rotations,
            context.cli_align_to_y_axis.filter(|_| !single_input),
            ensure_on_bed,
        ),
        context.cli_bed_reduction(),
    );
    if let Some(report) = source.sliced_plate.as_deref_mut() {
        report.upward_machines.clone_from(&upward);
    }
    let state::LoadedSlice {
        mut project,
        preparation,
        arranged_without_rotations,
        fit_tower,
        ..
    } = loaded?;
    let selected_printer = single_input.then_some(profile.printer_name());
    let plates = project
        .plates()
        .iter()
        .map(|plate| plate.id())
        .filter(|&id| selection == 0 || selection == id)
        .collect::<Vec<_>>();
    if plates.is_empty() {
        return Ok((Vec::new(), upward));
    }
    // OrcaSlicer.cpp:2042–2074: STL events are keyed to index 0.
    if let Some(custom_gcodes) = context.custom_gcodes.take() {
        project.replace_plate_custom_gcodes(custom_gcodes)?;
    }
    for &id in &plates {
        *current = id;
        if fit_tower {
            project = crate::plater::fit_slice_wipe_tower(
                project,
                Some(id),
                Some((&preparation, source.overrides)),
            )?;
        }
    }
    let states = plates
        .into_iter()
        .map(|id| {
            *current = id;
            let state = state::apply_plate(
                project.plate_view(id, false)?,
                (
                    selected_printer,
                    super::slicedata::load::SliceDataAccess::none(),
                ),
                state::PlateValidation {
                    print: source.validate_print,
                    cli: true,
                    cli_mixed_filament_checks: source.cli_mixed_filament_checks,
                    max_triangle_count: context.max_triangle_count,
                    allow_mix_temp: context.allow_mix_temp(),
                    arranged_without_rotations,
                    fresh_plate_map_mode: source.uses_fresh_plate_map_mode(),
                    skip_fresh_stl,
                    ..Default::default()
                },
                Some((&preparation, source.overrides)),
                |project| {
                    // OrcaSlicer.cpp:6925–6932 updates shared result fields after the
                    // volume and triangle checks, before applying the per-plate config.
                    let process = &project.settings().process;
                    *print_settings = Some((
                        f64::from(process.object.layer_height.0 as f32),
                        process.region.wall_loops.0,
                        f64::from(process.region.sparse_infill_density.0 as f32),
                    ));
                },
            )?;
            Ok((id, state))
        })
        .collect::<Result<_, _>>()?;
    Ok((states, upward))
}

/// One arranged direct-STL object: its name and all instances' final
/// geometry in plate coordinates, with each model-part volume matrix
/// applied before its instance matrix.
pub struct ArrangedInstancePlacement {
    pub source_index: usize,
    pub name: String,
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<[usize; 3]>,
}

type PlacedGeometry = (Vec<[f32; 3]>, Vec<[usize; 3]>);

/// Arranged instance matrices for direct STL models, in arranged plate order,
/// paired with each object's model-part volume matrix (`OrcaSlicer.cpp:5964,5978-5981`).
pub fn arranged_instance_placements(
    models: Vec<CliModel>,
    request: LoadSettingsSliceRequest<'_>,
    arrange_options: (bool, Option<bool>),
    transforms: &[crate::CliSavedProjectTransform],
) -> Result<Vec<ArrangedInstancePlacement>, SliceError> {
    let mut model = Project::from_cli_models(models);
    crate::apply_cli_transforms(&mut model, transforms)?;
    let has_presets = !request.settings.is_empty() || !request.filaments.is_empty();
    let input = if model.documents().bbl_family_3mf {
        ProjectInput::SavedModel(&model)
    } else {
        ProjectInput::Model(&model)
    };
    with_load_settings_source((input, &[], None), request, None, true, |mut source| {
        let profile = source.profile.expect("loaded settings supply a profile");
        let loaded = profile_entry::load_profile_slice(
            &mut source,
            profile,
            None,
            (arrange_options.0, arrange_options.1, false),
            None,
        )?;
        if has_presets {
            crate::project_slice::run_preset_stages(
                &loaded.project,
                profile,
                source.overrides,
                source.input.has_embedded_3mf(),
            )?;
        }
        // CLI::export_models (`OrcaSlicer.cpp:8332-8370`) writes every model object.
        let mut placements = Vec::new();
        for object in loaded.project.objects() {
            if object.instances().is_empty() {
                continue;
            }
            let (vertices, faces) = placed_object_geometry(object)?;
            placements.push(ArrangedInstancePlacement {
                source_index: object.id() as usize - 1,
                name: object.name().to_owned(),
                vertices,
                faces,
            });
        }
        Ok(placements)
    })
}

fn placed_object_geometry(object: &ProjectObject) -> Result<PlacedGeometry, SliceError> {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    for instance in object.instances() {
        let instance_matrix = instance.transform();
        for volume in object
            .volumes()
            .iter()
            .filter(|v| v.volume_type() == ProjectVolumeType::ModelPart)
        {
            let (vm, base) = (volume.transform(), vertices.len());
            vertices.extend(volume.mesh().vertices().iter().map(|point| {
                let p = vm.transform_point(*point);
                let q = instance_matrix.transform_point(crate::Point3d::new(
                    f64::from(p.x as f32),
                    f64::from(p.y as f32),
                    f64::from(p.z as f32),
                ));
                [q.x as f32, q.y as f32, q.z as f32]
            }));
            faces.extend(
                volume
                    .mesh()
                    .triangles()
                    .iter()
                    .map(|tri| tri.map(|i| base + i as usize)),
            );
        }
    }
    if vertices.is_empty() || faces.is_empty() {
        return Err(SliceError::UnsupportedProjectFeature(
            "arranged STL export placement".to_owned(),
        ));
    }
    Ok((vertices, faces))
}
