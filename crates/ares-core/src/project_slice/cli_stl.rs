//! Native CLI's apply and process passes for fresh positional models.

use crate::{
    GenerationMetadata, ImportedStl, LoadSettingsSliceRequest, ProcessedGCode, Project,
    ProjectInstance, ProjectObject, ProjectVolumeType, SliceError, SlicedPlate, SlicerContext,
    profiles::Placement, profiles::entry::load_settings::with_load_settings_source,
};

use super::{
    ProjectInput, ProjectSource, perimeters, profile_entry, slice_plate, source::PlateInput, state,
};

/// One model read before plate selection (OrcaSlicer.cpp:1724–1768,6441–6446).
pub enum CliModel {
    Stl(Box<ImportedStl>),
    Obj(Box<crate::ProjectVolume>),
}

impl From<ImportedStl> for CliModel {
    fn from(model: ImportedStl) -> Self {
        Self::Stl(Box::new(model))
    }
}

impl CliModel {
    pub fn obj(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::obj::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(volume)))
    }
}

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
    ) -> Self {
        Self {
            error: Box::new(error),
            plate,
            print_settings,
            report: None,
        }
    }
}

/// Arrange and precheck the requested plates before processing any of them.
/// Pull each result in turn to process that plate and stop after the first error.
pub fn slice_stl_models_with_load_settings<'a, M: Into<CliModel>>(
    models: Vec<M>,
    request: LoadSettingsSliceRequest<'_>,
    selection: u32,
    mut context: SlicerContext<'a>,
    record_moves: bool,
) -> Result<
    impl Iterator<Item = Result<SlicedStlPlate, StlPlateFailure>> + use<'a, M>,
    StlPlateFailure,
> {
    let capture_archive = request.placement == Placement::Arrange;
    if models.is_empty() {
        return Err(StlPlateFailure::before_process(
            SliceError::EmptyInput,
            0,
            None,
        ));
    }
    let single_input = models.len() == 1;
    let models: Vec<_> = models.into_iter().map(Into::into).collect();
    let ensure_on_bed = matches!(models.as_slice(), [CliModel::Stl(stl)] if stl.cli_ensure_on_bed);
    let skip_fresh_stl = models
        .iter()
        .any(|model| matches!(model, CliModel::Stl(stl) if stl.cli_skip_fresh_stl));
    let project;
    let input = if let [CliModel::Obj(volume)] = models.as_slice() {
        ProjectInput::ImportedObj(volume)
    } else {
        let stls = models
            .into_iter()
            .map(|model| match model {
                CliModel::Stl(stl) => Ok(*stl),
                CliModel::Obj(_) => Err(StlPlateFailure::before_process(
                    SliceError::UnsupportedProjectFeature("multiple inputs with OBJ".into()),
                    0,
                    None,
                )),
            })
            .collect::<Result<_, _>>()?;
        project = Project::from_cli_stl_models(stls);
        ProjectInput::Model(&project)
    };
    let mut print_settings = None;
    let mut plate = 0;
    let pending = with_load_settings_source(
        (input, &[], None),
        request,
        None,
        matches!(input, ProjectInput::Model(_)),
        |source| {
            precheck(
                source,
                (selection, single_input, ensure_on_bed, skip_fresh_stl),
                &mut context,
                (&mut plate, &mut print_settings),
            )
        },
    )
    .map_err(|error| StlPlateFailure::before_process(error, plate, print_settings))?;
    Ok(pending
        .into_iter()
        .scan(false, move |failed, (plate, state)| {
            if *failed {
                return None;
            }
            let mut report = SlicedPlate::default();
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

fn precheck(
    mut source: ProjectSource<'_>,
    (selection, single_input, ensure_on_bed, skip_fresh_stl): (u32, bool, bool, bool),
    context: &mut SlicerContext<'_>,
    (current, print_settings): (&mut u32, &mut Option<(f64, i32, f64)>),
) -> Result<Vec<(u32, state::AppliedPlate)>, SliceError> {
    let profile = source.profile.expect("loaded settings supply a profile");
    let state::LoadedSlice {
        mut project,
        preparation,
        arranged_without_rotations,
        ..
    } = profile_entry::load_profile_slice(
        &mut source,
        profile,
        None,
        (
            single_input && context.cli_arrange_rotations,
            context.cli_align_to_y_axis.filter(|_| !single_input),
            ensure_on_bed,
        ),
    )?;
    let selected_printer = single_input.then_some(profile.printer_name());
    let plates = project
        .plates()
        .iter()
        .map(|plate| plate.id())
        .filter(|&id| selection == 0 || selection == id)
        .collect::<Vec<_>>();
    if plates.is_empty() {
        return Ok(Vec::new());
    }
    // OrcaSlicer.cpp:2042–2074: STL events are keyed to index 0.
    if let Some(custom_gcodes) = context.custom_gcodes.take() {
        project.replace_plate_custom_gcodes(custom_gcodes);
    }
    for &id in &plates {
        *current = id;
        project = crate::plater::fit_slice_wipe_tower(project, Some(id))?;
    }
    plates
        .into_iter()
        .map(|id| {
            *current = id;
            let state = state::apply_plate(
                project.plate_view(id, false)?,
                selected_printer,
                state::PlateValidation {
                    print: source.validate_print,
                    max_triangle_count: context.max_triangle_count,
                    allow_mix_temp: context.allow_mix_temp(),
                    arranged_without_rotations: single_input && arranged_without_rotations,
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
        .collect()
}

/// One arranged direct-STL placement: object name, instance matrix, and
/// model-part volume matrix (which carries CLI orientation, since
/// orientation rotates volumes rather than instances).
pub struct ArrangedInstancePlacement {
    pub name: String,
    pub instance: [f64; 16],
    pub volume: [f64; 16],
}

/// Arranged instance matrices for direct STL models, in arranged plate
/// order, paired with each object's model-part volume matrix. The
/// request must carry `Placement::Arrange`; the CLI arrange flags
/// (`OrcaSlicer.cpp:5964`, `:5978-5981`) ride in `arrange_options` as
/// `(allow_rotations, align_to_y_axis)`.
pub fn arranged_instance_placements(
    models: Vec<ImportedStl>,
    request: LoadSettingsSliceRequest<'_>,
    arrange_options: (bool, Option<bool>),
) -> Result<Vec<ArrangedInstancePlacement>, SliceError> {
    let model = Project::from_cli_stl_models(models);
    with_load_settings_source(
        (ProjectInput::Model(&model), &[], None),
        request,
        None,
        true,
        |mut source| {
            let profile = source.profile.expect("loaded settings supply a profile");
            let loaded = profile_entry::load_profile_slice(
                &mut source,
                profile,
                None,
                (arrange_options.0, arrange_options.1, false),
            )?;
            // CLI::export_models (`OrcaSlicer.cpp:8332-8370`) writes every model object.
            let mut placements = Vec::new();
            for object in loaded.project.objects() {
                for instance in object.instances() {
                    placements.push(placed_instance(object, instance)?);
                }
            }
            Ok(placements)
        },
    )
}

fn placed_instance(
    object: &ProjectObject,
    instance: &ProjectInstance,
) -> Result<ArrangedInstancePlacement, SliceError> {
    let volume = object
        .volumes()
        .iter()
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .ok_or_else(|| {
            SliceError::UnsupportedProjectFeature("arranged STL export placement".to_owned())
        })?;
    Ok(ArrangedInstancePlacement {
        name: object.name().to_owned(),
        instance: instance.transform().to_column_major(),
        volume: volume.transform().to_column_major(),
    })
}
