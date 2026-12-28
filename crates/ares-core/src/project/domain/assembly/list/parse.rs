use std::collections::BTreeMap;

use serde_json::Value;

use super::super::AssemblyError;
use super::{AssembledParams, HeightRange, Object, Plate};

const MAX_PLATE_COUNT: usize = 36;

pub(super) fn parse_named(bytes: &[u8], config_file: &str) -> Result<Vec<Plate>, AssemblyError> {
    let root: Value = serde_json::from_slice(crate::profiles::without_utf8_bom(bytes))
        .map_err(|error| parse_exception(config_file, &json_syntax_reason(bytes, &error)))?;
    let plates_val = root.get("plates").unwrap_or(&Value::Null);
    let plate_count = json_size(plates_val);
    if plate_count == 0 || plate_count > MAX_PLATE_COUNT {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: invalid plate count {plate_count}"
        )));
    }
    let Value::Array(plate_values) = plates_val else {
        return Err(index_type_error(config_file, plates_val, true));
    };
    let mut plates = Vec::with_capacity(plate_values.len());
    for (plate_index, plate_val) in plate_values.iter().enumerate() {
        plates.push(parse_plate(plate_val, plate_index + 1, config_file)?);
    }
    Ok(plates)
}

fn parse_plate(
    plate_val: &Value,
    plate_num: usize,
    config_file: &str,
) -> Result<Plate, AssemblyError> {
    let Some(plate_obj) = plate_val.as_object() else {
        return Err(index_type_error(config_file, plate_val, false));
    };
    // UB2 (AssembleList.cpp:74-75): missing required keys return a clean -5 refusal.
    let Some(name_val) = plate_obj.get("plate_name") else {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: missing plate_name in plate {plate_num}"
        )));
    };
    let plate_name = expect_string(name_val, config_file)?;
    let Some(arrange_val) = plate_obj.get("need_arrange") else {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: missing need_arrange in plate {plate_num}"
        )));
    };
    let need_arrange = expect_bool(arrange_val, config_file)?;
    let plate_params = match plate_obj.get("plate_params") {
        Some(value) => expect_string_map(value, config_file)?,
        None => BTreeMap::new(),
    };
    let objects_val = plate_obj.get("objects").unwrap_or(&Value::Null);
    let object_count = json_size(objects_val);
    if object_count == 0 {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: invalid object count 0 in plate {plate_num}"
        )));
    }
    let Value::Array(object_values) = objects_val else {
        return Err(index_type_error(config_file, objects_val, true));
    };
    let mut objects = Vec::with_capacity(object_values.len());
    for object_val in object_values {
        objects.push(parse_object(object_val, plate_num, config_file)?);
    }
    let assembled_params = match plate_obj.get("assembled_params") {
        Some(value) => parse_assembled_params(value, config_file)?,
        None => Vec::new(),
    };
    Ok(Plate {
        plate_name,
        objects,
        need_arrange,
        plate_params,
        assembled_params,
    })
}

