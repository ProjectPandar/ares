//! Native CLI `--slice`: select, precheck all requested plates, then process in order.
use crate::{
    ConfigOverrides, GenerationMetadata, LoadSettingsFile, LoadSettingsSliceRequest, Placement,
    ProfileSliceRequest, SliceError, SlicedPlate, SlicerContext,
    profiles::entry::{load_settings::with_load_settings_source, with_edited_profile_source},
};

use super::{
    CliUpwardMachine, ProjectInput, ProjectSource, perimeters, profile_entry, slice_plate_to_sink,
    source::PlateInput, state,
};

mod archive;
pub(crate) use archive::slice_saved_archive_plates;
mod entry;
pub use entry::{
    CliPlateFailure, CliPlateFailureKind, slice_cli_project_plates,
    slice_cli_project_plates_to_sink,
};

pub enum CliPlatesSettings<'a> {
    Embedded {
        system_catalog: Option<&'a crate::PresetCatalogHandle>,
    },
    RetainedRefresh(&'a crate::NativeRefreshPresets),
    Catalog {
        json: &'a str,
        uptodate: bool,
    },
    Files {
        settings: &'a [LoadSettingsFile<'a>],
        filaments: &'a [LoadSettingsFile<'a>],
        catalog_json: Option<&'a str>,
        loaded_sources: Option<&'a crate::LoadedPresetSources>,
        retained_refresh: Option<&'a crate::NativeRefreshPresets>,
        uptodate: bool,
    },
}

pub struct CliPlatesRequest<'a> {
    pub selection: i32,
    pub filename: &'a str,
    pub settings: CliPlatesSettings<'a>,
    pub overrides: &'a ConfigOverrides,
    pub orient: bool,
    pub upward: CliUpwardMachine<'a>,
    pub stop_after_validation: bool,
}

