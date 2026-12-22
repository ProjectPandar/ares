use std::collections::{BTreeMap, BTreeSet};

use crate::{
    options::mixed_gradient,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// FilamentMixer.cpp:810–900: require a mixed slot before per-slot validation.
pub(super) fn validation_errors(raw: &ProjectSettingsRaw) -> BTreeMap<String, String> {
    let Some((mixed, components)) = component_slots(raw) else {
        return BTreeMap::new();
    };
    let slots = mixed.len();
    let ratios = complete_slots(raw, "filament_mixed_sublayer_ratios", slots);
    let gradient = complete_slots(raw, "filament_mixed_gradient", slots).and_then(slot_flags);
    if !mixed.contains(&true) {
        if let (Some(ratios), Some(gradient)) = (ratios, gradient.as_deref())
            && has_mixed_parameters(components, ratios, gradient)
        {
            return BTreeMap::from([(
                "filament_is_mixed".to_owned(),
                "must be set when mixed filament parameters are specified".to_owned(),
            )]);
        }
        return BTreeMap::new();
    }
    let ranges = complete_slots(raw, "filament_mixed_gradient_range", slots);
    let curves = complete_slots(raw, "filament_mixed_gradient_curve", slots);
    let physical = mixed.iter().filter(|&&flag| !flag).count();
    let mut component_errors = Vec::new();
    let mut ratio_errors = Vec::new();
    let mut gradient_errors = Vec::new();
    let mut range_errors = Vec::new();
    let mut curve_errors = Vec::new();
    for (index, (flag, components)) in mixed.iter().zip(components).enumerate() {
        if !flag {
            continue;
        }
        let RawConfigValue::Text(components) = components else {
            continue;
        };
        let slot = index + 1;
        let ids = match parse_component_ids(components) {
            Some(Ok(ids)) => ids,
            Some(Err(error)) => {
                component_errors.push(format!("slot {slot}: {error}"));
                continue;
            }
            None => continue,
        };
        for &component in &ids {
            let error = if component > physical {
                format!(
                    "slot {slot}: component {component} out of range (max physical filament index is {physical})"
                )
            } else if component == slot {
                format!("slot {slot}: cannot reference itself as a component")
            } else if mixed[component - 1] {
                format!("slot {slot}: component {component} references a mixed filament slot")
            } else {
                continue;
            };
            component_errors.push(error);
            break;
        }
        if let Some(ratio_list) = slot_text(ratios, index)
            && let Some(error) = ratio_error(ratio_list, ids.len())
        {
            ratio_errors.push(format!("slot {slot}: {error}"));
        }
        if !gradient.as_ref().is_some_and(|flags| flags[index]) {
            continue;
        }
        if ids.len() != 2 {
            gradient_errors.push(format!(
                "slot {slot}: gradient requires exactly 2 components"
            ));
        }
        if let Some(range) = slot_text(ranges, index)
            && let Some(error) = mixed_gradient::range_error(range)
        {
            range_errors.push(format!("slot {slot}: {error}"));
        }
        if slot_text(curves, index).is_some_and(mixed_gradient::invalid_curve) {
            curve_errors.push(format!(
                "slot {slot}: invalid curve (need at least 2 valid control points)"
            ));
        }
    }
    [
        ("filament_mixed_components", component_errors),
        ("filament_mixed_gradient", gradient_errors),
        ("filament_mixed_gradient_curve", curve_errors),
        ("filament_mixed_gradient_range", range_errors),
        ("filament_mixed_sublayer_ratios", ratio_errors),
    ]
    .into_iter()
    .filter(|(_, messages)| !messages.is_empty())
    .map(|(key, messages)| (key.to_owned(), messages.join("; ")))
    .collect()
}

// FilamentMixer.cpp:759–771: only components, ratios, and gradient flags trigger the check.
fn has_mixed_parameters(
    components: &[RawConfigValue],
    ratios: &[RawConfigValue],
    gradient: &[bool],
) -> bool {
    let mut specified = gradient.contains(&true);
    for value in components.iter().chain(ratios) {
        let RawConfigValue::Text(value) = value else {
            return false;
        };
        specified |= !value.is_empty();
    }
    specified
}

fn complete_slots<'a>(
    raw: &'a ProjectSettingsRaw,
    key: &str,
    slots: usize,
) -> Option<&'a [RawConfigValue]> {
    match raw.get(key) {
        Some(RawConfigValue::List(values)) if values.len() == slots => Some(values),
        _ => None,
    }
}

