//! Project-embedded preset members (`bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`).
use std::collections::BTreeSet;

use super::ProjectArchive;
use super::graph::ModelGraph;
use crate::SliceError;
use crate::project::domain::{ProjectPreset, ProjectPresetKind};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

const PREFIXES: [&str; 4] = [
    "metadata/process_settings_",
    "metadata/filament_settings_",
    "metadata/machine_settings_",
    "metadata/print_setting_",
];

/// Whether a ZIP member is a project-embedded preset
/// (`bbs_3mf.cpp:2060-2082`, `boost::algorithm::istarts_with`).
pub(crate) fn is_member(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

/// `m_bambuslicer_generator_version` (`bbs_3mf.cpp:4171-4182`).
pub(super) fn generator_version(graph: &ModelGraph) -> Option<String> {
    let root = graph.root();
    root.document
        .metadata
        .iter()
        .rev()
        .find_map(application_version)
        .or_else(|| {
            graph
                .models
                .iter()
                .flat_map(|model| model.document.metadata.iter())
                .filter_map(application_version)
                .next_back()
        })
}

fn application_version(entry: &crate::project::model_xml::ModelMetadata) -> Option<String> {
    if entry.name != "Application" {
        return None;
    }
    let value = entry
        .value
        .strip_prefix("BambuStudio-")
        .or_else(|| entry.value.strip_prefix("OrcaSlicer-"))?;
    crate::project::preset_version::parse(value)
}

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    generator_version: Option<&str>,
) -> Result<Vec<ProjectPreset>, SliceError> {
    let ordered: Vec<(usize, String)> = archive
        .visible_entries()
        .filter(|(_, path)| is_member(path.as_str()))
        .map(|(index, path)| (index, path.as_str().to_owned()))
        .collect();
    let mut presets = Vec::new();
    for (index, name) in ordered {
        let lower = name.to_ascii_lowercase();
        let legacy_ini = lower.starts_with("metadata/print_setting_");
        let kind = if lower.starts_with("metadata/process_settings_") || legacy_ini {
            ProjectPresetKind::Print
        } else if lower.starts_with("metadata/filament_settings_") {
            ProjectPresetKind::Filament
        } else {
            ProjectPresetKind::Printer
        };
        let Ok(bytes) = archive.read_index(index) else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        let json;
        let bytes = if legacy_ini {
            let Some(parsed) = legacy_ini_json(&bytes).map_err(SliceError::EmbeddedPresetIni)?
            else {
                continue;
            };
            json = parsed;
            &json
        } else {
            &bytes
        };
        let Ok(mut raw) = ProjectSettingsRaw::from_embedded_preset_json(bytes) else {
            continue;
        };
        let Some(version) = embedded_version(&raw, generator_version) else {
            continue;
        };
        if kind == ProjectPresetKind::Filament
            && matches!(
                raw.get("filament_settings_id"),
                Some(RawConfigValue::List(items)) if items.is_empty()
            )
        {
            return Err(SliceError::EmbeddedFilamentPresetEmptyId);
        }
        let mut substitutions = Vec::new();
        super::settings::normalize_embedded(&mut raw, &mut substitutions);
        if raw.load_interrupted()
            || raw.normalize_wire_vector_shapes().is_err()
            || raw.normalize_scalar_arrays().is_err()
        {
            continue;
        }
        let Some(name) = preset_name(&raw, kind)? else {
            continue;
        };
        let from = raw
            .get("from")
            .and_then(RawConfigValue::token)
            .unwrap_or_else(|| "project".to_owned());
        let bytes = crate::project::export::write_preset_config(&raw, &name, &version, &from)?;
        presets.push(ProjectPreset { kind, name, bytes });
    }
    Ok(presets)
}

fn trim_ini(line: &[u8]) -> &[u8] {
    let is_space = |byte: u8| byte.is_ascii_whitespace() || byte == 0x0b;
    let start = line
        .iter()
        .position(|byte| !is_space(*byte))
        .unwrap_or(line.len());
    let end = line
        .iter()
        .rposition(|byte| !is_space(*byte))
        .map_or(start, |index| index + 1);
    &line[start..end]
}

struct IniSection {
    name: Vec<u8>,
    keys: BTreeSet<Vec<u8>>,
}

fn finish_ini_section(
    current: &mut Option<IniSection>,
    entries: &mut Vec<IniEntry>,
    kept_sections: &mut BTreeSet<Vec<u8>>,
) -> Result<(), String> {
    let Some(section) = current.take() else {
        return Ok(());
    };
    if section.keys.is_empty() {
        return Ok(());
    }
    if std::str::from_utf8(&section.name).is_err() {
        return Err("legacy INI section name is not valid UTF-8".to_owned());
    }
    kept_sections.insert(section.name.clone());
    entries.push((section.name, Vec::new()));
    Ok(())
}

