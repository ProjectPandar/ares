//! A plate's filament grouping (`PartPlate::get_filament_map_mode` / `set_filament_map_mode` /
//! `set_filament_maps`, `PartPlate.cpp:5782-5821`), as `FilamentMapDialog` reads and sets it from
//! the plate's icon (`Plater::open_filament_map_setting_dialog`, `Plater.cpp:23269-23330`). See
//! `docs/architecture/web-plate-filament-grouping.md`.

use super::PlaterSession;
use crate::SliceError;
use crate::project::Metadata;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

const MODE: &str = "filament_map_mode";
const MAPS: &str = "filament_maps";
/// The constructor's mode (`PartPlate.cpp:264`): a plate whose file has no mode keeps it.
const DEFAULT_MODE: &str = "Auto For Flush";
const MANUAL: &str = "Manual";
/// `FilamentMapMode`'s file keys (`PrintConfig.cpp:734-739`); "Default" is not one.
const MODES: [&str; 4] = [DEFAULT_MODE, "Auto For Match", MANUAL, "Nozzle Manual"];

/// A plate's own `filament_map_mode`, and its `filament_map` when it holds one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlateGrouping {
    pub mode: String,
    /// 1-based nozzle per filament: 1 is the left nozzle.
    pub maps: Option<Vec<i32>>,
}

impl PlateGrouping {
    /// The plate's keys as a 3MF load applies them (`bbs_3mf.cpp:4674-4682`): a missing or
    /// unknown mode leaves the constructor's.
    fn from_metadata(metadata: &[Metadata]) -> Self {
        let value = |key| metadata.iter().find(|item| item.key == key);
        let mode = value(MODE)
            .map(|item| item.value.as_str())
            .filter(|mode| MODES.contains(mode))
            .unwrap_or(DEFAULT_MODE);
        let maps = value(MAPS).and_then(|item| {
            item.value
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<Vec<i32>, _>>()
                .ok()
        });
        Self {
            mode: mode.to_owned(),
            maps,
        }
    }

    /// `metadata` with this grouping's keys, as Save writes a plate's config
    /// (`bbs_3mf.cpp:8507-8530`): the mode, and the maps alongside it.
    pub(crate) fn apply(&self, metadata: &mut Vec<Metadata>) {
        metadata.retain(|item| item.key != MODE && item.key != MAPS);
        metadata.push(Metadata {
            key: MODE.to_owned(),
            value: self.mode.clone(),
        });
        if let Some(maps) = &self.maps {
            let value = maps.iter().map(i32::to_string).collect::<Vec<_>>();
            metadata.push(Metadata {
                key: MAPS.to_owned(),
                value: value.join(" "),
            });
        }
    }
}

/// What the dialog opens on: the plate's own grouping and the filaments it uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlateFilamentGrouping {
    pub grouping: PlateGrouping,
    /// `get_extruders(true)`: the 1-based filaments the plate uses.
    pub used: Vec<i32>,
}

impl PlaterSession {
    /// The dialog's inputs for the 0-based `plate` (`Plater.cpp:23279-23296`).
    pub fn plate_filament_grouping(
        &self,
        plate: usize,
    ) -> Result<PlateFilamentGrouping, SliceError> {
        let grouping = self.plate_grouping(plate)?;
        // The filaments the slice uses: an imported project slices from the config it was loaded
        // with (`ProjectInput::ImportedThreeMf`), not the presets selected for the session.
        let source = self
            .imported_model()
            .map_or(&self.project, |(model, _)| model);
        let config = DynamicPrintConfig::new(source.settings())?;
        let zones = self.plates.imex_zones(&self.project, &config);
        let used = self
            .plates
            .plate_extruders(plate, (&self.project, &config, &zones), true)?;
        Ok(PlateFilamentGrouping { grouping, used })
    }

    /// The dialog's OK (`Plater.cpp:23308-23317`): a changed mode replaces the plate's, and clears
    /// its maps (`set_filament_map_mode`, `PartPlate.cpp:5790-5803`); Manual stores `maps`. Returns
    /// whether the grouping changed, which invalidates the plate's slice (`need_invalidate`).
    pub fn set_plate_filament_grouping(
        &mut self,
        plate: usize,
        mode: &str,
        maps: Option<Vec<i32>>,
    ) -> Result<bool, SliceError> {
        if !MODES.contains(&mode) {
            return Err(SliceError::InvalidInput(format!(
                "{mode:?} is not a filament map mode"
            )));
        }
        let old = self.plate_grouping(plate)?;
        let mut grouping = old.clone();
        if mode != old.mode {
            grouping = PlateGrouping {
                mode: mode.to_owned(),
                maps: None,
            };
        }
        if mode == MANUAL {
            grouping.maps = Some(maps.ok_or_else(|| {
                SliceError::InvalidInput("a Manual grouping needs its maps".to_owned())
            })?);
        }
        // A plate whose grouping is as loaded keeps writing its source keys.
        let changed = grouping != old;
        if changed {
            self.plates.plates[plate].grouping = Some(grouping);
        }
        Ok(changed)
    }

    /// The plate's own grouping: the dialog's, else its source plate's keys.
    fn plate_grouping(&self, plate: usize) -> Result<PlateGrouping, SliceError> {
        let item = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?;
        if let Some(grouping) = &item.grouping {
            return Ok(grouping.clone());
        }
        let metadata = item
            .source
            .and_then(|source| self.project.documents().model_settings.plates.get(source))
            .map_or(&[][..], |settings| &settings.metadata);
        Ok(PlateGrouping::from_metadata(metadata))
    }
}
