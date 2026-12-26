use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    BedExcludeVolumeMode, SliceError,
    options::bed_exclusion::{collision_volumes_configured, is_valid_bed_exclude_volumes_string},
};

use super::super::SliceOptions;

const INVALID_SHARED_MESSAGE: &str = "Invalid collision volume definition.";
const INVALID_PER_EXTRUDER_MESSAGE: &str = "Invalid per-extruder collision volume definition.";
const MISSING_OFFSET_MESSAGE: &str = "A nozzle offset is required for every extruder when toolhead-relative collision volumes are enabled.";

impl SliceOptions {
    /// `PrintConfig.cpp:12445-12462`: validate shared/per-extruder collision
    /// volume definitions and `ToolheadOffset` extruder-offset coverage.
    pub(crate) fn validate_bed_exclude_volumes_options(
        &self,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        let mut errors = BTreeMap::new();
        let mode = match self.string_or_default("bed_exclude_volume_mode")?.as_str() {
            "toolhead_offset" => BedExcludeVolumeMode::ToolheadOffset,
            "per_extruder" => BedExcludeVolumeMode::PerExtruder,
            _ => BedExcludeVolumeMode::Shared,
        };
        let shared = self.string_or_default("bed_exclude_volumes")?;
        let per_extruder = string_vector(self.values.get("extruder_bed_exclude_volumes"));
        let printable_height = self.scalar_f64_or_default("printable_height")?;
        let enabled = collision_volumes_configured(&shared, mode, &per_extruder);

        if mode != BedExcludeVolumeMode::PerExtruder
            && !shared.is_empty()
            && !is_valid_bed_exclude_volumes_string(&shared, printable_height)
        {
            errors.insert(
                "bed_exclude_volumes".to_owned(),
                INVALID_SHARED_MESSAGE.to_owned(),
            );
        }
        if enabled && mode == BedExcludeVolumeMode::ToolheadOffset {
            let nozzles = self.numeric_vector_or_default("nozzle_diameter")?.len();
            let offsets = point_vector_len(self.values.get("extruder_offset"));
            if offsets < nozzles {
                errors.insert(
                    "extruder_offset".to_owned(),
                    MISSING_OFFSET_MESSAGE.to_owned(),
                );
            }
        }
        if enabled
            && mode == BedExcludeVolumeMode::PerExtruder
            && per_extruder
                .iter()
                .any(|entry| !is_valid_bed_exclude_volumes_string(entry, printable_height))
        {
            errors.insert(
                "extruder_bed_exclude_volumes".to_owned(),
                INVALID_PER_EXTRUDER_MESSAGE.to_owned(),
            );
        }
        Ok(errors)
    }
}

fn string_vector(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().unwrap_or_default().to_owned())
            .collect(),
        Some(Value::String(text)) => vec![text.clone()],
        _ => vec![String::new()],
    }
}

fn point_vector_len(value: Option<&Value>) -> usize {
    match value {
        Some(Value::Array(items)) => items.len(),
        Some(Value::String(text)) => {
            if text.trim().is_empty() {
                0
            } else {
                text.split(',').count()
            }
        }
        // `PrintConfig.cpp` default `extruder_offset` is `{Vec2d(0, 0)}` (length 1).
        _ => 1,
    }
}
