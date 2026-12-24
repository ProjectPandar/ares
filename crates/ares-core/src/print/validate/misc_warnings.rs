//! `Print.cpp:2217-2321,2968,3002`: remaining warning-only checks.

use crate::ValidationWarning;
use crate::{
    ProcessPrintSequence, ProcessWallSequence, Project, ProjectSettings,
    project::{
        effective_config::types::BoundedResolvedProjectConfig, raw_settings::RawConfigValue,
    },
    project_slice::extruders::collect_project_object_extruders,
};

const GRADIENT_WITHOUT_SUBLAYER: &str = "A gradient mixed filament is used, but 'Mixed color sublayer' is disabled. The gradient will not be printed.";
const BELT_PURGE_BY_OBJECT: &str = "The belt purge tower is not generated in \"By object\" print sequence; filament changes will not be purged.";
const BELT_PURGE_MISSING: &str = "The belt purge tower is enabled but the project has no purge tower object; filament changes will not be purged. Open the project in the application to generate the tower.";
const PRECISE_Z_WITH_TOWER: &str =
    "Enabling both precise Z height and the prime tower may cause slicing errors.";
const CLUMP_WITHOUT_TOWER: &str =
    "A prime tower is required for clumping detection; otherwise, there may be flaws on the model.";
const PRECISE_WALL_IGNORED: &str =
    "The precise wall option will be ignored for outer-inner or inner-outer-inner wall sequences.";
const SHRINKAGE_MISMATCH: &str = "Filament shrinkage will not be used because filament shrinkage for the used filaments does not match.";

fn flag(raw: &crate::project::raw_settings::ProjectSettingsRaw, key: &str, slot: usize) -> bool {
    raw.get(key)
        .and_then(|values| values.element(slot))
        .and_then(RawConfigValue::token)
        .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
}

pub(super) fn gradient_warning(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Option<ValidationWarning> {
    let settings = &resolved.views.full;
    if settings.process.print.enable_mixed_color_sublayer.0 {
        return None;
    }
    let raw = &project.documents().project_settings_raw;
    resolved
        .usage
        .supported_used_filaments
        .iter()
        .copied()
        .any(|slot| {
            flag(raw, "filament_is_mixed", slot) && flag(raw, "filament_mixed_gradient", slot)
        })
        .then(|| {
            ValidationWarning::from_check(
                GRADIENT_WITHOUT_SUBLAYER,
                Some("enable_mixed_color_sublayer"),
                None,
            )
        })
}

fn object_extruder_count(project: &Project, resolved: &BoundedResolvedProjectConfig) -> usize {
    let mut extruders = collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    )
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        extruders.extend(
            source
                .layer_config_ranges()
                .iter()
                .filter_map(|range| range.region_overrides().extruder)
                .filter(|value| value.0 > 0)
                .map(|value| value.0 as usize - 1),
        );
    }
    extruders.sort_unstable();
    extruders.dedup();
    extruders.len()
}

fn has_belt_purge_tower(resolved: &BoundedResolvedProjectConfig) -> bool {
    resolved
        .objects
        .iter()
        .any(|object| object.object.belt_purge_tower_object.0)
}

pub(super) fn belt_purge_warnings(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Vec<ValidationWarning> {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    if !printer.belt_printer.0 || !printer.enable_belt_purge_tower.0 {
        return Vec::new();
    }
    let sequence = settings.process.print.print_sequence;
    if sequence == ProcessPrintSequence::ByObject
        && resolved.usage.supported_used_filaments.len() > 1
    {
        return vec![ValidationWarning::from_check(
            BELT_PURGE_BY_OBJECT,
            Some("enable_belt_purge_tower"),
            None,
        )];
    }
    if sequence != ProcessPrintSequence::ByObject
        && !settings.process.print.spiral_mode.0
        && object_extruder_count(project, resolved) > 1
        && !has_belt_purge_tower(resolved)
    {
        return vec![ValidationWarning::from_check(
            BELT_PURGE_MISSING,
            Some("enable_belt_purge_tower"),
            None,
        )];
    }
    Vec::new()
}

pub(super) fn precise_z_clump_warnings(
    resolved: &BoundedResolvedProjectConfig,
) -> Vec<ValidationWarning> {
    let settings = &resolved.views.full;
    if settings.process.print.enable_prime_tower.0 {
        return resolved
            .objects
            .iter()
            .any(|object| object.object.precise_z_height.0)
            .then(|| {
                ValidationWarning::from_check(PRECISE_Z_WITH_TOWER, Some("precise_z_height"), None)
            })
            .into_iter()
            .collect();
    }
    settings
        .process
        .gcode
        .enable_wrapping_detection
        .0
        .then(|| {
            ValidationWarning::from_check(CLUMP_WITHOUT_TOWER, Some("enable_prime_tower"), None)
        })
        .into_iter()
        .collect()
}

pub(super) fn precise_wall_warning(settings: &ProjectSettings) -> Option<ValidationWarning> {
    (settings.process.region.precise_outer_wall.0
        && settings.process.region.wall_sequence != ProcessWallSequence::InnerOuter)
        .then(|| {
            ValidationWarning::from_check(PRECISE_WALL_IGNORED, Some("precise_outer_wall"), None)
        })
}

pub(super) fn shrinkage_warning(
    resolved: &BoundedResolvedProjectConfig,
) -> Option<ValidationWarning> {
    (!resolved.same_shrinkage_compensations)
        .then(|| ValidationWarning::from_check(SHRINKAGE_MISMATCH, None, None))
}
