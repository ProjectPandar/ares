//! `GLGizmoBrimEars::get_brim_default_radius` (`:1167-1175`).

use crate::plater::PlaterSession;
use crate::{ConfigOverrides, ProjectSettings};
use crate::{FloatOrPercent, OptionValueKind};

const SCALING: f32 = 8.0;
const MIN: f32 = 0.1;
const MAX: f32 = 100.0;

fn float_or_percent_override(token: &str) -> Option<FloatOrPercent> {
    let json = crate::decode_config_value(OptionValueKind::FloatOrPercent, token).ok()?;
    let value: serde_json::Value = serde_json::from_str(&json).ok()?;
    let number = value.get("value")?.as_f64()?;
    if !number.is_finite() {
        return None;
    }
    if value.get("percent").and_then(serde_json::Value::as_bool) == Some(true) {
        Some(FloatOrPercent::Percent(crate::Percent(number)))
    } else {
        Some(FloatOrPercent::Float(number))
    }
}

fn setting_override(overrides: &ConfigOverrides, key: &str) -> Option<String> {
    overrides
        .tokens(key)
        .and_then(|tokens| (tokens.len() == 1).then(|| tokens[0].clone()))
}

fn first_nozzle(settings: &ProjectSettings, overrides: &ConfigOverrides) -> f64 {
    if let Some(value) = setting_override(overrides, "nozzle_diameter")
        .and_then(|token| crate::decode_config_value(OptionValueKind::Floats, &token).ok())
        .and_then(|json| serde_json::from_str::<Vec<serde_json::Value>>(&json).ok())
        .and_then(|values| values.first().and_then(serde_json::Value::as_f64))
    {
        return value;
    }
    settings
        .project
        .print
        .nozzle_diameter
        .0
        .first()
        .map_or(0.4, |value| value.0)
}

fn initial_layer_width(settings: &ProjectSettings, overrides: &ConfigOverrides) -> FloatOrPercent {
    if let Some(value) = setting_override(overrides, "initial_layer_line_width")
        .and_then(|token| float_or_percent_override(&token))
    {
        return value;
    }
    settings.process.print.initial_layer_line_width
}

fn absolute(value: FloatOrPercent, nozzle: f64) -> f64 {
    match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(percent) => nozzle * percent.0 / 100.0,
    }
}

pub(super) fn default_radius(session: &PlaterSession) -> f32 {
    let settings = session.project().settings();
    let overrides = session.process_overrides();
    let nozzle = first_nozzle(settings, overrides);
    let width = initial_layer_width(settings, overrides);
    let raw = (absolute(width, nozzle) * f64::from(SCALING)) as f32;
    raw.clamp(MIN, MAX)
}
