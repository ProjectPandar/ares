use std::collections::BTreeMap;

use crate::{
    OrcaFloat, OrcaInt, SliceError,
    options::{
        ObjectOptionOverrides, deserialize_object_model_field, deserialize_region_model_field,
    },
};

use super::LayerConfigRange;

pub(crate) const EPSILON: f64 = 1e-4;

/// Which end of a height range the user edits (`EditorType::etMinZ`/`etMaxZ`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerRangeBoundSide {
    Min,
    Max,
}

/// `GUI_ObjectLayers.cpp:110-158` / `ObjectList::edit_layer_range`: the bounds rule shared by
/// the web editor and core. Returns the new bounds, or `None` when the value is refused.
pub fn edit_layer_range_bound(
    range: (f64, f64),
    side: LayerRangeBoundSide,
    value: f64,
) -> Option<(f64, f64)> {
    if !value.is_finite() {
        return None;
    }
    match side {
        LayerRangeBoundSide::Min => {
            if (value - range.0).abs() < EPSILON {
                return None;
            }
            let max = if value < range.1 {
                range.1
            } else {
                value + 0.5
            };
            Some((value, max))
        }
        LayerRangeBoundSide::Max => {
            if (value - range.1).abs() < EPSILON || range.0 > value {
                return None;
            }
            Some((range.0, value))
        }
    }
}

/// `LayerRangeEditor::get_value` (GUI_ObjectLayers.cpp:454-475): decimal comma is
/// replaced, `.` is zero, non-numeric or negative input is invalid.
pub fn parse_layer_range_bound(text: &str) -> Result<f64, &'static str> {
    let normalized = text.replacen(',', ".", 1);
    if normalized == "." {
        return Ok(0.0);
    }
    let value: f64 = normalized
        .trim_start()
        .parse()
        .map_err(|_| "Invalid numeric.")?;
    if value < 0.0 {
        return Err("Invalid numeric.");
    }
    Ok(value)
}

impl LayerConfigRange {
    pub(crate) fn default_with_bounds(min_z: f64, max_z: f64, layer_height: f64) -> Self {
        let mut range = Self::empty(min_z, max_z);
        range.layer_height = Some(OrcaFloat(layer_height));
        range.region_overrides.extruder = Some(OrcaInt(0));
        range
    }

    pub(crate) fn empty(min_z: f64, max_z: f64) -> Self {
        Self {
            min_z,
            max_z,
            layer_height: None,
            region_overrides: Default::default(),
            other_options: BTreeMap::new(),
        }
    }

    pub(crate) fn set_bounds(&mut self, min_z: f64, max_z: f64) {
        self.min_z = min_z;
        self.max_z = max_z;
    }

    pub(crate) fn layer_height_value(&self) -> Option<f64> {
        self.layer_height.map(|value| value.0)
    }

    pub(crate) fn extruder(&self) -> i32 {
        self.region_overrides
            .extruder
            .map_or(0, |extruder| extruder.0)
    }

    pub(crate) fn set_layer_height_value(&mut self, layer_height: Option<f64>) {
        self.layer_height = layer_height.map(OrcaFloat);
    }

    /// `DynamicConfig::set_key_value` for one range option: `layer_height` or a
    /// `PrintRegionConfig` field (TabPrintModel::on_value_change, Tab.cpp:4031-4033).
    pub(crate) fn set_option(&mut self, key: &str, value: &str) -> Result<(), SliceError> {
        if key == "layer_height" {
            let mut object = ObjectOptionOverrides::default();
            let mut region = Default::default();
            deserialize_object_model_field(
                key.to_owned(),
                value.to_owned(),
                &mut object,
                &mut region,
                None,
            )?;
            self.layer_height = object.layer_height;
            return Ok(());
        }
        self.other_options.remove(key);
        let unassigned = deserialize_region_model_field(
            key.to_owned(),
            value.to_owned(),
            &mut self.region_overrides,
            None,
        )?;
        match unassigned {
            Some((target, value)) => {
                self.other_options.insert(target, value);
            }
            None => {
                self.other_options.remove(key);
            }
        }
        Ok(())
    }

    /// `DynamicConfig::erase` for one range option.
    pub(crate) fn erase_option(&mut self, key: &str) {
        if key == "layer_height" {
            self.layer_height = None;
        } else if !self.region_overrides.erase_known_field(key) {
            self.other_options.remove(key);
        }
    }

    /// `DynamicConfig::keys()` values as serialized tokens, for the wasm layout.
    pub fn option_tokens(&self) -> Result<BTreeMap<String, String>, SliceError> {
        self.options()
            .map_err(|error| SliceError::InvalidInput(error.to_string()))
    }
}

impl LayerConfigRange {
    pub(crate) fn clear_all_options(&mut self) {
        self.layer_height = None;
        self.region_overrides = Default::default();
        self.other_options.clear();
    }
}
