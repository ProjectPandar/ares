use serde_json::Value;

use crate::SliceError;

use super::SliceOptions;

impl SliceOptions {
    pub fn normalize_fdm_2(
        &mut self,
        num_objects: usize,
        used_filaments: usize,
    ) -> Result<Vec<String>, SliceError> {
        let mut changed_keys = Vec::new();
        if used_filaments == 0 || !self.values.contains_key("enable_prime_tower") {
            return Ok(changed_keys);
        }

        self.values
            .entry("independent_support_layer_height".to_owned())
            .or_insert(Value::Bool(true));
        let mut enable_prime_tower =
            parse_bool("enable_prime_tower", &self.values["enable_prime_tower"])?;
        let print_sequence = parse_print_sequence(self.values.get("print_sequence"))?;
        let is_smooth_timelapse = parse_timelapse_type(self.values.get("timelapse_type"))?
            .is_some_and(|timelapse_type| timelapse_type == "1");
        let enable_wrapping = self
            .values
            .get("enable_wrapping_detection")
            .map(|value| parse_bool("enable_wrapping_detection", value))
            .transpose()?
            .unwrap_or(false);

        if !is_smooth_timelapse
            && !enable_wrapping
            && (used_filaments == 1 || print_sequence == "by object" && num_objects > 1)
            && enable_prime_tower
        {
            enable_prime_tower = false;
            self.values
                .insert("enable_prime_tower".to_owned(), Value::Bool(false));
            changed_keys.push("enable_prime_tower".to_owned());
        }

        if enable_prime_tower {
            let independent_support_layer_height = parse_bool(
                "independent_support_layer_height",
                &self.values["independent_support_layer_height"],
            )?;
            if independent_support_layer_height {
                self.values.insert(
                    "independent_support_layer_height".to_owned(),
                    Value::Bool(false),
                );
                changed_keys.push("independent_support_layer_height".to_owned());
            }
        }

        Ok(changed_keys)
    }
}

fn parse_bool(key: &str, value: &Value) -> Result<bool, SliceError> {
    value
        .as_bool()
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must be a boolean")))
}

fn parse_print_sequence(value: Option<&Value>) -> Result<&str, SliceError> {
    match value {
        Some(Value::String(value)) if value == "by layer" || value == "by object" => Ok(value),
        Some(_) => Err(SliceError::InvalidInput(
            "print_sequence must be a supported Orca print sequence".to_owned(),
        )),
        None => Ok("by layer"),
    }
}

fn parse_timelapse_type(value: Option<&Value>) -> Result<Option<&str>, SliceError> {
    match value {
        Some(Value::String(value)) if value == "0" || value == "1" => Ok(Some(value)),
        Some(_) => Err(SliceError::InvalidInput(
            "timelapse_type must be a supported Orca timelapse type".to_owned(),
        )),
        None => Ok(None),
    }
}
