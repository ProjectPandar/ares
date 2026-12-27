use super::DirectSliceArgs;

/// `Config.hpp:1116-1139`: `ConfigOptionInts::deserialize` over CLI operands.
pub(crate) fn parse_int_lists(raw: &[String], token: &str) -> Vec<i32> {
    let mut values = Vec::new();
    for operand in raw {
        if operand.is_empty() {
            continue;
        }
        for item in operand.split_terminator(',') {
            match ares_core::cli_int_vector_element(item) {
                Ok(value) => values.push(value),
                Err(_) => super::parse_errors::report_invalid_value(token),
            }
        }
    }
    values
}

/// `Config.hpp:1040-1050`: `ConfigOptionInt::deserialize` scalar prefix intake.
pub(crate) fn parse_cli_int(value: &str) -> Result<i32, String> {
    ares_core::scalar_int_prefix(value)
        .and_then(|prefix| prefix.parse::<i32>().ok())
        .ok_or_else(|| "expected a single signed 32-bit integer".to_owned())
}

/// `Config.cpp:1758-1779`: `normalize_cli_bool_value`.
pub(crate) fn normalize_cli_bool_value(value: &str) -> String {
    const TRUE: [&str; 5] = ["1", "true", "yes", "on", "enabled"];
    const FALSE: [&str; 5] = ["0", "false", "no", "off", "disabled"];
    let mut normalized = String::new();
    for item in value.split_terminator(',') {
        let item = item.trim();
        if !normalized.is_empty() {
            normalized.push(',');
        }
        if TRUE
            .iter()
            .any(|candidate| item.eq_ignore_ascii_case(candidate))
        {
            normalized.push('1');
        } else if FALSE
            .iter()
            .any(|candidate| item.eq_ignore_ascii_case(candidate))
        {
            normalized.push('0');
        } else {
            normalized.push_str(item);
        }
    }
    normalized
}

/// `Config.cpp:1900-1906`, `Config.hpp:1927-1948`: scalar `ConfigOptionBool`
/// CLI parsing, including the bare/empty "on" form.
pub(crate) fn parse_cli_bool(value: &str) -> Result<bool, String> {
    if value.is_empty() {
        return Ok(true);
    }
    let normalized = normalize_cli_bool_value(value);
    match normalized.split(',').next().unwrap_or_default().trim() {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err("expected a boolean value".to_owned()),
    }
}

/// `Config.hpp:1381-1392`: `ConfigOptionFloat::deserialize` finite prefix intake.
pub(crate) fn parse_cli_float(value: &str) -> Result<f64, String> {
    let parsed = ares_core::scalar_float_prefix(value)
        .and_then(|prefix| prefix.parse::<f64>().ok())
        .ok_or_else(|| format!("invalid floating-point value {value:?}"))?;
    if parsed.is_finite() {
        Ok(parsed)
    } else {
        Err("not a finite number".to_owned())
    }
}

impl DirectSliceArgs {
    pub(crate) fn resolve_int_lists(&mut self) {
        self.skip_objects = parse_int_lists(&self.skip_objects_raw, "skip-objects");
        self.clone_objects = parse_int_lists(&self.clone_objects_raw, "clone-objects");
        self.load_filament_ids = parse_int_lists(&self.load_filament_ids_raw, "load-filament-ids");
    }
}
