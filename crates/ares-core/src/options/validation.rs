mod aggregate;
mod basic;
mod dimensions;
mod dispatch;
mod extrusion_width;
mod firmware_retraction;
mod flow;
mod gcode_flavor;
mod helpers;
mod infill_pattern;
pub(in crate::options) mod loaded;
mod spiral_vase;

use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::{
    SliceOptions,
    registry::{OptionValueKind, option_definition},
};

// PrintConfig.cpp:12493–12516 checks the domains of these parsed enums.
pub(super) fn collect_cli_enum_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) -> Result<(), SliceError> {
    let options = SliceOptions {
        values: raw
            .iter()
            .filter_map(|(key, value)| {
                let (RawConfigValue::Text(token), OptionValueKind::Enum) =
                    (value, option_definition(key)?.kind)
                else {
                    return None;
                };
                Some((key.clone(), serde_json::Value::String(token.clone())))
            })
            .collect(),
    };
    errors.extend(options.validate_gcode_flavor_option()?);
    errors.extend(options.validate_infill_pattern_options()?);
    Ok(())
}
