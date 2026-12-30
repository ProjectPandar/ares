//! Window-only PartPlate compatibility and flushing notices
//! (`GLCanvas3D.cpp:3780-3835,12850-12865`, `PartPlate.cpp:3702-3888`,
//! `PrintConfig.hpp:2732-2777`).

mod filament_printable;
mod flushing_zero;
mod mixed_broken;
mod mixed_single;
mod mixture;
mod nozzle_incompatible;
mod pla_petg;

use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    config::DynamicPrintConfig, expand_mixed_filaments, has_any_mixed_filament,
};
use crate::{Project, ProjectSettings, SliceError};

/// Notices computed from the window's full config and project config for the current plate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlateNotices {
    pub filament_printable: Option<String>,
    pub pla_petg_mixed: Option<String>,
    pub mixture_filament_incompatible: Option<String>,
    pub single_extruder_mixed_filament: Option<String>,
    pub flushing_volume_zero: Option<String>,
    pub nozzle_filament_incompatible: Option<String>,
    pub mixed_filament_broken: Option<String>,
}

impl PlateNotices {
    pub fn is_empty(&self) -> bool {
        self.filament_printable.is_none()
            && self.pla_petg_mixed.is_none()
            && self.mixture_filament_incompatible.is_none()
            && self.single_extruder_mixed_filament.is_none()
            && self.flushing_volume_zero.is_none()
            && self.nozzle_filament_incompatible.is_none()
            && self.mixed_filament_broken.is_none()
    }
}

pub(crate) fn collect(
    project: &Project,
    settings: &ProjectSettings,
    is_bbl: bool,
    full_config: &DynamicPrintConfig,
) -> Result<PlateNotices, SliceError> {
    let project_config = project_config(project, settings)?;
    let used = used_filaments(project, &project_config);
    Ok(PlateNotices {
        filament_printable: filament_printable::check(project, full_config, &used),
        pla_petg_mixed: pla_petg::check(full_config, &used),
        mixture_filament_incompatible: mixture::check(full_config, &used),
        single_extruder_mixed_filament: mixed_single::check(project, full_config, &project_config),
        flushing_volume_zero: flushing_zero::check(settings, is_bbl, &project_config, &used),
        nozzle_filament_incompatible: nozzle_incompatible::check(settings),
        mixed_filament_broken: mixed_broken::check(project, settings, full_config)?,
    })
}

/// `preset_bundle->project_config` values the GUI reads directly: raw project keys overlay the
/// full config (`user`/project layer), including mixed-slot flags and flush data.
fn project_config(
    project: &Project,
    settings: &ProjectSettings,
) -> Result<DynamicPrintConfig, SliceError> {
    let mut config = DynamicPrintConfig::new(settings)?;
    let raw = &project.documents().project_settings_raw;
    for key in [
        "filament_is_mixed",
        "filament_mixed_components",
        "flush_volumes_matrix",
        "flush_multiplier",
    ] {
        if let Some(value) = raw.get(key)
            && let Some(token) = value.option_token(key).map_err(SliceError::InvalidInput)?
        {
            config.set_deserialize_strict(key, &token)?;
        }
    }
    Ok(config)
}

/// `PartPlate::get_extruders(true)`: the plate's used filaments, with mixed slots expanded to
/// their physical components.
fn used_filaments(project: &Project, project_config: &DynamicPrintConfig) -> Vec<i32> {
    let used: Vec<i32> = crate::project_slice::used_slots(project)
        .into_iter()
        .filter(|&id| id >= 1)
        .collect();
    let mixed = project_config.option("filament_is_mixed");
    let is_mixed = mixed.bools();
    if !has_any_mixed_filament(is_mixed) {
        return used;
    }
    let components = project_config.option("filament_mixed_components");
    let slots: Vec<u32> = used
        .iter()
        .filter(|&&id| id >= 1)
        .map(|&id| (id - 1) as u32)
        .collect();
    expand_mixed_filaments(&slots, is_mixed, components.strings())
        .into_iter()
        .map(|id| id as i32 + 1)
        .collect()
}

/// `contain_any_instance_totally`: after the print-volume gate, `is_printable` is exactly an
/// instance in the plate's volume; the selected plate view lists only objects on the plate.
fn contain_any_instance_totally(object: &crate::ProjectObject) -> bool {
    object
        .instances()
        .iter()
        .any(crate::ProjectInstance::is_printable)
}
