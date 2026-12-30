//! Window-only PartPlate compatibility and flushing notices
//! (`GLCanvas3D.cpp:3780-3835,12850-12865`, `PartPlate.cpp:3702-3888`,
//! `PrintConfig.hpp:2732-2777`).

mod filament_printable;
mod flushing_zero;
mod mixed_broken;
mod mixed_single;
mod mixture;
mod nozzle_incompatible;
pub use nozzle_incompatible::incompatible_filaments_by_nozzle;
mod pla_petg;

use super::plate_list::{OutsideInputs, PlateList};
use crate::arrangement::imex_zones::ImexZoneLayout;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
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
    pub mixed_filament_broken_used: bool,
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
            && !self.mixed_filament_broken_used
    }
}

pub(crate) const MIXED_FILAMENT_BROKEN_TEXT: &str = mixed_broken::TEXT;

pub(crate) struct CollectInput<'a> {
    pub(crate) project: &'a Project,
    pub(crate) scene: &'a Project,
    pub(crate) settings: &'a ProjectSettings,
    pub(crate) is_bbl: bool,
    pub(crate) full_config: &'a DynamicPrintConfig,
    pub(crate) plate_list: &'a PlateList,
    pub(crate) zones: &'a [ImexZoneLayout],
}

pub(crate) fn collect(input: CollectInput<'_>) -> Result<PlateNotices, SliceError> {
    let CollectInput {
        project,
        scene,
        settings,
        is_bbl,
        full_config,
        plate_list,
        zones,
    } = input;
    let project_config = project_config(project, settings)?;
    let outside: OutsideInputs<'_> = (scene, &project_config, zones);
    let used = plate_list.plate_extruders(0, outside, true)?;
    let mut objects_on_plate = Vec::new();
    for index in 0..scene.objects().len() {
        if plate_list.contains_any_totally(0, index, outside)? {
            objects_on_plate.push(index);
        }
    }
    let (mixed_filament_broken, mixed_filament_broken_used) =
        mixed_broken::check(mixed_broken::Input {
            scene,
            settings,
            project_config: &project_config,
            plate_list,
            outside,
        })?;
    Ok(PlateNotices {
        filament_printable: filament_printable::check(project, full_config, &used),
        pla_petg_mixed: pla_petg::check(full_config, &used),
        mixture_filament_incompatible: mixture::check(full_config, &used),
        single_extruder_mixed_filament: mixed_single::check(
            scene,
            full_config,
            &project_config,
            &objects_on_plate,
        ),
        flushing_volume_zero: flushing_zero::check(settings, is_bbl, &project_config, &used),
        nozzle_filament_incompatible: nozzle_incompatible::check(settings),
        mixed_filament_broken,
        mixed_filament_broken_used,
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