fn parse_object(
    object_val: &Value,
    plate_num: usize,
    config_file: &str,
) -> Result<Object, AssemblyError> {
    let Some(obj) = object_val.as_object() else {
        return Err(index_type_error(config_file, object_val, false));
    };
    // UB2 (AssembleList.cpp:93-94): missing required keys return a clean -5 refusal.
    let Some(path_val) = obj.get("path") else {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: missing path in plate {plate_num}"
        )));
    };
    let path = expect_string(path_val, config_file)?;
    let Some(count_val) = obj.get("count") else {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: missing count in plate {plate_num} Object {path}"
        )));
    };
    let count = expect_i32(count_val, config_file)?;
    if count <= 0 {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: invalid object clone count {count} in plate {plate_num} Object {path}"
        )));
    }
    let count_usize = count as usize;
    let Some(filaments_val) = obj.get("filaments") else {
        return Err(parse_exception(
            config_file,
            "[json.exception.out_of_range.403] key 'filaments' not found",
        ));
    };
    let filaments = expect_array(filaments_val, config_file, expect_i32)?;
    if filaments.is_empty() {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: object {path}'s filaments list is empty"
        )));
    }
    if filaments.len() != count_usize && filaments.len() != 1 {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: object {path}'s filaments count {} not equal to clone count {count}, also not equal to 1",
            filaments.len()
        )));
    }
    if filaments.iter().any(|&id| id < 0) {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: object {path} has a negative filament id"
        )));
    }
    let assemble_index = parse_optional_array(
        obj,
        "assemble_index",
        (&path, count),
        config_file,
        expect_i32,
    )?;
    let pos_x = parse_optional_array(obj, "pos_x", (&path, count), config_file, expect_f32)?;
    let pos_y = parse_optional_array(obj, "pos_y", (&path, count), config_file, expect_f32)?;
    let pos_z = parse_optional_array(obj, "pos_z", (&path, count), config_file, expect_f32)?;
    // UB1 (OrcaSlicer.cpp:1021-1024): prevent OOB read on pos_y/pos_z when pos_x has per-copy values.
    if pos_x.len() > 1 && (pos_y.len() != count_usize || pos_z.len() != count_usize) {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: object {path} requires full pos_y and pos_z arrays with per-copy pos_x"
        )));
    }
    let print_params = match obj.get("print_params") {
        Some(value) => expect_string_map(value, config_file)?,
        None => BTreeMap::new(),
    };
    let height_ranges = match obj.get("height_ranges") {
        Some(value) => parse_height_ranges(value, config_file)?,
        None => Vec::new(),
    };
    Ok(Object {
        path,
        count,
        filaments,
        assemble_index,
        pos_x,
        pos_y,
        pos_z,
        print_params,
        height_ranges,
    })
}

fn parse_optional_array<T>(
    obj: &serde_json::Map<String, Value>,
    field: &str,
    (path, count): (&str, i32),
    config_file: &str,
    parse_elem: fn(&Value, &str) -> Result<T, AssemblyError>,
) -> Result<Vec<T>, AssemblyError> {
    let Some(value) = obj.get(field) else {
        return Ok(Vec::new());
    };
    let values = expect_array(value, config_file, parse_elem)?;
    if !values.is_empty() && values.len() != count as usize && values.len() != 1 {
        return Err(AssemblyError::Config(format!(
            "load_assemble_plate_list: object {path}'s {field} count {} not equal to clone count {count}, also not equal to 1",
            values.len()
        )));
    }
    Ok(values)
}

fn parse_height_ranges(
    value: &Value,
    config_file: &str,
) -> Result<Vec<HeightRange>, AssemblyError> {
    let count = json_size(value);
    if count == 0 {
        return Ok(Vec::new());
    }
    let Value::Array(items) = value else {
        return Err(index_type_error(config_file, value, true));
    };
    let mut ranges = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else {
            return Err(index_type_error(config_file, item, false));
        };
        let min_z = expect_f32(obj.get("min_z").unwrap_or(&Value::Null), config_file)?;
        let max_z = expect_f32(obj.get("max_z").unwrap_or(&Value::Null), config_file)?;
        let range_params =
            expect_string_map(obj.get("range_params").unwrap_or(&Value::Null), config_file)?;
        ranges.push(HeightRange {
            min_z,
            max_z,
            range_params,
        });
    }
    Ok(ranges)
}

fn parse_assembled_params(
    value: &Value,
    config_file: &str,
) -> Result<Vec<AssembledParams>, AssemblyError> {
    let count = json_size(value);
    if count == 0 {
        return Ok(Vec::new());
    }
    let Value::Array(items) = value else {
        return Err(index_type_error(config_file, value, true));
    };
    let mut params = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else {
            return Err(index_type_error(config_file, item, false));
        };
        let assemble_index = expect_i32(
            obj.get("assemble_index").unwrap_or(&Value::Null),
            config_file,
        )?;
        let print_params = match obj.get("print_params") {
            Some(val) => expect_string_map(val, config_file)?,
            None => BTreeMap::new(),
        };
        let height_ranges = match obj.get("height_ranges") {
            Some(val) => parse_height_ranges(val, config_file)?,
            None => Vec::new(),
        };
        params.push(AssembledParams {
            assemble_index,
            print_params,
            height_ranges,
        });
    }
    Ok(params)
}

