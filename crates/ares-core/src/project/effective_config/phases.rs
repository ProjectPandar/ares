use crate::{
    Project, ProjectSettings, SliceError,
    options::{
        MaterializedProjectVariants, materialize_project_variants,
        project_config_views::resolve_project_config_views,
        project_fdm_normalization::{ProjectFdmNormalizationKey, normalize_fdm_1, normalize_fdm_2},
    },
    print::validate::project_is_bbl,
};

mod observer;

pub(crate) use super::prepared_source;

use super::{
    ValidatedMaterializedProject,
    candidates::{resolve_project_candidates, resolve_project_objects},
    grouping::{GroupedPrintObjects, group_print_object_transforms},
    shrinkage,
    types::{BoundedProjectUsage, BoundedResolvedProjectConfig, ResolvedProjectObject},
    usage::{ProjectUsageSources, collect_bounded_project_usage},
    validate_materialized_project,
};
use observer::{
    CandidatePass, MaterializationPass, NoopObserver, NormalizeFdm2Pass, PhaseObserver, UsagePass,
};

pub(super) fn resolve_bounded_project_config(
    project: &Project,
) -> Result<BoundedResolvedProjectConfig, SliceError> {
    let context = crate::options::flush_matrix::PreparationContext::current(
        project.settings(),
        &project.documents().project_settings_raw,
    )?;
    resolve_bounded_project_config_with_preparation(
        project,
        &context,
        &crate::ConfigOverrides::default(),
    )
}

