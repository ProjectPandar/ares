//! The Flushing volumes dialog (`WipingDialog`, `slic3r/GUI/WipeTowerDialog.cpp`). See
//! `docs/architecture/web-flushing-volumes-dialog.md`.

use serde::Serialize;

use super::{FilamentSlots, PlaterSession, SlotEdit};
use crate::project::Project;
use crate::project_slice::ProjectInput;
use crate::{
    ConfigOverrides, FilamentSlotState, Placement, ProfileRequest, ProfileSliceRequest, SliceError,
};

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
    /// The slots `export_selections` stores for the printer (`PresetBundle.cpp:4485-4560`).
    pub stored: FilamentSlotState,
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

impl PlaterSession {
    /// `auto_calc_flushing_volumes(-1, extruder_id)` (`Plater.cpp:7004-7134`) after a nozzle flow
    /// switch: rewrites the switched nozzle's block in project values.
    pub(super) fn recalculate_nozzle_flush(
        &mut self,
        nozzle: usize,
        volume_types: &[crate::NozzleVolumeType],
    ) {
        if let Some((matrix, volume_types)) =
            self.project.recalculate_nozzle_flush(nozzle, volume_types)
        {
            self.slot_changes.push(SlotEdit::NozzleFlush {
                matrix,
                volume_types,
            });
        }
    }

    /// A recalculation after a preset change, kept in order with the other slot edits. The slot is
    /// one of the selection's, which the session's own project may lack; there it recalculates
    /// nothing.
    pub(super) fn recalculate_flush(
        &mut self,
        slot: Option<i32>,
    ) -> Result<FilamentSlots, SliceError> {
        let slot = recalculated_slot(slot, usize::MAX)?;
        self.project.recalculate_flush(slot);
        self.slot_changes.push(SlotEdit::Recalculate(slot));
        Ok(self.filament_slots())
    }
}

/// The selection's flush keys after `auto_calc_flushing_volumes` (`Plater.cpp:6988-7026`), which
/// runs on the preset bundle whether or not a model is loaded: the 1-based `slots`' transitions,
/// or every slot's without a list.
pub fn recalculate_flushing_volumes<'a>(
    request: impl ProfileRequest<'a>,
    slots: Option<Vec<i32>>,
) -> Result<FlushData, SliceError> {
    let composition = request.composition();
    let request = ProfileSliceRequest {
        plate: None,
        placement: Placement::None,
        ..request.request()
    };
    let model = Project::from_stl_objects(request.filename, Vec::new());
    crate::profiles::with_edited_profile_source(
        ProjectInput::Model(&model, 1),
        (request, composition),
        &super::NO_EDITS,
        |source| {
            let mut project = crate::project_slice::load_profile_project(&source)?;
            let slots = recalculated_slots(slots, project.filament_slots().len())?;
            project.refresh_current_slot_settings()?;
            project.recalculate_flush_slots(&slots);
            let stored = project.stored_slots();
            Ok(FlushData {
                flush_volumes_matrix: stored.flush_volumes_matrix,
                flush_volumes_vector: stored.flush_volumes_vector,
                flush_multiplier: stored.flush_multiplier,
            })
        },
    )
}

fn recalculated_slot(slot: Option<i32>, count: usize) -> Result<Option<usize>, SliceError> {
    slot.map(|slot| match usize::try_from(slot) {
        Ok(slot @ 1..) if slot <= count => Ok(slot - 1),
        _ => Err(SliceError::InvalidInput(format!(
            "filament slot {slot} does not exist"
        ))),
    })
    .transpose()
}

fn recalculated_slots(slots: Option<Vec<i32>>, count: usize) -> Result<Vec<usize>, SliceError> {
    let Some(slots) = slots else {
        return Ok((0..count).collect());
    };
    slots
        .into_iter()
        .map(|slot| match usize::try_from(slot) {
            Ok(slot @ 1..) if slot <= count => Ok(slot - 1),
            _ => Err(SliceError::InvalidInput(format!(
                "filament slot {slot} does not exist"
            ))),
        })
        .collect()
}