fn slot_text(values: Option<&[RawConfigValue]>, index: usize) -> Option<&str> {
    match values?.get(index)? {
        RawConfigValue::Text(text) => Some(text),
        _ => None,
    }
}

fn component_slots(raw: &ProjectSettingsRaw) -> Option<(Vec<bool>, &[RawConfigValue])> {
    let RawConfigValue::List(flags) = raw.get("filament_is_mixed")? else {
        return None;
    };
    let RawConfigValue::List(components) = raw.get("filament_mixed_components")? else {
        return None;
    };
    // OrcaSlicer.cpp:4230–4244 settles missing slots and metadata sizing first.
    if flags.len() != raw.get("filament_settings_id")?.len() || flags.len() != components.len() {
        return None;
    }
    Some((slot_flags(flags)?, components))
}

fn flag_value(flag: &RawConfigValue) -> Option<bool> {
    match flag.token()?.as_str() {
        "0" | "false" => Some(false),
        "1" | "true" => Some(true),
        _ => None,
    }
}

pub(super) fn slot_flags(flags: &[RawConfigValue]) -> Option<Vec<bool>> {
    flags.iter().map(flag_value).collect()
}

/// `Print.cpp:2331-2338`: `filament_is_mixed[slot]` on the loaded raw
/// config. Missing entries keep the `ConfigOptionBools` default `0`
/// (`PrintConfig.cpp:3545-3549`, as `mixed_components_cli.rs:12`).
pub(crate) fn slot_is_mixed(raw: &ProjectSettingsRaw, slot: usize) -> bool {
    let flag = match raw.get("filament_is_mixed") {
        Some(RawConfigValue::List(values)) => values.get(slot),
        Some(value) if slot == 0 => Some(value),
        _ => None,
    };
    flag.and_then(flag_value).unwrap_or(false)
}

// FilamentMixer.cpp:694–727: stop at the first definite token error, then count.
pub(super) fn ratio_error(raw: &str, components: usize) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let mut count = 0;
    for token in raw.split_terminator(',') {
        if token.is_empty() {
            return Some("empty ratio value".to_owned());
        }
        match ratio_is_positive(token) {
            Ok(Some(true)) => count += 1,
            Ok(Some(false)) => return Some(format!("ratio must be positive (got {token})")),
            Ok(None) => return None,
            Err(()) => return Some(format!("invalid ratio \"{token}\"")),
        }
    }
    (count != components).then(|| {
        format!(
            "the ratio count must match the component count: expected {components}, got {count}"
        )
    })
}

// Ok(None) defers unsupported text. Err is a definite token error.
fn ratio_is_positive(token: &str) -> Result<Option<bool>, ()> {
    if !token.is_ascii() || token.contains('\0') {
        return Ok(None);
    }
    let token = token.trim_start_matches(|ch| matches!(ch, ' ' | '\t'..='\r'));
    let unsigned = token.strip_prefix(['+', '-']).unwrap_or(token);
    let negative = token.starts_with('-');
    if unsigned.get(..3).is_some_and(|prefix| {
        prefix.eq_ignore_ascii_case("nan") || (negative && prefix.eq_ignore_ascii_case("inf"))
    }) {
        return Ok(Some(false));
    }
    if let Some(positive) = hex_ratio_is_positive(unsigned, negative) {
        return Ok(Some(positive));
    }
    let prefix = decimal_prefix(token, unsigned).ok_or(())?;
    let Ok(value) = prefix.parse::<f64>() else {
        return Ok(None);
    };
    let significand = prefix
        .split_once(['e', 'E'])
        .map_or(prefix, |(significand, _)| significand);
    let nonzero = significand.bytes().any(|byte| matches!(byte, b'1'..=b'9'));
    // FilamentMixer.cpp:710–719 maps std::stod range errors to invalid ratios.
    if value.is_infinite() || (nonzero && (value.is_subnormal() || value == 0.0)) {
        return Err(());
    }
    Ok(Some(value > 0.0))
}

