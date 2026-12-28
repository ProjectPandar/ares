use std::collections::BTreeMap;

use serde_json::Value;

use crate::SliceError;

use super::super::SliceOptions;
use super::helpers::{invalid_float_value_message, invalid_value_message, serialize_numbers};

impl SliceOptions {
    pub fn validate_skirt_and_bridge_flow_options(
        &self,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        let skirt_height = self.scalar_i64_or_default("skirt_height")?;
        let mut errors = self.validate_bridge_flow_options()?;

        if skirt_height < 0 {
            errors.insert(
                "skirt_height".to_owned(),
                invalid_value_message(skirt_height),
            );
        }

        Ok(errors)
    }

    pub(crate) fn validate_bridge_flow_options(
        &self,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        let mut errors = BTreeMap::new();
        let bridge_flow = self.scalar_f64_or_default("bridge_flow")?;
        let internal_bridge_flow = self.scalar_f64_or_default("internal_bridge_flow")?;
        // `PrintConfig.cpp:10426-10434`: both keys share the invalid-values map.
        if bridge_flow <= 0.0 {
            errors.insert(
                "bridge_flow".to_owned(),
                invalid_float_value_message(bridge_flow),
            );
        }
        if internal_bridge_flow <= 0.0 {
            errors.insert(
                "internal_bridge_flow".to_owned(),
                invalid_float_value_message(internal_bridge_flow),
            );
        }

        Ok(errors)
    }

    pub fn validate_filament_flow_ratio_options(
        &self,
    ) -> Result<BTreeMap<String, String>, SliceError> {
        let mut errors = BTreeMap::new();
        let filament_flow_ratio = match self.values.get("filament_flow_ratio") {
            Some(Value::Array(values)) if values.is_empty() => Vec::new(),
            _ => self.numeric_vector_or_default("filament_flow_ratio")?,
        };

        if filament_flow_ratio.iter().any(|value| *value <= 0.0) {
            errors.insert(
                "filament_flow_ratio".to_owned(),
                invalid_value_message(serialize_numbers(&filament_flow_ratio)),
            );
        }

        Ok(errors)
    }
}
