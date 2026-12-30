//! `Sidebar::update_mixed_filament_list` (`Plater.cpp:4346-4421`) mixed-slot
//! integrity and type-consistency checks (`FilamentMixer.cpp:493-518,584-613`).

use super::project_config;
use crate::filament_mixer;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components;
use crate::{Project, ProjectSettings};

pub(super) const TEXT: &str =
    "Mixed filament has invalid or mismatched components. Please re-edit affected entries.";

pub(super) fn check(
    project: &Project,
    settings: &ProjectSettings,
    full_config: &DynamicPrintConfig,
) -> Result<Option<String>, crate::SliceError> {
    let project_config = project_config(project, settings)?;
    let mixed = project_config.option("filament_is_mixed");
    let is_mixed = mixed.bools();
    let physical = is_mixed
        .len()
        .saturating_sub(is_mixed.iter().filter(|&&flag| flag).count());
    if physical < 2 || !is_mixed.iter().any(|&flag| flag) {
        return Ok(None);
    }
    let components = project_config.option("filament_mixed_components");
    let components = components.strings();
    let mut broken = false;
    for (slot, &mixed_slot) in is_mixed.iter().enumerate() {
        if !mixed_slot {
            continue;
        }
        let Some(text) = components.get(slot).filter(|text| !text.is_empty()) else {
            broken = true;
            break;
        };
        let parsed = parse_mixed_components(text);
        if parsed.len() < 2
            || parsed
                .iter()
                .any(|&component| component < 1 || component as usize > physical)
        {
            broken = true;
            break;
        }
    }
    if !broken {
        let types = full_config.option("filament_type");
        let types = types.strings();
        let physical_types: Vec<String> = (0..physical)
            .map(|slot| {
                types
                    .get(slot)
                    .filter(|kind| !kind.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "PLA".to_owned())
            })
            .collect();
        broken = !filament_mixer::check_mixed_filament_type_consistency(
            is_mixed,
            components,
            &physical_types,
        )
        .is_empty();
    }
    Ok(broken.then(|| TEXT.to_owned()))
}
