//! Data-only port of PresetBundle::sync_ams_list.

mod device;
mod flush;
mod hub;
mod mapped;
mod mixed;
mod modes;
mod prepare;
mod presets;
mod project;
mod recalc;
mod types;

pub(crate) use project::HubAmsSync;
pub(in crate::profiles) use project::slot_state;

pub use hub::HubAmsDevice;
pub use types::{
    AmsNoticeCode, AmsSyncMode, AmsSyncProject, AmsSyncRequest, AmsSyncResult, AmsSyncState,
    AmsTray, AmsTrayMapping, AmsTrayNotice, AmsTrayRef, AutoCalculateFlush,
};

use crate::{SliceError, profiles::PresetCatalogHandle};
use mixed::MixedSlots;
use prepare::Prepared;
use presets::Presets;

impl PresetCatalogHandle {
    /// Decode a Hub printer response and sync its loaded trays against the caller's project.
    pub fn sync_hub_ams_list(
        &self,
        json: &[u8],
        project: AmsSyncProject,
    ) -> Result<AmsSyncResult, SliceError> {
        let device = HubAmsDevice::from_json(json)
            .map_err(|error| invalid(format!("invalid Hub printer JSON: {error}")))?;
        self.sync_device_ams_list(&device, project)
    }

    fn sync_device_ams_list(
        &self,
        device: &HubAmsDevice,
        project: AmsSyncProject,
    ) -> Result<AmsSyncResult, SliceError> {
        self.sync_ams_list(&AmsSyncRequest {
            printer: project.printer,
            process: project.process,
            installed_filaments: project.installed_filaments,
            state: project.state,
            trays: device.0.build_filament_ams_list(self.catalog())?,
            mode: project.mode,
            auto_calculate_flush: project.auto_calculate_flush,
        })
    }

    /// Synchronize the project palette with AMS trays without changing the catalog or request.
    /// The active printer and process must be loaded FFF presets. Invalid layouts return an error.
    pub fn sync_ams_list(&self, request: &AmsSyncRequest) -> Result<AmsSyncResult, SliceError> {
        let catalog = self.catalog();
        let layout = catalog.filament_slot_counts(&request.printer)?;
        if layout.1 == 0 {
            return Err(invalid("active printer must use FFF technology"));
        }
        let presets = Presets::load(catalog, request)?;
        let state = request.state.clone();
        let mut mode = request.mode.clone();
        let mut prepared = Prepared::new(
            &request.trays,
            &state.slots.filaments,
            mode.mapping_mut(),
            &presets,
        );
        let mut result = AmsSyncResult {
            state,
            sync_count: 0,
            flush_recalculation_slots: Vec::new(),
            mapping: None,
            notices: std::mem::take(&mut prepared.notices),
            same_tray_slot_groups: Vec::new(),
            extruder_tray_keys: extruder_tray_keys(request, layout.0),
            system_filaments_to_install: Default::default(),
        };
        if !prepared.slots.is_empty() {
            let before = result.state.clone();
            apply(&mut result, &mut prepared, &mode, &presets, layout)?;
            result.flush_recalculation_slots =
                recalc::recalculate_after_sync(request, &presets, &before, &result.state);
        }
        result.mapping = mode.into_mapping();
        Ok(result)
    }
}

fn apply(
    result: &mut AmsSyncResult,
    prepared: &mut Prepared<'_>,
    mode: &AmsSyncMode,
    presets: &Presets<'_>,
    layout: (usize, usize),
) -> Result<(), SliceError> {
    let state = &mut result.state;
    let mixed = MixedSlots::strip(state);
    let mut multi = match mode {
        AmsSyncMode::Overwrite => modes::overwrite(state, prepared, presets)?,
        AmsSyncMode::Mapped {
            mapping,
            append_unmapped,
        } => {
            result.same_tray_slot_groups = mapped::same_tray_groups(mapping);
            mapped::apply(
                &mut state.slots,
                prepared,
                mapping,
                *append_unmapped,
                presets,
            )?
        }
        AmsSyncMode::ColourOnly { mapping } => {
            modes::colour_only(&mut state.slots, prepared, mapping.as_ref())
        }
    };
    if let Some(mixed) = mixed {
        mixed.append(state, &mut multi);
    }
    flush::finalize(&mut state.slots, layout, presets, multi)?;
    result.sync_count = state.slots.filaments.len();
    if !matches!(mode, AmsSyncMode::ColourOnly { .. }) {
        result.system_filaments_to_install = state
            .slots
            .filaments
            .iter()
            .filter_map(|name| presets.system_name(name))
            .map(str::to_owned)
            .collect();
    }
    Ok(())
}

fn extruder_tray_keys(request: &AmsSyncRequest, nozzles: usize) -> Vec<Vec<i32>> {
    if nozzles == 1 {
        return Vec::new();
    }
    let mut grouped = vec![Vec::new(); nozzles];
    for &key in request.trays.keys() {
        grouped[usize::from(key & 0x10000 != 0)].push(key);
    }
    grouped
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

fn missing(field: &str, index: usize) -> SliceError {
    invalid(format!("missing {field} at index {index} in AMS sync"))
}
