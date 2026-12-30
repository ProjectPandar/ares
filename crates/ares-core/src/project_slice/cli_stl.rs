//! Native CLI's apply and process passes for fresh positional models.

use crate::{
    CliModel, GenerationMetadata, LoadSettingsSliceRequest, ProcessedGCode, Project, SliceError,
    SlicedPlate, SlicerContext,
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
    let ensure_on_bed = context.cli_ensure_on_bed()
        || models
            .iter()
            .any(|model| matches!(model, CliModel::Stl(stl) if stl.cli_ensure_on_bed));
    let skip_fresh_stl = models
        .iter()
        .any(|model| matches!(model, CliModel::Stl(stl) if stl.cli_skip_fresh_stl));
    let all_stl = models.iter().all(|model| matches!(model, CliModel::Stl(_)));
    let saved_first = matches!(models.first(), Some(CliModel::Saved(_)));
    if saved_first
        && selection > 0
        && single_input
        && let Some(CliModel::Saved(saved)) = models.first()
        && let Err(error) = saved.check_selected_import(selection)
    {
        return Err(StlPlateFailure::before_process(error, 0, None, Vec::new()));
    }
    let preserve_plate = matches!(
        models.last(),
        Some(CliModel::Amf {
            use_inches: true,
            ..
        })
    );
    let repetitions = context.cli_repetitions;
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
        let has_embedded_3mf = saved_first
            || project.documents().bbl_family_3mf
            || !project.documents().project_settings_raw.is_empty();
        if has_embedded_3mf {
            bbl_family_3mf = project.documents().bbl_family_3mf;
            cli_bbl_3mf = project.documents().cli_bbl_3mf;
            embedded_raw = Some(&project.documents().project_settings_raw);
            ProjectInput::SavedModel(&project)
        } else {
            cli_bbl_3mf = project.documents().cli_bbl_3mf;
            ProjectInput::Model(&project, repetitions)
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
        plate: request_plate.or_else(|| (selection > 0 && preserve_plate).then_some(selection)),
        overrides,
        placement,
        orient,
        sliced_plate: &mut *report_target,
    };
    // OrcaSlicer.cpp:1759,1820: only a BBL-family 3MF names retained system presets.
    let retained = system_catalog.filter(|_| bbl_family_3mf).map(|catalog| {
        ProjectPresetRefresh::saved_catalog(catalog, cli_bbl_3mf).with_cli_uptodate(uptodate)
    });
    let (prechecked, upward, mut arranged_layout) = with_load_settings_source(
        (input, &[], embedded_raw),
        request,
        retained,
        all_stl,
        |source| {
            precheck(
                ProjectSource {
                    orientation_diagnostic: context.orientation_diagnostic,
                    ..source
                },
                (
                    selection,
                    single_input,
                    ensure_on_bed,
                    skip_fresh_stl,
                    capture_archive,
                ),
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
                Ok(mut processed) => {
                    if let (Some(archive), Some(layout)) =
                        (processed.archive.as_mut(), arranged_layout.take())
                    {
                        archive.arranged_layout = Some(layout);
                    }
                    Ok(SlicedStlPlate {
                        id: plate,
                        processed,
                        report,
                    })
                }
                Err(error) => Err(StlPlateFailure {
                    error: Box::new(error),
                    plate,
                    print_settings,
                    report: Some(Box::new(report)),
                }),
            })
        }))
}

type PrecheckResult = (
    Vec<(u32, state::AppliedPlate)>,
    Vec<String>,
    Option<crate::project::export::ArrangedExportLayout>,
);

fn precheck(
    mut source: ProjectSource<'_>,
    (selection, single_input, ensure_on_bed, skip_fresh_stl, capture_layout): (
        u32,
        bool,
        bool,
        bool,
        bool,
    ),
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
        (
            context.cli_bed_reduction(),
            context.saved_project_diagnostic_callback(),
        ),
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
        return Ok((Vec::new(), upward, None));
    }
    // OrcaSlicer.cpp:2042–2074: STL events are keyed to index 0.
    if let Some(custom_gcodes) = context.custom_gcodes.take() {
        project.replace_plate_custom_gcodes(custom_gcodes);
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
    super::saved_diagnostics::flush(&mut project, context.saved_project_diagnostic_callback());
    if context.cli_precheck_enabled() {
        return Ok((Vec::new(), upward, None));
    }
    let saved_project =
        project.merged_saved_first && !project.documents().model_settings.objects.is_empty();
    let arranged_layout = if capture_layout && (saved_project || project.plates().len() > 1) {
        Some(crate::project::export::arranged_export_layout(
            &mut project,
            source.filename,
            source.overrides,
        )?)
    } else {
        None
    };
    let states = plates
        .into_iter()
        .map(|id| {
            *current = id;
            let state = state::apply_plate(
                project.plate_view(id, false)?,
                (
                    selected_printer,
                    super::slicedata::load::SliceDataAccess::none(),
                    None,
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
                state::ApplyCallbacks {
                    saved_diagnostic: context.saved_project_diagnostic_callback(),
                    after_volume_checks: |project| {
                        // OrcaSlicer.cpp:6925–6932 updates shared result fields after the
                        // volume and triangle checks, before applying the per-plate config.
                        let (layer_height, wall_loops, sparse_infill_density) =
                            project.report_settings();
                        *print_settings = Some((
                            f64::from(layer_height),
                            wall_loops,
                            f64::from(sparse_infill_density),
                        ));
                    },
                },
            )?;
            Ok((id, state))
        })
        .collect::<Result<_, _>>()?;
    Ok((states, upward, arranged_layout))
}

mod arranged;
pub use arranged::arranged_instance_placements;
