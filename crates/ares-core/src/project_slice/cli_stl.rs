//! Native CLI's apply and process passes for arranged STL inputs.

use std::collections::HashSet;

use crate::{
    GenerationMetadata, ImportedStl, LoadSettingsSliceRequest, ProcessedGCode, Project,
    ProjectVolumeType, SliceError, SlicedPlate, SlicerContext, profiles::Placement,
    profiles::entry::load_settings::with_load_settings_source,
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
pub fn slice_stl_models_with_load_settings<'a>(
    models: Vec<ImportedStl>,
    request: LoadSettingsSliceRequest<'_>,
    selection: u32,
    mut context: SlicerContext<'a>,
    record_moves: bool,
) -> Result<impl Iterator<Item = Result<SlicedStlPlate, StlPlateFailure>> + use<'a>, StlPlateFailure>
{
    let capture_archive = request.placement == Placement::Arrange;
    if models.is_empty() {
        return Err(StlPlateFailure::before_process(
            SliceError::EmptyInput,
            0,
            None,
        ));
    }
    let single_input = models.len() == 1;
    let ensure_on_bed = single_input && models[0].cli_ensure_on_bed;
    let skip_fresh_stl = models.iter().any(|model| model.cli_skip_fresh_stl);
    let model = Project::from_cli_stl_models(models);
    let mut print_settings = None;
    let mut plate = 0;
    let pending = with_load_settings_source(
        (ProjectInput::Model(&model), &[], None),
        request,
        None,
        true,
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
            let result = state.report(&mut report).and_then(|()| {
                slice_plate(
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
                )
            });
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
    let profile_entry::LoadedProfileSlice {
        mut project,
        preparation,
        arranged_without_rotations,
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
            let project = &loaded.project;
            let mut placements = Vec::new();
            let mut covered = HashSet::new();
            for plate in project.plates() {
                for identity in plate.instances() {
                    covered.insert((identity[0], identity[1]));
                    placements.push(placed_instance(project, identity)?);
                }
            }
            // Instances the arrangement left off every plate still export
            // (`export_models` writes every object, `OrcaSlicer.cpp:8332`)
            // at the transform the arrange left them with: the setter
            // applies only arranged items (`ModelArrange.cpp:105-118`), so
            // unplaced instances keep their loaded transform.
            placements.extend(missing_placements(project, &covered)?);
            Ok(placements)
        },
    )
}

fn missing_placements(
    project: &Project,
    covered: &HashSet<(u32, u32)>,
) -> Result<Vec<ArrangedInstancePlacement>, SliceError> {
    let mut placements = Vec::new();
    for object in project.objects() {
        for instance in object.instances() {
            let key = (object.id(), instance.instance_id());
            if covered.contains(&key) {
                continue;
            }
            let identity = [
                object.id(),
                instance.instance_id(),
                instance
                    .saved_identify_id()
                    .unwrap_or_else(|| instance.labeled_id()),
            ];
            placements.push(placed_instance(project, &identity)?);
        }
    }
    Ok(placements)
}

fn placed_instance(
    project: &Project,
    identity: &[u32; 3],
) -> Result<ArrangedInstancePlacement, SliceError> {
    let refuse = |reason: &str| SliceError::UnsupportedProjectFeature(reason.to_owned());
    let object = project
        .objects()
        .iter()
        .find(|object| object.id() == identity[0])
        .ok_or_else(|| refuse("arranged STL export placement"))?;
    let instance = object
        .instances()
        .iter()
        .find(|instance| instance.instance_id() == identity[1])
        .ok_or_else(|| refuse("arranged STL export placement"))?;
    let volume = object
        .volumes()
        .iter()
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .ok_or_else(|| refuse("arranged STL export placement"))?;
    Ok(ArrangedInstancePlacement {
        name: object.name().to_owned(),
        instance: instance.transform().to_column_major(),
        volume: volume.transform().to_column_major(),
    })
}
