//! Old side of CLI preparation (`OrcaSlicer.cpp:1824–1836,3415–3441,3851`).
//! Upstream: 345efec64c7b95a05ce5cf96df0dde66a158835c.
use serde::Deserialize;

use crate::options::nozzle_types;
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{ConfigOverrides, NozzleVolumeType, OrcaFloat, ProjectSettings, SliceError};

#[derive(Clone, Debug)]
pub(crate) struct PreparationContext {
    pub(super) current_nozzle_count: usize,
    pub(super) new_nozzle_count: Option<usize>,
    pub(super) colour_override: bool,
    pub(super) current_volume_types: Vec<NozzleVolumeType>,
    pub(crate) sparse_filament_slots: bool,
    pub(super) filament_count: Option<usize>,
    pub(super) loaded_support: Option<Vec<crate::OrcaBool>>,
    /// The plater's GUI edit route: a flow-type change recalculates only the switched nozzles
    /// (`Tab.cpp:2604-2609`), not the CLI's full rebuild (`OrcaSlicer.cpp:3919`).
    pub(super) plater_flow_calc: bool,
}

#[derive(Deserialize)]
struct LoadedNozzles {
    nozzle_diameter: Option<Vec<OrcaFloat>>,
}

impl LoadedNozzles {
    fn read(raw: &ProjectSettingsRaw) -> Result<Self, SliceError> {
        let mut nozzle_raw = ProjectSettingsRaw::default();
        if let Some(value) = raw.get("nozzle_diameter") {
            nozzle_raw.insert("nozzle_diameter".to_owned(), value.clone());
        }
        nozzle_raw.normalize_option_scalars().map_err(|error| {
            SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
        })?;
        nozzle_raw.handle_legacy();
        Self::deserialize(nozzle_raw.into_object()).map_err(|error| {
            SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
        })
    }
}

impl PreparationContext {
    pub(crate) fn capture(
        raw: &ProjectSettingsRaw,
        overrides: &ConfigOverrides,
        bbl_family_3mf: bool,
    ) -> Result<Self, SliceError> {
        if !bbl_family_3mf {
            return Ok(Self::without_saved_project(overrides));
        }
        let loaded = LoadedNozzles::read(raw)?;
        let count = loaded.nozzle_diameter.map_or(1, |values| values.len());
        let types = nozzle_types::current_volume_types(raw, count)?;
        let mut context = Self::new(count, types, overrides);
        context.loaded_support = super::preparation::loaded_support(raw);
        Ok(context)
    }

    /// Old-side context for inputs without a saved project: Native starts
    /// `current_extruder_count` at 1 and leaves the volume types empty
    /// (`OrcaSlicer.cpp:1544,3439-3441`).
    pub(crate) fn without_saved_project(overrides: &ConfigOverrides) -> Self {
        Self::new(1, Vec::new(), overrides)
    }

    /// Sets the project's logical filament count (`OrcaSlicer.cpp:1893,2528-2529`).
    pub(crate) fn bind_filament_count(&mut self, count: usize) {
        self.filament_count = Some(count);
    }

    /// Captures the pre-CLI-extra nozzle count (`OrcaSlicer.cpp:3337`) from
    /// the merged loaded config before `m_extra_config` applies (`:4168`).
    pub(crate) fn bind_loaded_nozzle_count(
        &mut self,
        raw: &ProjectSettingsRaw,
    ) -> Result<(), SliceError> {
        let loaded = LoadedNozzles::read(raw)?;
        self.new_nozzle_count = Some(loaded.nozzle_diameter.map_or(1, |values| values.len()));
        Ok(())
    }

    pub(crate) fn extruder_count(&self, settings: &ProjectSettings) -> usize {
        self.new_nozzle_count
            .unwrap_or(settings.project.print.nozzle_diameter.0.len())
    }

    /// Re-reads the project's current nozzle types after GUI slot edits were replayed onto it.
    pub(crate) fn refresh_current(
        &mut self,
        raw: &ProjectSettingsRaw,
        nozzle_count: usize,
    ) -> Result<(), SliceError> {
        self.current_nozzle_count = nozzle_count;
        self.current_volume_types = nozzle_types::current_volume_types(raw, nozzle_count)?;
        Ok(())
    }

    pub(crate) fn palette_changed(&mut self) {
        self.colour_override = true;
    }

    pub(crate) fn mark_plater_flow_calc(&mut self) {
        self.plater_flow_calc = true;
    }

    pub(crate) fn for_overrides(mut self, overrides: &ConfigOverrides) -> Self {
        self.colour_override = overrides.contains_key("filament_colour");
        self
    }

    pub(crate) fn current(
        settings: &ProjectSettings,
        raw: &ProjectSettingsRaw,
    ) -> Result<Self, SliceError> {
        let count = settings.project.print.nozzle_diameter.0.len();
        let types = nozzle_types::current_volume_types(raw, count)
            .unwrap_or_else(|_| vec![NozzleVolumeType::Standard; count]);
        let mut context = Self::new(count, types, &ConfigOverrides::default());
        context.loaded_support = super::preparation::loaded_support(raw);
        Ok(context)
    }

    fn new(count: usize, mut types: Vec<NozzleVolumeType>, overrides: &ConfigOverrides) -> Self {
        if types.is_empty() {
            types.resize(count, NozzleVolumeType::Standard);
        }
        Self {
            current_nozzle_count: count,
            new_nozzle_count: None,
            colour_override: overrides.contains_key("filament_colour"),
            current_volume_types: types,
            sparse_filament_slots: false,
            filament_count: None,
            loaded_support: None,
            plater_flow_calc: false,
        }
    }
}