fn insert_ini_value(
    key: &[u8],
    value: &[u8],
    map: &mut serde_json::Map<String, serde_json::Value>,
) -> Result<(), String> {
    let Ok(key) = std::str::from_utf8(key) else {
        return Ok(());
    };
    let Some(definition) = crate::options::registry::option_definition(key) else {
        return Ok(());
    };
    let decoded = match std::str::from_utf8(value) {
        Ok(value) => match crate::options::json_deserialize::decode(definition.kind, value) {
            Ok(decoded) => decoded,
            Err(_) => match definition.kind {
                crate::options::registry::OptionValueKind::Bool => {
                    crate::project::raw_settings::RawConfigValue::Text("0".to_owned())
                }
                crate::options::registry::OptionValueKind::Enum => {
                    crate::project::raw_settings::RawConfigValue::Text(
                        definition.default_wire_value.to_owned(),
                    )
                }
                _ => {
                    return Err(format!(
                        "Invalid value provided for parameter {key}: {value}"
                    ));
                }
            },
        },
        Err(_) => {
            if matches!(
                definition.kind,
                crate::options::registry::OptionValueKind::String
                    | crate::options::registry::OptionValueKind::Strings
            ) {
                return Err(format!(
                    "legacy INI text value for {key} is not valid UTF-8"
                ));
            }
            return Err(format!(
                "Invalid value provided for parameter {key}: {}",
                String::from_utf8_lossy(value)
            ));
        }
    };
    map.insert(key.to_owned(), serde_json::to_value(decoded).unwrap());
    Ok(())
}

/// Legacy `print_setting_N.config` uses boost property_tree INI
/// (`Config.cpp:1175-1191`): read syntax first, then apply entries in order
/// (`Config.cpp:1186-1192`); non-empty sections are entries with empty values.
fn legacy_ini_json(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let entries = legacy_ini_entries(bytes)?;
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        insert_ini_value(&key, &value, &mut map)?;
    }
    if map.is_empty() {
        return Ok(None);
    }
    serde_json::to_vec(&serde_json::Value::Object(map))
        .map(Some)
        .map_err(|error| error.to_string())
}

type IniEntry = (Vec<u8>, Vec<u8>);

/// `boost::property_tree::read_ini` syntax and root entries in text order.
pub(super) fn legacy_ini_entries(bytes: &[u8]) -> Result<Vec<IniEntry>, String> {
    let mut entries = Vec::new();
    let mut root_names = BTreeSet::new();
    let mut kept_sections = BTreeSet::new();
    let mut current: Option<IniSection> = None;
    for (index, raw_line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let line_number = index + 1;
        let raw_line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        let line = trim_ini(raw_line);
        if line.is_empty() || line[0] == b';' || line[0] == b'#' {
            continue;
        }
        if line[0] == b'[' {
            let Some(close) = line.iter().position(|byte| *byte == b']') else {
                return Err(format!("<unspecified file>({line_number}): unmatched '['"));
            };
            let name = trim_ini(&line[1..close]);
            finish_ini_section(&mut current, &mut entries, &mut kept_sections)?;
            if root_names.contains(name) || kept_sections.contains(name) {
                return Err(format!(
                    "<unspecified file>({line_number}): duplicate section name"
                ));
            }
            current = Some(IniSection {
                name: name.to_vec(),
                keys: BTreeSet::new(),
            });
            continue;
        }
        let Some(eq) = line.iter().position(|byte| *byte == b'=') else {
            return Err(format!(
                "<unspecified file>({line_number}): '=' character not found in line"
            ));
        };
        let key = trim_ini(&line[..eq]);
        if key.is_empty() {
            return Err(format!("<unspecified file>({line_number}): key expected"));
        }
        let value = trim_ini(&line[eq + 1..]);
        if let Some(section) = current.as_mut() {
            if !section.keys.insert(key.to_vec()) {
                return Err(format!(
                    "<unspecified file>({line_number}): duplicate key name"
                ));
            }
            continue;
        }
        if !root_names.insert(key.to_vec()) {
            return Err(format!(
                "<unspecified file>({line_number}): duplicate key name"
            ));
        }
        entries.push((key.to_vec(), value.to_vec()));
    }
    finish_ini_section(&mut current, &mut entries, &mut kept_sections)?;
    Ok(entries)
}

fn embedded_version(raw: &ProjectSettingsRaw, generator: Option<&str>) -> Option<String> {
    let version = raw
        .entries()
        .find(|(key, _)| key.eq_ignore_ascii_case("version"))
        .and_then(|(_, value)| match value {
            RawConfigValue::Text(text) => crate::project::preset_version::parse(text),
            _ => None,
        });
    version
        .or_else(|| generator.and_then(crate::project::preset_version::parse))
        .or_else(|| Some("0.0.0.0".to_owned()))
}

fn preset_name(
    raw: &ProjectSettingsRaw,
    kind: ProjectPresetKind,
) -> Result<Option<String>, SliceError> {
    let id = match kind {
        ProjectPresetKind::Print => "print_settings_id",
        ProjectPresetKind::Filament => "filament_settings_id",
        ProjectPresetKind::Printer => "printer_settings_id",
    };
    let Some(value) = raw.get(id) else {
        return Ok(None);
    };
    Ok(match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::List(items) => match items.first() {
            Some(RawConfigValue::Text(text)) => Some(text.clone()),
            None if kind == ProjectPresetKind::Filament => {
                return Err(SliceError::EmbeddedFilamentPresetEmptyId);
            }
            _ => None,
        },
        _ => None,
    })
}
