//! `Print.cpp:2441-2451`: the prime-tower filament must not be a mixed slot.
use crate::{
    PrintValidationKind, Project, SliceError, WarningLink,
    project::{
        effective_config::{types::BoundedResolvedProjectConfig, usage::has_wipe_tower},
        raw_settings::RawConfigValue,
    },
};

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_number: u32,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    if resolved.objects.is_empty() {
        return Ok(());
    }
    let filament_count = settings.filament.gcode.filament_diameter.0.len();
    if !has_wipe_tower(settings, filament_count) {
        return Ok(());
    }
    let selector = settings.process.print.wipe_tower_filament.0;
    if selector <= 0 {
        return Ok(());
    }
    let slot = (selector - 1) as usize;
    let mixed = project
        .documents()
        .project_settings_raw
        .get("filament_is_mixed")
        .and_then(|flags| flags.element(slot))
        .and_then(RawConfigValue::token)
        .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"));
    if !mixed {
        return Ok(());
    }
    Err(SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message: "The wipe tower filament cannot be a mixed filament.".to_owned(),
        plate_index: plate_number,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(Some(WarningLink::option(
            "wipe_tower_filament",
        )))),
    })
}
