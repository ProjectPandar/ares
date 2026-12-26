use std::collections::BTreeMap;

use crate::SliceError;
use crate::options::SliceOptions;
use crate::project::raw_settings::ProjectSettingsRaw;

use super::{collect_range_errors, loaded_config_error, merge_first, mixed_components};

impl ProjectSettingsRaw {
    /// `PrintConfig.cpp:10519-10559` over the merged project config. The raw
    /// view is already post-`handle_legacy` (`load.rs` normalizes it before
    /// this runs), so the range loop reads `RawConfigValue` elements
    /// directly — the same values upstream `Slic3r::validate` sees on the
    /// post-normalize config.
    pub(crate) fn loaded_range_options(
        &self,
        validate_loaded_config: bool,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        // `OrcaSlicer.cpp:4226`: `normalize_fdm` runs after CLI overrides are
        // merged and before the loaded `validate(true)` at `:4277`, spreading
        // legacy `extruder` into the six `*_filament_id` keys read below.
        let mut normalized_raw = self.clone();
        crate::options::project_fdm_normalization::normalize_fdm(&mut normalized_raw);
        let normalized = SliceOptions::deserialize_loaded(normalized_raw.clone().into_object())
            .map_err(|error| {
                SliceError::InvalidInput(format!("invalid project settings: {error}"))
            })?;
        let mut errors = BTreeMap::new();
        // `PrintConfig.cpp:12419-12476`: basic numeric and shell domains.
        merge_first(&mut errors, normalized.validate_basic_fdm_options()?);
        // `PrintConfig.cpp:12445-12462`: collision volume definitions & offsets.
        merge_first(
            &mut errors,
            normalized.validate_bed_exclude_volumes_options()?,
        );
        // `PrintConfig.cpp:3904-3920`: known flavor tokens must also be allowed.
        merge_first(&mut errors, normalized.validate_gcode_flavor_option()?);
        merge_first(&mut errors, normalized.validate_infill_pattern_options()?);
        // `PrintConfig.cpp:10426-10434` belongs to validate(), not process().
        // Pure processing retains the existing Flow preflight error boundary.
        if validate_loaded_config {
            merge_first(
                &mut errors,
                normalized.validate_skirt_and_bridge_flow_options()?,
            );
            // `PrintConfig.cpp:10436-10447`: strict-positive clearance values.
            merge_first(
                &mut errors,
                normalized.validate_extruder_clearance_options()?,
            );
            // `PrintConfig.cpp:10449-10454`: reject any nonpositive flow ratio.
            merge_first(
                &mut errors,
                normalized.validate_filament_flow_ratio_options()?,
            );
            // `PrintConfig.cpp:12554-12581`: spiral-vase loaded companion rules.
            merge_first(&mut errors, normalized.validate_spiral_vase_cli_options()?);
        }
        // `PrintConfig.cpp:12584-12616`: line-width nozzle bound (bridge uses
        // `min_nozzle_diameter`; the rest `5*max`), carried via `SliceOptions`.
        merge_first(&mut errors, normalized.validate_extrusion_width_options()?);
        // `PrintConfig.cpp:12618-12662`: the generic range loop runs last and
        // only inserts keys without an earlier semantic diagnostic.
        collect_range_errors(normalized_raw.as_map(), &mut errors)?;
        Ok(errors)
    }
}

impl crate::ProjectSettings {
    /// `Slic3r::validate` over the merged loaded config: O2 (typed fields)
    /// plus O3 (the raw flat map `raw`) into one key-sorted map, serialized
    /// as the CLI's `key: text` lines.
    pub(crate) fn validate_loaded_config(
        &self,
        raw: &ProjectSettingsRaw,
        validate_loaded_config: bool,
    ) -> Result<(), SliceError> {
        loaded_config_error(self.loaded_config_errors(raw, validate_loaded_config)?)
    }

    /// The `Slic3r::validate` error map: key to message.
    pub(crate) fn loaded_config_errors(
        &self,
        raw: &ProjectSettingsRaw,
        validate_loaded_config: bool,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        let mut errors = raw.loaded_range_options(validate_loaded_config)?;
        // O2 (firmware/wipe) writes the same std::map (PrintConfig.cpp:10391).
        merge_first(&mut errors, self.validate_loaded_retraction_map()?);
        merge_first(&mut errors, mixed_components::validation_errors(raw));
        Ok(errors)
    }
}
