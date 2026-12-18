use std::{collections::BTreeMap, sync::LazyLock};

use super::keys;
use crate::{ProfileKind, SliceError, project::raw_settings::RawConfigValue};

fn build_default_fields(kind: ProfileKind) -> Result<BTreeMap<String, RawConfigValue>, String> {
    let mut fields = BTreeMap::new();
    for key in keys::names(kind) {
        if let Some(value) = keys::default_value(key).map_err(|err| err.to_string())? {
            fields.insert(key.to_owned(), value);
        }
    }
    Ok(fields)
}

fn build_sorted_keys(kind: ProfileKind) -> Box<[&'static str]> {
    let mut list: Vec<&'static str> = keys::names(kind).collect();
    list.sort_unstable();
    list.dedup();
    list.into_boxed_slice()
}

static MACHINE_DEFAULTS: LazyLock<Result<BTreeMap<String, RawConfigValue>, String>> =
    LazyLock::new(|| build_default_fields(ProfileKind::Machine));
static PROCESS_DEFAULTS: LazyLock<Result<BTreeMap<String, RawConfigValue>, String>> =
    LazyLock::new(|| build_default_fields(ProfileKind::Process));
static FILAMENT_DEFAULTS: LazyLock<Result<BTreeMap<String, RawConfigValue>, String>> =
    LazyLock::new(|| build_default_fields(ProfileKind::Filament));

static MACHINE_KEYS: LazyLock<Box<[&'static str]>> =
    LazyLock::new(|| build_sorted_keys(ProfileKind::Machine));
static PROCESS_KEYS: LazyLock<Box<[&'static str]>> =
    LazyLock::new(|| build_sorted_keys(ProfileKind::Process));
static FILAMENT_KEYS: LazyLock<Box<[&'static str]>> =
    LazyLock::new(|| build_sorted_keys(ProfileKind::Filament));

pub(in crate::profiles) fn default_preset_fields_ref(
    kind: ProfileKind,
) -> Result<&'static BTreeMap<String, RawConfigValue>, SliceError> {
    let cached = match kind {
        ProfileKind::Machine => &*MACHINE_DEFAULTS,
        ProfileKind::Process => &*PROCESS_DEFAULTS,
        ProfileKind::Filament => &*FILAMENT_DEFAULTS,
    };
    cached
        .as_ref()
        .map_err(|msg| SliceError::InvalidInput(msg.clone()))
}

pub(in crate::profiles) fn default_preset_fields(
    kind: ProfileKind,
) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
    default_preset_fields_ref(kind).cloned()
}

/// Preset.cpp: source-owned print, filament and printer option membership.
pub(crate) fn preset_owns_option(kind: ProfileKind, key: &str) -> bool {
    let sorted = match kind {
        ProfileKind::Machine => &*MACHINE_KEYS,
        ProfileKind::Process => &*PROCESS_KEYS,
        ProfileKind::Filament => &*FILAMENT_KEYS,
    };
    sorted.binary_search(&key).is_ok()
}
