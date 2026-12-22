pub(crate) fn action_bool(value: &str) -> Result<bool, &'static str> {
    if value.is_empty() {
        return Ok(true);
    }
    native_bool(
        value
            .split(',')
            .map(str::trim)
            .find(|token| !token.is_empty())
            .unwrap_or_default(),
    )
}

pub(crate) fn native_bool(value: &str) -> Result<bool, &'static str> {
    if value.is_empty() {
        return Ok(true);
    }
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "enabled" => Ok(true),
        "0" | "false" | "no" | "off" | "disabled" => Ok(false),
        _ => Err("expected a boolean value"),
    }
}
