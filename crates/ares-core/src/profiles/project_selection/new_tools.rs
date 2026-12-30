use super::{PresetConfig, strings};
use crate::{SliceError, project::raw_settings::RawConfigValue};

/// `add_process_columns_for_new_tools` (`ParameterUtils.cpp:97-142`, v2.5.5): give a per-tool
/// process a column per variant for each printer tool it has none for, copied from tool 1's
/// column of that variant (or the first column when that variant has none).
pub fn add_process_columns_for_new_tools(
    process: &mut PresetConfig,
    printer: &PresetConfig,
) -> Result<bool, SliceError> {
    let process = &mut process.0;
    let printer = &printer.0;
    let ids = strings(process, "print_extruder_id");
    let variants = strings(process, "print_extruder_variant");
    let tools = strings(printer, "extruder_variant_list");
    if ids.len() < 2 || ids.len() != variants.len() || tools.is_empty() {
        return Ok(false);
    }
    let columns = ids.len();
    let mut new_ids = ids.clone();
    let mut new_variants = variants.clone();
    let mut sources = Vec::new();
    for (index, tool) in tools.iter().enumerate() {
        let tool_id = index + 1;
        if ids
            .iter()
            .any(|id| id.parse::<i32>().ok() == Some(tool_id as i32))
        {
            continue;
        }
        for variant in tool
            .split(',')
            .map(str::trim)
            .filter(|variant| !variant.is_empty())
        {
            let source = (0..columns)
                .find(|&column| ids[column] == "1" && variants[column] == variant)
                .unwrap_or(0);
            new_ids.push(tool_id.to_string());
            new_variants.push(variant.to_owned());
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return Ok(false);
    }
    let id_item = process
        .get("print_extruder_id")
        .and_then(|value| value.element(0))
        .cloned()
        .unwrap_or_else(|| RawConfigValue::Text("1".to_owned()));
    let make_id = |value: &str| match id_item {
        RawConfigValue::Number(_) => value
            .parse::<i64>()
            .map(|number| RawConfigValue::Number(number.into()))
            .unwrap_or_else(|_| RawConfigValue::Text(value.to_owned())),
        _ => RawConfigValue::Text(value.to_owned()),
    };
    process.insert(
        "print_extruder_id".to_owned(),
        RawConfigValue::List(new_ids.iter().map(|id| make_id(id)).collect()),
    );
    process.insert(
        "print_extruder_variant".to_owned(),
        RawConfigValue::List(new_variants.into_iter().map(RawConfigValue::Text).collect()),
    );
    for &key in crate::options::registry::print_options_with_variant() {
        if matches!(key, "print_extruder_id" | "print_extruder_variant") {
            continue;
        }
        let Some(RawConfigValue::List(values)) = process.get(key) else {
            continue;
        };
        if values.len() != columns {
            continue;
        }
        let mut updated = values.clone();
        for &source in &sources {
            let value = values
                .get(source)
                .cloned()
                .unwrap_or_else(|| values[0].clone());
            updated.push(value);
        }
        process.insert(key.to_owned(), RawConfigValue::List(updated));
    }
    Ok(true)
}
