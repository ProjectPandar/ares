use crate::options::effective_filament_type;
use crate::{Project, SliceError, filament_mixer, project::raw_settings::RawConfigValue};

use super::manual_filament;

/// `OrcaSlicer.cpp:6680-6721`: refuse a plate whose unexpanded slots use a type-mismatched mixed slot.
pub(super) fn check_plate(project: &Project, plate_index: u32) -> Result<(), SliceError> {
    let raw = &project.documents().project_settings_raw;
    let flags = raw.get("filament_is_mixed").map_or(0, RawConfigValue::len);
    if flags == 0 {
        return Ok(());
    }
    let is_mixed: Vec<bool> = (0..flags)
        .map(|slot| crate::options::slot_is_mixed(raw, slot))
        .collect();
    if !is_mixed.iter().any(|&mixed| mixed) {
        return Ok(());
    }
    let components: Vec<String> = (0..flags)
        .map(|slot| {
            raw.get("filament_mixed_components")
                .and_then(|values| values.element(slot))
                .and_then(|value| value.token())
                .unwrap_or_default()
        })
        .collect();
    let count = project.cli_filament_count();
    let physical = count.saturating_sub(is_mixed.iter().filter(|&&mixed| mixed).count());
    let settings = project.settings();
    let types = &settings.filament.gcode.filament_type.0;
    let supports = &settings.filament.gcode.filament_is_support.0;
    let ids = &settings.project.gcode.filament_ids.0;
    let physical_types: Vec<String> = (0..physical)
        .map(|slot| {
            let raw_type = types
                .get(slot)
                .or_else(|| types.first())
                .cloned()
                .unwrap_or_default();
            let support = supports
                .get(slot)
                .or_else(|| supports.first())
                .is_some_and(|value| value.0);
            let filament_id = ids.get(slot).or_else(|| ids.first()).map(String::as_str);
            let kind = effective_filament_type(filament_id, &raw_type, support).value;
            if kind.is_empty() {
                "PLA".to_owned()
            } else {
                kind
            }
        })
        .collect();
    let mismatched = filament_mixer::check_mixed_filament_type_consistency(
        &is_mixed,
        &components,
        &physical_types,
    );
    if mismatched.is_empty() {
        return Ok(());
    }
    let slots = manual_filament::used_slots(project);
    if mismatched
        .iter()
        .any(|&slot| slots.contains(&(slot as i32 + 1)))
    {
        return Err(SliceError::MixedFilamentInvalid { plate_index });
    }
    Ok(())
}