fn hex_ratio_is_positive(unsigned: &str, negative: bool) -> Option<bool> {
    let hex = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))?;
    let whole_len = hex.bytes().take_while(u8::is_ascii_hexdigit).count();
    let (whole, rest) = hex.split_at(whole_len);
    let (fraction, rest) = if let Some(after_dot) = rest.strip_prefix('.') {
        let len = after_dot.bytes().take_while(u8::is_ascii_hexdigit).count();
        after_dot.split_at(len)
    } else {
        ("", rest)
    };
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let Some((index, digit)) =
        whole
            .chars()
            .chain(fraction.chars())
            .enumerate()
            .find_map(|(index, ch)| {
                let digit = ch.to_digit(16)?;
                (digit != 0).then_some((index, digit))
            })
    else {
        return Some(false);
    };
    // Each hex digit is four bits. The leading bit determines the binary64 exponent band.
    let position = whole_len as i64 - index as i64 - 1;
    let leading_exponent = position
        .checked_mul(4)?
        .checked_add(i64::from(digit.ilog2()))?;
    let exponent = hex_exponent(rest)?.saturating_add(leading_exponent);
    (-1022..=1022).contains(&exponent).then_some(!negative)
}

fn hex_exponent(rest: &str) -> Option<i64> {
    let Some(exponent) = rest.strip_prefix(['p', 'P']) else {
        return Some(0);
    };
    let sign = usize::from(exponent.starts_with(['+', '-']));
    let digits = exponent[sign..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    if digits == 0 {
        return Some(0);
    }
    exponent[..sign + digits].parse().ok()
}

fn decimal_prefix<'a>(token: &'a str, unsigned: &str) -> Option<&'a str> {
    let before = unsigned.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = before;
    if let Some(fraction) = unsigned
        .get(before..)
        .and_then(|rest| rest.strip_prefix('.'))
    {
        end += 1 + fraction.bytes().take_while(u8::is_ascii_digit).count();
    }
    if end == 0 {
        return None;
    }
    let mut prefix_end = end;
    if let Some(exponent) = unsigned
        .get(end..)
        .and_then(|rest| rest.strip_prefix(['e', 'E']))
    {
        let sign = usize::from(exponent.starts_with(['+', '-']));
        let digits = exponent[sign..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        if digits > 0 {
            prefix_end += 1 + sign + digits;
        }
    }
    let offset = token.len() - unsigned.len();
    Some(&token[..offset + prefix_end])
}

// FilamentMixer.cpp:652–691 checks count and duplicates after parsing all indices.
// None defers non-ASCII, embedded NUL, and indices that narrow to zero.
pub(super) fn parse_component_ids(components: &str) -> Option<Result<Vec<usize>, String>> {
    if !components.is_ascii() || components.contains('\0') {
        return None;
    }
    if components.is_empty() {
        return Some(Err("empty component list".to_owned()));
    }
    let mut ids = Vec::new();
    for token in components.split_terminator(',') {
        if token.is_empty() {
            return Some(Err("empty component index".to_owned()));
        }
        let Some(value) = decimal_index_prefix(token) else {
            return Some(Err(format!("invalid component index \"{token}\"")));
        };
        if value < 1 {
            return Some(Err(format!("component index must be >= 1 (got {token})")));
        }
        let id = value as u32;
        if id == 0 {
            return None;
        }
        ids.push(id as usize);
    }
    if ids.len() == 1 {
        return Some(Err("at least 2 components required (got 1)".to_owned()));
    }
    let mut seen = BTreeSet::new();
    if let Some(id) = ids.iter().copied().find(|&id| !seen.insert(id)) {
        return Some(Err(format!("duplicate component index {id}")));
    }
    Some(Ok(ids))
}

// Match pinned Linux std::stol, including signed 64-bit bounds on all hosts.
fn decimal_index_prefix(token: &str) -> Option<i64> {
    let prefix = token.trim_start_matches(|ch| matches!(ch, ' ' | '\t'..='\r'));
    let sign = usize::from(prefix.starts_with(['+', '-']));
    let digits = prefix
        .bytes()
        .skip(sign)
        .take_while(u8::is_ascii_digit)
        .count();
    prefix[..sign + digits].parse().ok()
}
