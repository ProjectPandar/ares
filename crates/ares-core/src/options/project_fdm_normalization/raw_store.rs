use super::{FdmStore, FeatureFilamentSelector};
use crate::OptionValueKind as Kind;
use crate::options::{format_number, json_deserialize};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

/// Raw document map behind the store trait, mirroring upstream presence
/// semantics: absent selectors count as default, resolution is present-only,
/// and the legacy extruder is taken out of the map.
pub(super) struct RawStore<'a> {
    raw: &'a mut ProjectSettingsRaw,
}

impl<'a> RawStore<'a> {
    pub(super) fn new(raw: &'a mut ProjectSettingsRaw) -> Self {
        Self { raw }
    }
}

fn int_token(value: &RawConfigValue) -> Option<i32> {
    let token = value.token()?;
    let token = json_deserialize::scalar_token(Kind::Int, &token).ok()?;
    token.parse::<i32>().ok()
}

fn float_token(value: &RawConfigValue) -> Option<f64> {
    let token = value.token()?;
    let token = json_deserialize::scalar_token(Kind::Float, &token).ok()?;
    token.parse::<f64>().ok()
}

fn bool_token(value: &RawConfigValue) -> bool {
    // ConfigOptionBool::deserialize (Config.hpp:1927–1948) reads the first
    // comma segment trimmed; tokens the bool rule rejects stay false.
    value.token().is_some_and(|token| {
        json_deserialize::scalar_token(Kind::Bool, &token).is_ok_and(|token| token == "1")
    })
}

fn selector_key(selector: FeatureFilamentSelector) -> &'static str {
    match selector {
        FeatureFilamentSelector::SparseInfill => "sparse_infill_filament_id",
        FeatureFilamentSelector::OuterWall => "outer_wall_filament_id",
        FeatureFilamentSelector::InnerWall => "inner_wall_filament_id",
        FeatureFilamentSelector::InternalSolid => "internal_solid_filament_id",
        FeatureFilamentSelector::TopSurface => "top_surface_filament_id",
        FeatureFilamentSelector::BottomSurface => "bottom_surface_filament_id",
    }
}

fn clear_retract_list(raw: &mut ProjectSettingsRaw, key: &str) {
    // An absent key takes the synchronized single-value default (one
    // `false`); a present key, even an empty one, keeps its length.
    let count = raw.get(key).map_or(1, RawConfigValue::len);
    raw.insert(
        key.to_owned(),
        RawConfigValue::List(vec![RawConfigValue::Flag(false); count]),
    );
}

impl FdmStore for RawStore<'_> {
    fn take_legacy_extruder(&mut self) -> Option<i32> {
        let value = self.raw.get("extruder").cloned();
        self.raw.remove("extruder");
        value.and_then(|value| int_token(&value))
    }

    fn selector_is_default(&self, selector: FeatureFilamentSelector) -> bool {
        match self.raw.get(selector_key(selector)) {
            None => true,
            Some(value) => int_token(value).unwrap_or(0) == 0,
        }
    }

    fn set_selector(&mut self, selector: FeatureFilamentSelector, extruder: i32) {
        self.raw.insert(
            selector_key(selector).to_owned(),
            RawConfigValue::Text(extruder.to_string()),
        );
    }

    fn spiral_mode(&self) -> bool {
        self.raw.get("spiral_mode").is_some_and(bool_token)
    }

    fn clear_retract_when_changing_layer(&mut self) {
        clear_retract_list(self.raw, "retract_when_changing_layer");
    }

    fn clear_filament_retract_when_changing_layer(&mut self) {
        clear_retract_list(self.raw, "filament_retract_when_changing_layer");
    }

    fn set_wall_loops(&mut self, loops: i32) {
        self.raw.insert(
            "wall_loops".to_owned(),
            RawConfigValue::Text(loops.to_string()),
        );
    }

    fn set_alternate_extra_wall(&mut self, value: bool) {
        self.raw.insert(
            "alternate_extra_wall".to_owned(),
            RawConfigValue::Text(if value { "1" } else { "0" }.to_owned()),
        );
    }

    fn set_top_shell_layers(&mut self, layers: i32) {
        self.raw.insert(
            "top_shell_layers".to_owned(),
            RawConfigValue::Text(layers.to_string()),
        );
    }

    fn set_sparse_infill_density(&mut self, percent: f64) {
        self.raw.insert(
            "sparse_infill_density".to_owned(),
            RawConfigValue::Text(format!("{}%", format_number(percent))),
        );
    }

    fn resolution(&self) -> Option<f64> {
        self.raw.get("resolution").and_then(float_token)
    }

    fn set_resolution(&mut self, value: f64) {
        self.raw.insert(
            "resolution".to_owned(),
            RawConfigValue::Text(format_number(value)),
        );
    }

    fn enable_prime_tower(&self) -> bool {
        self.raw.get("enable_prime_tower").is_some_and(bool_token)
    }

    fn set_enable_prime_tower(&mut self, value: bool) {
        self.raw.insert(
            "enable_prime_tower".to_owned(),
            RawConfigValue::Text(if value { "1" } else { "0" }.to_owned()),
        );
    }

    fn independent_support_layer_height(&self) -> bool {
        self.raw
            .get("independent_support_layer_height")
            .is_some_and(bool_token)
    }

    fn set_independent_support_layer_height(&mut self, value: bool) {
        self.raw.insert(
            "independent_support_layer_height".to_owned(),
            RawConfigValue::Text(if value { "1" } else { "0" }.to_owned()),
        );
    }

    fn timelapse_is_smooth(&self) -> bool {
        self.raw
            .get("timelapse_type")
            .and_then(RawConfigValue::token)
            .is_some_and(|token| matches!(token.trim(), "1" | "smooth"))
    }

    fn wrapping_detection_enabled(&self) -> bool {
        self.raw
            .get("enable_wrapping_detection")
            .is_some_and(bool_token)
    }

    fn print_sequence_is_by_object(&self) -> bool {
        self.raw
            .get("print_sequence")
            .and_then(RawConfigValue::token)
            .is_some_and(|token| token.trim() == "by object")
    }

    fn has_mixed_filament(&self) -> bool {
        match self.raw.get("filament_is_mixed") {
            None => false,
            Some(value) => {
                (0..value.len()).any(|index| value.element(index).is_some_and(bool_token))
            }
        }
    }
}