fn json_size(value: &Value) -> usize {
    match value {
        Value::Null => 0,
        Value::Array(items) => items.len(),
        Value::Object(map) => map.len(),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => 1,
    }
}

fn nlohmann_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn parse_exception(config_file: &str, reason: &str) -> AssemblyError {
    AssemblyError::Config(format!(
        "load_assemble_plate_list: parse file {config_file} got a generic exception, reason = {reason}"
    ))
}

fn index_type_error(config_file: &str, value: &Value, numeric: bool) -> AssemblyError {
    let kind = if numeric { "numeric" } else { "string" };
    parse_exception(
        config_file,
        &format!(
            "[json.exception.type_error.305] cannot use operator[] with a {kind} argument with {}",
            nlohmann_type(value)
        ),
    )
}

fn type_error(config_file: &str, expected: &str, actual: &Value) -> AssemblyError {
    parse_exception(
        config_file,
        &format!(
            "[json.exception.type_error.302] type must be {expected}, but is {}",
            nlohmann_type(actual)
        ),
    )
}

fn expect_string(value: &Value, config_file: &str) -> Result<String, AssemblyError> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| type_error(config_file, "string", value))
}

fn expect_bool(value: &Value, config_file: &str) -> Result<bool, AssemblyError> {
    value
        .as_bool()
        .ok_or_else(|| type_error(config_file, "boolean", value))
}

fn expect_i32(value: &Value, config_file: &str) -> Result<i32, AssemblyError> {
    value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| type_error(config_file, "number", value))
}

fn expect_f32(value: &Value, config_file: &str) -> Result<f32, AssemblyError> {
    value
        .as_f64()
        .map(|v| v as f32)
        .ok_or_else(|| type_error(config_file, "number", value))
}

fn expect_array<T>(
    value: &Value,
    config_file: &str,
    parse_elem: fn(&Value, &str) -> Result<T, AssemblyError>,
) -> Result<Vec<T>, AssemblyError> {
    let Value::Array(items) = value else {
        return Err(type_error(config_file, "array", value));
    };
    items
        .iter()
        .map(|item| parse_elem(item, config_file))
        .collect()
}

fn expect_string_map(
    value: &Value,
    config_file: &str,
) -> Result<BTreeMap<String, String>, AssemblyError> {
    let Value::Object(map) = value else {
        return Err(type_error(config_file, "object", value));
    };
    map.iter()
        .map(|(key, val)| Ok((key.clone(), expect_string(val, config_file)?)))
        .collect()
}

fn json_syntax_reason(bytes: &[u8], error: &serde_json::Error) -> String {
    let json = String::from_utf8_lossy(bytes);
    let rest = json.trim_end();
    if error.classify() != serde_json::error::Category::Eof
        || !(rest.ends_with(',') || rest.ends_with('{'))
        || !innermost_is_object(rest)
    {
        return error.to_string();
    }
    let line = json.matches('\n').count() + 1;
    let column = json.len() - json.rfind('\n').map_or(0, |at| at + 1) + 1;
    format!(
        "[json.exception.parse_error.101] parse error at line {line}, column {column}: syntax error while parsing object key - unexpected end of input; expected string literal"
    )
}

fn innermost_is_object(json: &str) -> bool {
    let (mut open, mut string, mut escaped) = (Vec::new(), false, false);
    for byte in json.bytes() {
        match (string, escaped, byte) {
            (true, true, _) => escaped = false,
            (true, false, b'\\') => escaped = true,
            (_, _, b'"') => string = !string,
            (false, _, b'{' | b'[') => open.push(byte),
            (false, _, b'}' | b']') => {
                open.pop();
            }
            _ => {}
        }
    }
    !string && open.last() == Some(&b'{')
}
