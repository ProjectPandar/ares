//! Compare plater slice output with the host and progress-marker differences
//! between the v2.5.5 official reference and the current baseline ignored.

use crate::golden::{GeneratorKind, normalize_one_generator_line};

fn ignored(line: &str) -> bool {
    if line.starts_with("; model printing time:")
        || line.starts_with("; estimated first layer printing time")
        || line.starts_with("; bed_temperature_formula = ")
        || line.starts_with("M73 ")
    {
        return true;
    }
    ["; different_settings_to_system = ", "; inherits_group = "]
        .iter()
        .any(|prefix| {
            line.strip_prefix(prefix).is_some_and(|value| {
                value.split(';').all(|entry| {
                    let entry = entry.trim();
                    entry.is_empty() || entry == "\"\""
                })
            })
        })
}

fn comparable(bytes: &[u8], kind: GeneratorKind) -> Result<String, String> {
    let text = normalize_one_generator_line(bytes, kind)?;
    let text = String::from_utf8(text).map_err(|error| error.to_string())?;
    let lines: Vec<&str> = text.lines().filter(|line| !ignored(line)).collect();
    let mut merged = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if let Some(next) = lines.get(index + 1) {
            if line.starts_with("G1 ")
                && !line.contains(" Z")
                && next.starts_with("G1 Z")
                && !next.contains(" X")
            {
                merged.push(format!("{line} {}", &next[3..]));
                index += 2;
                continue;
            }
        }
        merged.push(line.to_owned());
        index += 1;
    }
    Ok(merged.join("\n"))
}

pub(super) fn compare(reference: &[u8], actual: &[u8]) -> Result<(), String> {
    let expected = comparable(reference, GeneratorKind::Orca)?;
    let actual = comparable(actual, GeneratorKind::Ares)?;
    if expected == actual {
        return Ok(());
    }
    let expected_lines: Vec<&str> = expected.lines().collect();
    let actual_lines: Vec<&str> = actual.lines().collect();
    for index in 0..expected_lines.len().max(actual_lines.len()) {
        let left = expected_lines.get(index).copied();
        let right = actual_lines.get(index).copied();
        if left != right {
            return Err(format!(
                "first difference at line {}: expected {:?}, actual {:?}",
                index + 1,
                left.unwrap_or("<eof>"),
                right.unwrap_or("<eof>")
            ));
        }
    }
    Err("slice output differs".to_owned())
}
