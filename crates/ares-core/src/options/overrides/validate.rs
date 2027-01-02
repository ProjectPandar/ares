use super::OverrideValue;
use crate::{
    OptionValueKind, SliceError,
    options::{
        model_config_deserialize::{WireValue, decode_wire},
        registry::{option_definition, option_metadata},
        typed_legacy::transform_obsolete,
    },
};

/// Validates one `{key: tokens}` entry and returns the per-element tokens
/// to store (`Config.cpp set_deserialize` error ordering: unknown key →
/// malformed token → out-of-range value → typed deserialize failure).
pub(crate) fn validate_entry(
    key: &str,
    items: Vec<String>,
    defer_strings: bool,
) -> Result<OverrideValue, SliceError> {
    // `transform_obsolete` mirrors the obsolete-key handling the document
    // deserializer applies; overrides must name live option keys.
    let Some(definition) = option_definition(key) else {
        if transform_obsolete(key).is_some() {
            return Err(invalid(key, "obsolete Orca option key"));
        }
        return Err(invalid(key, "unknown Orca option key"));
    };

    // A plain string for a vector kind is the upstream `serialize()` comma
    // token and is decoded with `wire::decode` (which splits on `,` / `#`).
    // Array items are already per-element tokens.
    // `Config.cpp:1907-1909`: CLI scalar coString operands stay as supplied.
    let cli_raw_string = defer_strings && definition.kind == OptionValueKind::String;
    let decoded = if cli_raw_string {
        WireValue::Scalar(items[0].clone())
    } else if items.len() == 1 {
        match decode_wire(definition.kind, &items[0]) {
            Ok(decoded) => decoded,
            // Config.cpp:1893-1896: defer CLI coStrings failures to validate_cli_config (exit 254).
            Err(reason) if defer_strings && definition.kind == OptionValueKind::Strings => {
                return Ok(OverrideValue {
                    tokens: items,
                    cli_numbers: Vec::new(),
                    cli_error: Some(reason),
                });
            }
            Err(reason) => return Err(invalid(key, &reason)),
        }
    } else {
        if is_scalar(definition.kind) {
            return Err(invalid(key, "scalar option expects a single value"));
        }
        WireValue::Sequence(items)
    };
    let cli_numbers = validate_numeric_range(key, definition.kind, &decoded)?;

    // Reject values the typed field cannot deserialize; registry-only keys
    // pass lexical validation without re-decoding wire escapes/delimiters.
    if !cli_raw_string {
        crate::options::model_config_deserialize::validate_decoded_model_config_value(
            key, &decoded,
        )?;
    }
    let tokens = match decoded {
        WireValue::Scalar(value) => vec![value],
        WireValue::Sequence(values) => values,
    };
    Ok(OverrideValue {
        tokens,
        cli_numbers,
        cli_error: None,
    })
}

fn validate_numeric_range(
    key: &str,
    kind: OptionValueKind,
    decoded: &WireValue,
) -> Result<Vec<f64>, SliceError> {
    let numeric = matches!(
        kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Floats
            | OptionValueKind::FloatsNullable
            | OptionValueKind::Percents
            | OptionValueKind::PercentsNullable
            | OptionValueKind::Ints
            | OptionValueKind::IntsNullable
    );
    if !numeric {
        return Ok(Vec::new());
    }
    let Some(metadata) = option_metadata(key) else {
        return Ok(Vec::new());
    };
    let retain_cli_numbers = matches!(
        key,
        "filament_diameter"
            | "filament_flow_ratio"
            | "layer_height"
            | "initial_layer_print_height"
            | "bridge_flow"
            | "internal_bridge_flow"
            | "extruder_clearance_radius"
            | "extruder_clearance_height_to_rod"
            | "extruder_clearance_height_to_lid"
            | "nozzle_height"
            | "skirt_height"
    );
    let mut cli_numbers = Vec::new();
    let raw_tokens: Vec<&str> = match decoded {
        WireValue::Scalar(value) => vec![value.as_str()],
        WireValue::Sequence(values) => values.iter().map(String::as_str).collect(),
    };
    for token in raw_tokens {
        // FloatOrPercent tokens may carry a trailing `%`; strip it for the
        // numeric bound check (upstream validates the stored double).
        let number = token.trim().trim_end_matches('%');
        if number == "nil" {
            if !metadata.nullable {
                return Err(invalid(key, "nil value for non-nullable option"));
            }
            continue;
        }
        let parsed: f64 = number
            .parse()
            .map_err(|_| invalid(key, "numeric option expects a number"))?;
        // No min/max check here: `ConfigBase::set_deserialize`
        // (`Config.cpp:591-620`) carries no range validation at all —
        // upstream's only numeric gate is `Slic3r::validate` over
        // `FullPrintConfig` (`PrintConfig.cpp:10515-10565`), which the
        // loaded-config path runs after `overrides.apply` (load.rs →
        // profile_entry.rs). Range rejections therefore surface once,
        // with the upstream `not in range [min,max]` map entry, and the
        // dynamic `filament_extruder_override_keys` exemption applies
        // there exactly as upstream `fpc.apply` dictates.
        if retain_cli_numbers {
            cli_numbers.push(parsed);
        }
    }
    Ok(cli_numbers)
}

pub(crate) const fn is_scalar(kind: OptionValueKind) -> bool {
    matches!(
        kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Bool
            | OptionValueKind::Enum
            | OptionValueKind::String
            | OptionValueKind::Point
    )
}

pub(crate) fn invalid(key: &str, reason: &str) -> SliceError {
    SliceError::InvalidInput(format!("invalid override for Orca option {key}: {reason}"))
}
