//! `PresetBundle.cpp:4510-4610, 7370-7445`: project vector growth and
//! flush-volume synchronization.

use crate::profiles::project_refresh::keys::definition_default;
use crate::project::raw_settings::RawConfigValue;
use crate::{FilamentSlotState, SliceError};

use super::overlay_materials::state::MaterialState;
use super::{ConfigMap, raw_tokens, set_strings, strings};

pub(super) fn array_len(map: &ConfigMap, key: &str) -> usize {
    raw_tokens(map.get(key)).len()
}

pub(super) fn num_physical_filaments(project: &ConfigMap) -> usize {
    let colours = array_len(project, "filament_colour");
    let flags = strings(project, "filament_is_mixed");
    let mixed = flags
        .iter()
        .take(colours)
        .filter(|value| matches!(value.as_str(), "1" | "true"))
        .count();
    colours.saturating_sub(mixed)
}

pub(super) fn grow_list(map: &mut ConfigMap, key: &str, count: usize, fill: RawConfigValue) {
    let Some(value) = map.get_mut(key) else {
        let first = definition_default(key)
            .ok()
            .flatten()
            .and_then(|value| match value {
                RawConfigValue::List(items) => items.into_iter().next(),
                value => Some(value),
            })
            .unwrap_or_else(|| fill.clone());
        let mut items = vec![first];
        items.resize(count, fill);
        map.insert(key.to_owned(), RawConfigValue::List(items));
        return;
    };
    match value {
        RawConfigValue::List(items) => {
            if items.len() < count {
                items.resize(count, fill);
            }
        }
        RawConfigValue::Null => {}
        other => {
            let first = other.clone();
            let mut items = vec![first];
            items.resize(count, fill);
            *other = RawConfigValue::List(items);
        }
    }
}

pub(super) fn default_colour() -> String {
    definition_default("filament_colour")
        .ok()
        .flatten()
        .and_then(|value| match value {
            RawConfigValue::List(items) => items.first().and_then(|item| item.token()),
            value => value.token(),
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "#F2754E".to_owned())
}

fn float_tokens(map: &ConfigMap, key: &str) -> Vec<f64> {
    strings(map, key)
        .into_iter()
        .filter_map(|value| value.parse().ok())
        .collect()
}

fn write_floats(map: &mut ConfigMap, key: &str, values: &[f64]) {
    set_strings(
        map,
        key,
        values.iter().map(|value| format!("{value}")).collect(),
    );
}

pub(super) fn update_multi_material(
    state: &mut MaterialState<'_>,
    receiver_printer: &ConfigMap,
) -> Result<(), SliceError> {
    let mut slots = FilamentSlotState::default();
    slots.filaments = state.slots.clone();
    slots.flush_multiplier = float_tokens(&state.project, "flush_multiplier");
    slots.flush_volumes_vector = float_tokens(&state.project, "flush_volumes_vector");
    slots.flush_volumes_matrix = float_tokens(&state.project, "flush_volumes_matrix");
    if slots.flush_multiplier.is_empty() {
        slots.flush_multiplier = FilamentSlotState::default().flush_multiplier;
    }
    if slots.flush_volumes_vector.is_empty() {
        slots.flush_volumes_vector = FilamentSlotState::default().flush_volumes_vector;
    }
    if slots.flush_volumes_matrix.is_empty() {
        slots.flush_volumes_matrix = FilamentSlotState::default().flush_volumes_matrix;
    }
    let nozzles = raw_tokens(receiver_printer.get("nozzle_diameter"))
        .len()
        .max(1);
    slots.resize_flush(state.slots.len(), nozzles, Some)?;
    write_floats(
        &mut state.project,
        "flush_multiplier",
        &slots.flush_multiplier,
    );
    write_floats(
        &mut state.project,
        "flush_volumes_vector",
        &slots.flush_volumes_vector,
    );
    write_floats(
        &mut state.project,
        "flush_volumes_matrix",
        &slots.flush_volumes_matrix,
    );
    Ok(())
}