pub(crate) fn resolve_bounded_project_config_with_preparation(
    project: &Project,
    context: &crate::options::flush_matrix::PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<BoundedResolvedProjectConfig, SliceError> {
    let new_extruder_count = context.extruder_count(project.settings());
    resolve_with_observer(
        project,
        super::prepared_source(project, context, overrides)?,
        new_extruder_count,
        &mut NoopObserver,
    )
}

/// `PrintConfig.cpp:11402-11457` (`normalize_filament_values_to_variants`):
/// after `normalize_fdm_1` materializes the nullable retract override under
/// spiral mode, lay its single value out across `filament_self_index` before
/// the printer/filament variant materialization reduces the config.
fn layout_spiral_filament_retract(settings: &mut ProjectSettings) {
    if !settings.process.print.spiral_mode.0 {
        return;
    }
    let ids = &settings.project.preset.filament_self_index.0;
    let Some(max) = ids.iter().map(|id| id.0).max() else {
        return;
    };
    if max <= 0 || max as usize >= ids.len() {
        return;
    }
    let filament_count = max as usize;
    let values = &mut settings
        .filament
        .retract_overrides
        .filament_retract_when_changing_layer;
    if values.len() != filament_count && values.len() != 1 {
        return;
    }
    let single = values.len() == 1;
    let source = values.clone();
    *values = ids
        .iter()
        .map(|id| {
            let index = usize::try_from(id.0 - 1)
                .ok()
                .filter(|&index| !single && index < filament_count)
                .unwrap_or(0);
            source[index].clone()
        })
        .collect();
}

fn resolve_with_observer(
    project: &Project,
    mut normalized_source: ProjectSettings,
    new_extruder_count: usize,
    observer: &mut impl PhaseObserver,
) -> Result<BoundedResolvedProjectConfig, SliceError> {
    normalize_fdm_1(
        &mut normalized_source,
        &project.documents().project_settings_raw,
    );
    layout_spiral_filament_retract(&mut normalized_source);
    observer.normalize_fdm_1(&normalized_source);
    super::scarf_joint_seam::apply(&mut normalized_source, project.objects());

    let has_mixed_filament = project
        .documents()
        .project_settings_raw
        .get("filament_is_mixed")
        .is_some_and(|flags| {
            (0..flags.len()).any(|index| {
                flags
                    .element(index)
                    .and_then(|value| value.token())
                    .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
            })
        });
    let mut first = normalized_source;
    call_normalize_fdm_2(
        &mut first,
        NormalizeFdm2Pass::ColdFirst,
        (0, 0),
        has_mixed_filament,
        observer,
    );
    let MaterializedProjectVariants {
        full: materialized,
        checkpoint: filament_variant_checkpoint,
        process_variant_indices,
        diagnostics: saved_diagnostics,
    } = materialize(
        first,
        &project.documents().project_settings_raw,
        MaterializationPass::First,
        observer,
    )?;
    first = materialized;
    let given = crate::options::default_tolerance::keep_print_defaults(&mut first)?;
    let first_validated = validate_materialized_project(&first, project)?;
    let belt = first.printer.remaining.belt_printer.0;
    let grouped = group_print_object_transforms(project.objects(), belt.then_some(1.0));
    observer.validate_and_group(MaterializationPass::First, &grouped);

    let first_shells = resolve_project_objects(
        &first,
        first_validated,
        project.objects(),
        &grouped,
        &process_variant_indices,
    )?;
    observer.resolve_object_shells(&first_shells);
    let first_pre_region = collect_usage(
        UsagePass::FirstPreRegion,
        ProjectUsageSources {
            settings: &first,
            objects: project.objects(),
            grouped: &grouped,
            resolved: &first_shells,
            custom_tool_changes: &[],
        },
        &first,
        observer,
    );

    let print_object_count = grouped.effective_print_object_count;
    let printable_instance_count = grouped.printable_instance_count;
    let mut unnormalized = first.clone();
    let first_changed_keys = call_normalize_fdm_2(
        &mut first,
        NormalizeFdm2Pass::FirstLate,
        (
            printable_instance_count,
            first_pre_region.supported_used_filaments.len(),
        ),
        has_mixed_filament,
        observer,
    );
    // PrintApply.cpp:1947–1959 selects shrinkage before final transforms.
    let compensation = shrinkage::compensation(
        project,
        &first,
        first_validated.logical_filament_count,
        &process_variant_indices,
    );
    let grouped = if belt {
        group_print_object_transforms(project.objects(), Some(compensation.1))
    } else {
        let mut grouped = grouped;
        for group in grouped
            .by_object
            .iter_mut()
            .flat_map(|object| &mut object.groups)
        {
            group.transform = group
                .transform
                .with_shrinkage_compensation((compensation.0, compensation.1));
        }
        grouped
    };
    let objects = resolve_candidates(
        CandidatePass::Final,
        &first,
        first_validated,
        (
            project,
            &grouped,
            &process_variant_indices,
            (compensation.1, belt),
        ),
        observer,
    )?;
    let custom_tool_changes = project
        .curr_plate_custom_gcodes()
        .gcodes
        .into_iter()
        .filter(|item| item.kind == crate::gcode_processor::CustomGCodeType::ToolChange)
        .map(|item| item.extruder)
        .collect::<Vec<_>>();
    let post_region_usage = collect_usage(
        UsagePass::PostRegion,
        ProjectUsageSources {
            settings: &first,
            objects: project.objects(),
            grouped: &grouped,
            resolved: &objects,
            custom_tool_changes: &custom_tool_changes,
        },
        &first,
        observer,
    );
    // PrintApply.cpp:2208-2216 rechecks the retained configuration, then
    // applies only keys that differ from the configuration already applied.
    let mut changed_keys = call_normalize_fdm_2(
        &mut unnormalized,
        NormalizeFdm2Pass::PostRegion,
        (
            printable_instance_count,
            post_region_usage.supported_used_filaments.len(),
        ),
        has_mixed_filament,
        observer,
    );
    changed_keys.extend(first_changed_keys);
    changed_keys.retain(|key| match key {
        ProjectFdmNormalizationKey::EnablePrimeTower => {
            first.process.print.enable_prime_tower != unnormalized.process.print.enable_prime_tower
        }
        ProjectFdmNormalizationKey::IndependentSupportLayerHeight => {
            first.process.print.independent_support_layer_height
                != unnormalized.process.print.independent_support_layer_height
        }
    });
    for key in changed_keys {
        match key {
            ProjectFdmNormalizationKey::EnablePrimeTower => {
                first.process.print.enable_prime_tower.0 =
                    unnormalized.process.print.enable_prime_tower.0;
            }
            ProjectFdmNormalizationKey::IndependentSupportLayerHeight => {
                first.process.print.independent_support_layer_height.0 = unnormalized
                    .process
                    .print
                    .independent_support_layer_height
                    .0;
            }
        }
    }
    let usage = collect_usage(
        UsagePass::FinalPostNormalize,
        ProjectUsageSources {
            settings: &first,
            objects: project.objects(),
            grouped: &grouped,
            resolved: &objects,
            custom_tool_changes: &custom_tool_changes,
        },
        &first,
        observer,
    );
    // Temporary applied-map snapshot until ToolOrdering runs after validation.
    let applied_filament_map = first.project.gcode.filament_map.clone();
    if first.project.gcode.filament_map_mode != crate::ProjectFilamentMapMode::NozzleManual
        && first
            .project
            .gcode
            .extruder_ams_count
            .0
            .iter()
            .all(|value| value.is_empty())
    {
        crate::options::filament_map_recommend::prepare_multi_extruder_cli_defaults(
            &mut first,
            new_extruder_count,
        );
    }
    // ToolOrdering::initialize re-derives the map before G-code export
    // (ToolOrdering.cpp:1288-1303; Print::update_filament_maps_to_config).
    crate::options::filament_map_recommend::apply_recommended_filament_map(
        &mut first,
        new_extruder_count,
    );
    // PrintApply.cpp:1379–1386 and BeltTransform.hpp::physical_tilt.
    let printer = &mut first.printer.remaining;
    if printer.belt_printer.0 {
        let magnitude = printer.belt_slice_rotation_angle.0.abs();
        printer.build_plate_tilt_x.0 = if printer.belt_slice_rotation == crate::BeltRotationAxis::X
        {
            magnitude
        } else {
            0.0
        };
        printer.build_plate_tilt_y.0 = if printer.belt_slice_rotation == crate::BeltRotationAxis::Y
        {
            magnitude
        } else {
            0.0
        };
    }
    observer.resolve_views(&first);
    let mut views = resolve_project_config_views(first, &project.documents().project_settings_raw)?;
    views.given = given;
    Ok(BoundedResolvedProjectConfig {
        is_bbl: project_is_bbl(&views.full, &project.documents().project_settings_raw, None)?,
        views,
        filament_variant_checkpoint,
        applied_filament_map,
        process_nozzle_assignments: None,
        published_maps: None,
        slice_used_filaments: Vec::new(),
        slice_first_layer_filaments: Vec::new(),
        process_variant_indices,
        logical_filament_count: first_validated.logical_filament_count,
        shrinkage_z: compensation.1,
        same_shrinkage_compensations: compensation.2,
        usage,
        print_object_count,
        new_extruder_count,
        objects,
        saved_diagnostics,
    })
}

fn resolve_candidates(
    pass: CandidatePass,
    settings: &ProjectSettings,
    validated: ValidatedMaterializedProject,
    (project, grouped, process_variant_indices, layer_z_scale): (
        &Project,
        &GroupedPrintObjects,
        &[usize],
        (f64, bool),
    ),
    observer: &mut impl PhaseObserver,
) -> Result<Vec<ResolvedProjectObject>, SliceError> {
    let resolved = resolve_project_candidates(
        settings,
        validated,
        (project, grouped, process_variant_indices, layer_z_scale),
    )?;
    observer.candidates(pass, &resolved);
    Ok(resolved)
}

fn materialize(
    source: ProjectSettings,
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
    pass: MaterializationPass,
    observer: &mut impl PhaseObserver,
) -> Result<MaterializedProjectVariants, SliceError> {
    let materialized =
        materialize_project_variants(&source, &source.project.gcode.filament_map, raw)?;
    observer.materialize(pass, &source, &materialized.full);
    Ok(materialized)
}

fn call_normalize_fdm_2(
    settings: &mut ProjectSettings,
    pass: NormalizeFdm2Pass,
    (object_count, used_filament_count): (usize, usize),
    has_mixed_filament: bool,
    observer: &mut impl PhaseObserver,
) -> Vec<ProjectFdmNormalizationKey> {
    let keys = normalize_fdm_2(
        settings,
        object_count,
        used_filament_count,
        has_mixed_filament,
    );
    observer.normalize_fdm_2(pass, (object_count, used_filament_count), &keys, settings);
    keys
}

fn collect_usage(
    pass: UsagePass,
    sources: ProjectUsageSources<'_>,
    wipe_settings: &ProjectSettings,
    observer: &mut impl PhaseObserver,
) -> BoundedProjectUsage {
    let resolved = sources.resolved;
    let source_settings = sources.settings;
    let usage = collect_bounded_project_usage(sources, wipe_settings);
    observer.usage(pass, &usage, resolved, (source_settings, wipe_settings));
    usage
}
