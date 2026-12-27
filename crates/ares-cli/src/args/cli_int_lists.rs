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
pub(super) fn parse_int_scalar(value: &str) -> Result<i32, String> {
    ares_core::scalar_int_prefix(value)
        .and_then(|prefix| prefix.parse::<i32>().ok())
        .ok_or_else(|| "expected a single signed 32-bit integer".to_owned())
}

impl DirectSliceArgs {
    pub(crate) fn resolve_int_lists(&mut self) {
        self.skip_objects = parse_int_lists(&self.skip_objects_raw, "skip-objects");
        self.clone_objects = parse_int_lists(&self.clone_objects_raw, "clone-objects");
        self.load_filament_ids = parse_int_lists(&self.load_filament_ids_raw, "load-filament-ids");
    }
}
