use serde_json::Value;

use super::{Nullable, SliceOptions, registry, vector_resize};
use super::{NullableInts, OrcaInt, OrcaInts};
use crate::{ProjectSettings, SliceError};

/// `get_effective_physical_extruder_map` (`PrintConfig.cpp`): an authored map is kept only
/// when it covers every logical nozzle; otherwise the physical map is the identity.
pub fn effective_physical_extruder_map(
    explicit: Option<&OrcaInts>,
    nozzle_count: usize,
) -> OrcaInts {
    if let Some(map) = explicit
        && nozzle_count > 0
        && map.0.len() == nozzle_count
    {
        return map.clone();
    }
    OrcaInts(
        (0..nozzle_count.max(1))
            .map(|tool| OrcaInt(tool as i32))
            .collect(),
    )
}

/// `has_multi_nozzle_extruder` (`PrintConfig.cpp:854-861`): any extruder with more than one
/// nozzle. The nullable wire stores nil as `INT_MAX`, which would otherwise pass `> 1`.
pub fn has_multi_nozzle_extruder(counts: &[i64]) -> bool {
    counts
        .iter()
        .any(|&count| count > 1 && count != i64::from(i32::MAX))
}

fn has_multi_nozzle_extruder_nullable(counts: &NullableInts) -> bool {
    counts
        .0
        .iter()
        .any(|count| matches!(count, Nullable::Value(OrcaInt(value)) if *value > 1))
}

pub fn has_multi_nozzle_extruder_config(settings: &ProjectSettings) -> bool {
    has_multi_nozzle_extruder_nullable(&settings.printer.remaining.extruder_max_nozzle_count)
}

impl SliceOptions {
    pub fn set_num_extruders(&mut self, num_extruders: usize) -> Result<(), SliceError> {
        self.extend_extruder_variant(num_extruders)?;

        for key in registry::extruder_option_keys() {
            if *key == "default_filament_profile" {
                continue;
            }
            let target_size = self.parameter_size(key, num_extruders)?;
            let default = vector_resize::default_array_member(key)?;
            match self.values.get_mut(*key) {
                Some(Value::Array(values)) => {
                    vector_resize::resize_array(values, target_size, default)
                }
                Some(_) => return Err(SliceError::InvalidInput(format!("{key} must be an array"))),
                None => {
                    self.values
                        .insert((*key).to_owned(), Value::Array(vec![default; target_size]));
                }
            }
        }

        Ok(())
    }
}