fn slice_project_plates_to_sink<S: crate::GCodeSink>(
    (input, loaded): (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    (request, record_moves): (CliPlatesRequest<'_>, bool),
    metadata: GenerationMetadata,
    mut context: SlicerContext<'_>,
    (mut make_sink, mut on_complete): (
        impl FnMut(u32, usize, &SlicedPlate) -> Result<S, SliceError>,
        impl FnMut(u32, S, &SlicedPlate, &crate::GCodeProcessorResult) -> Result<(), SliceError>,
    ),
) -> Result<(), CliPlateFailure> {
    let CliPlatesRequest {
        selection,
        filename,
        settings,
        overrides,
        orient,
        upward,
        stop_after_validation,
    } = request;
    let CliUpwardMachine {
        source,
        input: upward_input,
        report: upward_report,
    } = upward;
    let transforms = context.cli_saved_transforms();
    let skip_objects = context.cli_skip_objects;
    let repetitions = context.cli_repetitions;
    upward_report.clear();
    let selected = u32::try_from(selection).ok().filter(|&id| id != 0);
    let mut current = 0;
    let mut invalid_selection = false;
    let mut loaded_report = SlicedPlate::default();
    let normative_check = context.normative_check();
    let skip_modified_gcodes = context.skip_modified_gcodes();
    let enable_timelapse = context.enable_timelapse;
    let allow_rotations = context.cli_arrange_rotations;
    let allow_multicolor_oneplate = context.cli_allow_multicolor_oneplate;
    let ensure_on_bed = context.cli_ensure_on_bed;
    let arrange = context.cli_arrange;
    let align = context.cli_align_to_y_axis;
    let placement = context.cli_placement();
    let saved_input = ProjectInput::saved_cli_bytes(input, &context, placement, arrange);
    let refresh_input = ProjectInput::saved_cli_bytes(input, &context, None, arrange);
    let custom_gcodes = context.custom_gcodes.take();
    let mut downward = context.downward.take();
    let hub_ams = context.hub_ams.take();
    let embedded_raw = loaded
        .as_deref()
        .and_then(crate::project::LoadedProfileProject::embedded_raw)
        .cloned();
    let run = |mut source_input: ProjectSource<'_>| {
        source_input.transforms = context.cli_saved_transforms().to_vec();
        if let Some(profile) = source_input.profile.as_mut() {
            profile.enable_timelapse = context.enable_timelapse;
            profile.retained_refresh = profile
                .retained_refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
        }
        source_input.refresh = source_input
            .refresh
            .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
        let mut source_input = ProjectSource {
            loaded,
            max_triangle_count: 0,
            orient,
            validate_post_process: normative_check && source_input.input.has_embedded_3mf(),
            validate_loaded_config: true,
            skip_modified_gcodes,
            custom_gcodes,
            stop_after_validation,
            // The core checks downward before the repetition admission (`OrcaSlicer.cpp:4723-4960`).
            downward: downward.take(),
            hub_ams,
            orientation_diagnostic: context.orientation_diagnostic,
            ..source_input
        };
        let selected_printer = source_input
            .profile
            .map(super::source::ProfileInput::printer_name);
        let mut loaded = if let Some(profile) = source_input.profile {
            profile_entry::load_profile_slice(
                &mut source_input,
                profile,
                Some(upward_report),
                (false, None, false),
                (
                    context.cli_bed_reduction(),
                    context.saved_project_diagnostic_callback(),
                    context.cli_plate_selection,
                ),
            )?
        } else {
            state::load_project_source(
                ProjectSource {
                    max_triangle_count: 0,
                    upward: Some(CliUpwardMachine {
                        source,
                        input: upward_input,
                        report: upward_report,
                    }),
                    ..source_input
                },
                (
                    context.cli_bed_reduction(),
                    context.saved_project_diagnostic_callback(),
                    context.cli_plate_selection,
                ),
            )?
        };
        if let Some(report) = context.cli_bed_reduction()
            && let Some((old, new)) = loaded.project.pending_bed_reduction.take()
        {
            report(old, new);
        }
        crate::downward::check_project(&loaded.project, loaded.plate, downward);
        if let Some(plate) = loaded.plate {
            loaded.project.prepare_import_scope(Some(plate));
        }
        loaded.project = crate::plater::initialize_slice_plates(loaded.project);
        let plates = loaded
            .project
            .plates()
            .iter()
            .map(|plate| plate.id())
            .filter(|id| loaded.plate.is_none_or(|selected| selected == *id))
            .collect::<Vec<_>>();
        let plate_count = plates.len();
        if selection < 0 || plates.is_empty() {
            invalid_selection = true;
            return Err(SliceError::InvalidInput(
                "invalid CLI plate selection".to_owned(),
            ));
        }
        let applied = prepare_plates(
            loaded,
            (plates, selected_printer),
            overrides,
            &context,
            |plate, report| {
                current = plate;
                if let Some(report) = report {
                    loaded_report.clone_from(report);
                }
            },
        )?;
        for (plate, state, mut plate_report) in applied {
            current = plate;
            let mut sink = make_sink(plate, plate_count, &plate_report)?;
            let result = slice_plate_to_sink(
                (metadata, record_moves),
                (&mut context, &mut sink),
                (Some(&mut plate_report), None),
                None,
                |_, context| {
                    perimeters::prepare_post_layer_region_perimeters(
                        PlateInput::Applied(Box::new(state)),
                        context,
                    )
                },
            );
            loaded_report = plate_report;
            let streamed = result?;
            on_complete(plate, sink, &loaded_report, &streamed.result)?;
        }
        Ok(())
    };
    let result = overrides
        .validate_cli_config()
        .and_then(|()| match settings {
            CliPlatesSettings::Embedded { system_catalog } => run(ProjectSource {
                filename,
                transforms: transforms.to_vec(),
                input: saved_input,
                max_triangle_count: 0,
                plate: selected,
                overrides,
                system_catalog,
                cli: true,
                cli_mixed_filament_checks: true,
                ..ProjectSource::from(input)
            }),
            CliPlatesSettings::RetainedRefresh(refresh) => run(ProjectSource {
                filename,
                transforms: transforms.to_vec(),
                input: refresh_input,
                plate: selected,
                overrides,
                refresh: Some(crate::profiles::ProjectPresetRefresh::native_cli_slice(
                    refresh,
                    skip_modified_gcodes,
                    selected,
                    enable_timelapse,
                )),
                cli: true,
                cli_mixed_filament_checks: true,
                ..ProjectSource::from(input)
            }),
            CliPlatesSettings::Catalog { json, uptodate } => with_edited_profile_source(
                saved_input,
                (
                    ProfileSliceRequest {
                        filename,
                        catalog_json: json,
                        selection_json: if uptodate {
                            r#"{"from_project":true,"uptodate":true}"#
                        } else {
                            r#"{"from_project":true,"uptodate":false}"#
                        },
                        plate: selected,
                        overrides,
                        placement: Placement::None,
                    },
                    crate::Composition::Cli,
                ),
                &crate::plater::NO_EDITS,
                |mut source| {
                    source.transforms = transforms.to_vec();
                    run(source)
                },
            ),
            CliPlatesSettings::Files {
                settings,
                filaments,
                catalog_json,
                loaded_sources,
                retained_refresh,
                uptodate,
            } => {
                let mut report = SlicedPlate::default();
                with_load_settings_source(
                    (
                        profile_entry::cli_loaded_input(
                            input,
                            placement.map(|_| {
                                (arrange, allow_rotations, allow_multicolor_oneplate, align)
                            }),
                            skip_objects,
                            repetitions,
                            ensure_on_bed,
                        ),
                        input,
                        embedded_raw.as_ref(),
                    ),
                    LoadSettingsSliceRequest {
                        filename,
                        catalog_json,
                        loaded_sources,
                        uptodate,
                        settings,
                        filaments,
                        plate: selected,
                        overrides,
                        placement: Placement::None,
                        orient,
                        sliced_plate: &mut report,
                    },
                    retained_refresh.map(|refresh| {
                        crate::profiles::ProjectPresetRefresh::native(refresh, skip_modified_gcodes)
                    }),
                    false,
                    |mut source| {
                        source.transforms = transforms.to_vec();
                        run(source)
                    },
                )
            }
        });
    result.map_err(|error| CliPlateFailure {
        kind: if invalid_selection {
            CliPlateFailureKind::Selection
        } else {
            CliPlateFailureKind::Slice(Box::new(error))
        },
        plate: if invalid_selection { 0 } else { current },
        report: Box::new(loaded_report),
    })
}

fn prepare_plates(
    loaded: state::LoadedSlice,
    (plates, selected_printer): (Vec<u32>, Option<&str>),
    overrides: &ConfigOverrides,
    context: &SlicerContext<'_>,
    mut progress: impl FnMut(u32, Option<&SlicedPlate>),
) -> Result<Vec<(u32, state::AppliedPlate, SlicedPlate)>, SliceError> {
    let fit_tower = loaded.fit_tower;
    let mut project = loaded.project;
    for &plate in &plates {
        progress(plate, None);
        if fit_tower {
            let prep = Some((&loaded.preparation, overrides));
            project = crate::plater::fit_slice_wipe_tower(project, Some(plate), prep)?;
        }
    }
    super::saved_diagnostics::flush(&mut project, context.saved_project_diagnostic_callback());
    if context.cli_precheck_enabled() {
        return Err(SliceError::CliPrecheckComplete);
    }
    plates
        .into_iter()
        .map(|plate| {
            progress(plate, None);
            let access = super::slicedata::load::SliceDataAccess::none();
            let validation = state::PlateValidation {
                print: true,
                cli: true,
                cli_mixed_filament_checks: true,
                allow_mix_temp: context.allow_mix_temp(),
                max_triangle_count: context.max_triangle_count,
                cli_manual_filament_check: context.cli_manual_filament_check,
                arranged_without_rotations: loaded.arranged_without_rotations,
                skip_objects: context.cli_skip_objects.to_vec(),
                sliced_count: (context.cli_repetitions > 1)
                    .then_some(context.cli_repetitions as u32),
                cli_precheck: false,
                ..Default::default()
            };
            let mut metadata_report = SlicedPlate::default();
            let mut state = state::apply_plate(
                project.cli_plate_view(plate, loaded.plate.is_some())?,
                (selected_printer, access, None),
                validation,
                state::PlatePreparation {
                    preparation: Some((&loaded.preparation, overrides)),
                    saved_diagnostic: context.saved_project_diagnostic_callback(),
                },
                |project| {
                    let (layer_height, wall_loops, sparse_infill_density) =
                        project.report_settings();
                    metadata_report.layer_height = f64::from(layer_height);
                    metadata_report.wall_loops = wall_loops;
                    metadata_report.sparse_infill_density = f64::from(sparse_infill_density);
                    progress(plate, Some(&metadata_report));
                },
            )?;
            super::saved_diagnostics::flush_pending(
                &mut state.project,
                context.saved_project_diagnostic_callback(),
            );
            let mut report = SlicedPlate::default();
            state.report(&mut report);
            progress(plate, Some(&report));
            Ok((plate, state, report))
        })
        .collect()
}
