//! `FloatOrPercent` placeholder resolution (`PlaceholderParser.cpp:1170-1325`)
//! and the extrusion-width fallback graph (`Flow.cpp:27-116`).

use super::{Config, Value};
use crate::options::registry::{OptionValueKind as Kind, option_definition, option_ratio_over};

const UNRESOLVED: &str =
    "FloatOrPercent variable failed to resolve the \"ratio_over\" dependencies";

pub(crate) enum ResolveError {
    Placeholder(&'static str),
    Other(String),
}

impl ResolveError {
    fn unresolved() -> Self {
        Self::Placeholder(UNRESOLVED)
    }
}

/// `scalar_variable_to_expr` (`PlaceholderParser.cpp:1196-1228`).
pub(crate) fn resolve_scalar_variable(
    config: &Config,
    name: &str,
    raw: &Value,
    filament: usize,
) -> Result<Value, ResolveError> {
    let (value, percent) = float_or_percent(raw).ok_or_else(ResolveError::unresolved)?;
    let width = if name.ends_with("line_width") {
        flow_extrusion_width(config, name, filament)?
    } else if percent {
        scalar_percent_ratio(config, name, value, filament)?
    } else {
        value
    };
    Ok(Value::Number(width))
}

fn scalar_percent_ratio(
    config: &Config,
    name: &str,
    value: f64,
    filament: usize,
) -> Result<f64, ResolveError> {
    let mut ratio = value * 0.01;
    let mut key = name;
    loop {
        option_definition(key).ok_or_else(ResolveError::unresolved)?;
        let parent_key = option_ratio_over(key);
        if parent_key.is_empty() {
            return Err(ResolveError::unresolved());
        }
        let parent = config
            .get(parent_key)
            .ok_or_else(ResolveError::unresolved)?;
        if parent_key.ends_with("line_width") {
            ratio *= flow_extrusion_width(config, parent_key, filament)?;
            break;
        }
        let Some(kind) = option_definition(parent_key).map(|definition| definition.kind) else {
            key = parent_key;
            continue;
        };
        if !matches!(kind, Kind::Float | Kind::FloatOrPercent) {
            key = parent_key;
            continue;
        }
        let (parent_value, parent_percent) =
            float_or_percent(parent).ok_or_else(ResolveError::unresolved)?;
        ratio *= parent_value;
        if matches!(kind, Kind::Float) || !parent_percent {
            break;
        }
        ratio *= 0.01;
        key = parent_key;
    }
    Ok(ratio)
}

/// `vector_element_to_expr` percent resolution (`PlaceholderParser.cpp:1246-1325`).
pub(crate) fn resolve_vector_element(
    config: &Config,
    name: &str,
    raw: &Value,
    elem_index: usize,
    filament: usize,
) -> Result<Value, ResolveError> {
    let (value, percent) = float_or_percent(raw).ok_or_else(ResolveError::unresolved)?;
    let width = if name.ends_with("line_width") {
        flow_extrusion_width(config, name, filament)?
    } else if percent {
        vector_percent_ratio(config, name, value, elem_index, filament)?
    } else {
        value
    };
    Ok(Value::Number(width))
}

fn vector_percent_ratio(
    config: &Config,
    name: &str,
    value: f64,
    elem_index: usize,
    filament: usize,
) -> Result<f64, ResolveError> {
    let mut ratio = value * 0.01;
    let mut key = name;
    loop {
        option_definition(key).ok_or_else(ResolveError::unresolved)?;
        let parent_key = option_ratio_over(key);
        if parent_key.is_empty() {
            return Err(ResolveError::unresolved());
        }
        let parent = config
            .get(parent_key)
            .ok_or_else(ResolveError::unresolved)?;
        if parent_key.ends_with("line_width") {
            ratio *= flow_extrusion_width(config, parent_key, filament)?;
            break;
        }
        let parent_kind = option_definition(parent_key).map(|definition| definition.kind);
        if apply_vector_parent(parent, elem_index, parent_kind, &mut ratio)? {
            break;
        }
        key = parent_key;
    }
    Ok(ratio)
}

fn apply_vector_parent(
    parent: &Value,
    elem_index: usize,
    kind: Option<Kind>,
    ratio: &mut f64,
) -> Result<bool, ResolveError> {
    let Some(kind) = kind else {
        return Ok(false);
    };
    match kind {
        Kind::Float | Kind::FloatOrPercent => apply_scalar_parent(parent, kind, ratio),
        Kind::Floats | Kind::FloatsNullable => {
            *ratio *= float_at(parent, elem_index);
            Ok(true)
        }
        Kind::FloatsOrPercents => apply_percent_vector_parent(parent, elem_index, ratio),
        _ => Ok(false),
    }
}

fn apply_scalar_parent(parent: &Value, kind: Kind, ratio: &mut f64) -> Result<bool, ResolveError> {
    let (parent_value, parent_percent) =
        float_or_percent(parent).ok_or_else(ResolveError::unresolved)?;
    *ratio *= parent_value;
    if kind == Kind::Float || !parent_percent {
        return Ok(true);
    }
    *ratio *= 0.01;
    Ok(false)
}

fn apply_percent_vector_parent(
    parent: &Value,
    elem_index: usize,
    ratio: &mut f64,
) -> Result<bool, ResolveError> {
    let (parent_value, parent_percent) = float_or_percent_at(parent, elem_index);
    *ratio *= if parent_percent {
        parent_value * 0.01
    } else {
        parent_value
    };
    Ok(!parent_percent)
}

fn float_or_percent(value: &Value) -> Option<(f64, bool)> {
    match value.scalar() {
        Value::Number(value) => Some((*value, false)),
        Value::Integer(value) => Some((*value as f64, false)),
        Value::Percent(value) => Some((*value, true)),
        _ => None,
    }
}

/// `ConfigOptionVector::get_at`: one-element vectors use index 0; out-of-range
/// indices fall back to the first element (`Config.hpp:624-628`).
fn vector_at(value: &Value, index: usize) -> &Value {
    match value {
        Value::List(values) => {
            let index = if values.len() == 1 { 0 } else { index };
            values.get(index).unwrap_or(&values[0])
        }
        scalar => scalar,
    }
}

fn float_at(value: &Value, index: usize) -> f64 {
    match vector_at(value, index).scalar() {
        Value::Number(value) => *value,
        Value::Integer(value) => *value as f64,
        _ => f64::NAN,
    }
}

fn float_or_percent_at(value: &Value, index: usize) -> (f64, bool) {
    float_or_percent(vector_at(value, index)).unwrap_or((f64::NAN, false))
}

fn flow_missing(key: &str, dependent: &str) -> ResolveError {
    ResolveError::Other(format!(
        "Failed to calculate line width of {key}. Cannot get value of \"{dependent}\"."
    ))
}

/// `Flow::extrusion_width` (`Flow.cpp:79-116`).
fn flow_extrusion_width(config: &Config, key: &str, filament: usize) -> Result<f64, ResolveError> {
    let raw = config.get(key).ok_or_else(|| flow_missing(key, key))?;
    let mut option = float_or_percent(raw).ok_or_else(|| flow_missing(key, key))?;
    let nozzles = config
        .get("nozzle_diameter")
        .ok_or_else(|| flow_missing(key, "nozzle_diameter"))?;
    let nozzle = (float_at(nozzles, filament) as f32) as f64;
    if key == "bridge_line_width" {
        if option.1 {
            let bridge_width = option.0 * nozzle / 100.0;
            if bridge_width > 0.0 {
                return Ok(bridge_width);
            }
        } else if option.0 > 0.0 {
            return Ok(option.0);
        }
        config
            .get("internal_solid_infill_line_width")
            .ok_or_else(|| flow_missing(key, "internal_solid_infill_line_width"))?;
        return flow_extrusion_width(config, "internal_solid_infill_line_width", filament);
    }
    if option.0 == 0.0 {
        let line = config
            .get("line_width")
            .ok_or_else(|| flow_missing(key, "line_width"))?;
        option = float_or_percent(line).ok_or_else(|| flow_missing(key, "line_width"))?;
    }
    if option.1 {
        return Ok((nozzle * option.0) / 100.0);
    }
    if option.0 == 0.0 {
        return Ok(f64::from(auto_extrusion_width(key, nozzle as f32)?));
    }
    Ok(option.0)
}

fn auto_extrusion_width(key: &str, nozzle: f32) -> Result<f32, ResolveError> {
    let role = match key {
        "inner_wall_line_width" | "line_width" | "initial_layer_line_width" => 0,
        "outer_wall_line_width" => 1,
        "sparse_infill_line_width" => 2,
        "internal_solid_infill_line_width" | "bridge_line_width" => 3,
        "top_surface_line_width" => 4,
        "support_line_width" => 5,
        _ => {
            return Err(ResolveError::Other(
                "opt_key_to_flow_role: invalid argument".to_owned(),
            ));
        }
    };
    Ok(match role {
        4 | 5 => nozzle,
        _ => 1.125_f32 * nozzle,
    })
}
