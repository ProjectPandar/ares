//! The Flushing volumes dialog (`WipingDialog`, `slic3r/GUI/WipeTowerDialog.cpp`). See
//! `docs/architecture/web-flushing-volumes-dialog.md`.

use serde::Serialize;

use super::{FilamentSlots, PlaterSession, SlotEdit};
use crate::{ConfigOverrides, ProfileRequest, SliceError};

/// `g_max_flush_multiplier` (`WipeTowerDialog.cpp:236-237`).
const MAX_FLUSH_MULTIPLIER: f64 = 3.0;

/// The dialog's table data (`BuildTableObjStr`, `WipeTowerDialog.cpp:335-401`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlushingVolumes {
    /// The physical slots' primary colours, in table order.
    pub colours: Vec<String>,
    /// One table per nozzle (`nozzle_diameter`).
    pub nozzles: Vec<FlushNozzle>,
    /// `is_flush_config_modified` (`WipeTowerDialog.cpp:239-271`), the button's warning.
    pub modified: bool,
    /// The stored flush keys, which `export_selections` writes (`PresetBundle.cpp:4279-4292`).
    pub stored: FlushData,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlushNozzle {
    /// The stored p x p volumes over the physical slots, before the multiplier.
    pub matrix: Vec<f64>,
    /// `CalcFlushingVolumes`, the "Re-calculate" values.
    pub defaults: Vec<f64>,
    pub multiplier: f64,
    pub min_volume: i32,
    pub max_volume: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FlushData {
    pub flush_volumes_matrix: Vec<f64>,
    pub flush_volumes_vector: Vec<f64>,
    pub flush_multiplier: Vec<f64>,
}

/// The dialog's OK (`storeData`, `WipeTowerDialog.cpp:568-593`): a p x p matrix and a multiplier
/// per nozzle.
#[derive(Clone, Debug)]
pub(crate) struct FlushEdit {
    pub(crate) matrices: Vec<Vec<f64>>,
    pub(crate) multipliers: Vec<f64>,
}

impl FlushEdit {
    /// Accepts only what the dialog can send: a matrix per multiplier over the `physical` slots,
    /// finite volumes, and multipliers in [0, 3].
    fn new(
        matrices: Vec<Vec<f64>>,
        multipliers: Vec<f64>,
        physical: usize,
    ) -> Result<Self, SliceError> {
        let valid = !multipliers.is_empty()
            && matrices.len() == multipliers.len()
            && matrices.iter().all(|matrix| {
                matrix.len() == physical * physical && matrix.iter().all(|value| value.is_finite())
            })
            && multipliers
                .iter()
                .all(|value| (0.0..=MAX_FLUSH_MULTIPLIER).contains(value));
        if !valid {
            return Err(SliceError::InvalidInput(
                "The flushing volumes are invalid".into(),
            ));
        }
        Ok(Self {
            matrices,
            multipliers,
        })
    }
}

impl PlaterSession {
    /// The dialog's data in the session's own settings, as Save Project composes them.
    pub fn flushing_volumes(
        &self,
        overrides: &ConfigOverrides,
    ) -> Result<FlushingVolumes, SliceError> {
        self.with_session_project(overrides, |project| Ok(project.flushing_volumes()))
    }

    /// The dialog's data in the selected presets' composition, as a plater slice composes them.
    pub fn flushing_volumes_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<FlushingVolumes, SliceError> {
        self.with_profile_project(request, |project| Ok(project.flushing_volumes()))
    }

    /// The dialog's OK: stores each nozzle's matrix and multiplier.
    pub(super) fn store_flushing_volumes(
        &mut self,
        matrices: Vec<Vec<f64>>,
        multipliers: Vec<f64>,
    ) -> Result<FilamentSlots, SliceError> {
        let physical = self
            .project
            .filament_slots()
            .iter()
            .filter(|slot| !slot.is_mixed)
            .count();
        let edit = FlushEdit::new(matrices, multipliers, physical)?;
        self.project.apply_flush_edit(&edit)?;
        self.slot_changes.push(SlotEdit::Flush(edit));
        Ok(self.filament_slots())
    }
}
