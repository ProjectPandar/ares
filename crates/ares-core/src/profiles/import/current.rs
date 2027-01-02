//! PresetBundle::load_config_file_config (PresetBundle.cpp:6260–6360): current preset option ownership.

use super::{ParsedPresetBundle, RawConfigValue};
use crate::{Project, profiles::ProfileKind, project::raw_settings::ProjectSettingsRaw};
use std::collections::BTreeMap;

pub(crate) fn project_profile_bundle(
    project: &Project,
) -> Result<ParsedPresetBundle, crate::SliceError> {
    let raw = &project.documents().project_settings_raw;
    let preset = &project.settings().project.preset;
    let filament_count = preset.filament_settings_id.0.len();
    let no_presets = vec![None; filament_count];
    let mut split_source = raw.clone();
    let splitter = crate::profiles::project_refresh::FilamentDevValueSplitter::new(
        &mut split_source,
        &no_presets,
    )?;
    let mut profiles = vec![
        record(
            raw,
            ProfileKind::Machine,
            &preset.printer_settings_id.0,
            None,
            None,
        ),
        record(
            raw,
            ProfileKind::Process,
            &preset.print_settings_id.0,
            None,
            None,
        ),
    ];
    profiles.extend(
        preset
            .filament_settings_id
            .0
            .iter()
            .enumerate()
            .map(|(slot, name)| {
                record(
                    raw,
                    ProfileKind::Filament,
                    name,
                    (preset.filament_settings_id.0.len() > 1).then_some(slot),
                    Some(&splitter),
                )
            }),
    );
    Ok(ParsedPresetBundle {
        profiles,
        bundle: None,
        printer_assets: BTreeMap::new(),
        raw_profiles: Vec::new(),
    })
}

fn record(
    raw: &ProjectSettingsRaw,
    kind: ProfileKind,
    name: &str,
    slot: Option<usize>,
    splitter: Option<&crate::profiles::project_refresh::FilamentDevValueSplitter>,
) -> BTreeMap<String, RawConfigValue> {
    let mut fields = raw
        .entries()
        .filter(|(key, _)| crate::profiles::project_refresh::preset_owns_option(kind, key))
        .map(|(key, value)| {
            let value = match (slot, value) {
                (Some(slot), _) if crate::profiles::is_filament_dev_key(key) => splitter
                    .and_then(|splitter| splitter.slot_value(raw, key, slot).ok().flatten())
                    .map(RawConfigValue::List)
                    .unwrap_or_else(|| value.clone()),
                (Some(slot), RawConfigValue::List(values))
                    if !values.is_empty()
                        && key != "compatible_printers"
                        && key != "compatible_prints" =>
                {
                    RawConfigValue::List(vec![values.get(slot).unwrap_or(&values[0]).clone()])
                }
                _ => value.clone(),
            };
            (key.clone(), value)
        })
        .collect::<BTreeMap<_, _>>();
    let kind = match kind {
        ProfileKind::Machine => "machine",
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
    };
    // This is the edited, resolved preset, not a new link to an optional installed parent.
    let version = crate::project::preset_version::parse(crate::ORCA_SLICER_COMPATIBILITY_VERSION)
        .unwrap_or_else(|| "0.0.0.0".to_owned());
    for (key, value) in [
        ("type", kind),
        ("name", name),
        ("from", "user"),
        ("instantiation", "true"),
        ("inherits", ""),
        ("version", version.as_str()),
    ] {
        fields.insert(key.to_owned(), RawConfigValue::Text(value.to_owned()));
    }
    if kind != "machine" {
        fields.insert(
            "compatible_printers".to_owned(),
            RawConfigValue::List(Vec::new()),
        );
    }
    fields
}
