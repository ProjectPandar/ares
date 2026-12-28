//! JSON parser for `CustomGCode::Info` (`OrcaSlicer.cpp` `--load-custom-gcodes`).
use crate::nlohmann_json::{Error, Value, parse_stream};

use super::{CustomGCodeInfo, CustomGCodeMode};
use crate::gcode_processor::{CustomGCodeItem, CustomGCodeType};

impl CustomGCodeInfo {
    /// Parses a `--load-custom-gcodes` JSON payload into `CustomGCodeInfo`,
    /// with upstream's nlohmann stream diagnostics.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let json = parse_stream(bytes).map_err(|error| error.to_string())?;
        parse_info(&json).map_err(|error| error.to_string())
    }
}

fn parse_info(json: &Value) -> Result<CustomGCodeInfo, Error> {
    let mode = if json.contains("mode") {
        match json.at_key("mode")?.get_string()?.as_str() {
            "SingleExtruder" => CustomGCodeMode::SingleExtruder,
            "MultiAsSingle" => CustomGCodeMode::MultiAsSingle,
            "MultiExtruder" => CustomGCodeMode::MultiExtruder,
            _ => CustomGCodeMode::Undef,
        }
    } else {
        CustomGCodeMode::Undef
    };
    let gcodes = json
        .at_key("gcodes")?
        .get_array()?
        .iter()
        .map(parse_item)
        .collect::<Result<_, _>>()?;
    Ok(CustomGCodeInfo { mode, gcodes })
}

fn parse_item(json: &Value) -> Result<CustomGCodeItem, Error> {
    let kind = match json.at_key("type")?.get_string()?.as_str() {
        "ColorChange" => CustomGCodeType::ColorChange,
        "PausePrint" => CustomGCodeType::PausePrint,
        "ToolChange" => CustomGCodeType::ToolChange,
        "Template" => CustomGCodeType::Template,
        "Custom" => CustomGCodeType::Custom,
        _ => CustomGCodeType::Unknown,
    };
    let print_z = json.at_key("print_z")?.get_f64()?;
    let color = json.at_key("color")?.get_string()?;
    let extruder = json.at_key("extruder")?.get_i32()?;
    let extra = if json.contains("extra") {
        json.at_key("extra")?.get_string()?
    } else {
        String::new()
    };
    Ok(CustomGCodeItem {
        print_z,
        kind,
        raw_kind: kind.number(),
        extruder,
        color,
        extra,
    })
}
