//! Pre-refusal support-count check for files loaded beyond embedded filaments.

use super::SelectedProfile;
use crate::SliceError;
use crate::project::raw_settings::ProjectSettingsRaw;

pub(super) fn flush_support_mismatch_before_refusal(
    embedded_raw: &ProjectSettingsRaw,
    profile: &SelectedProfile<'_>,
    (filament_count, selected, filament_indices): (usize, usize, &[usize]),
    overrides: &crate::ConfigOverrides,
) -> Option<SliceError> {
    let palette_len = embedded_raw
        .get("filament_colour")
        .map_or(1, |value| value.len());
    let colors_grown = palette_len < filament_count;
    let nozzle_count = embedded_raw
        .get("nozzle_diameter")
        .map_or(1, |value| value.len().max(1));
    let loaded_count = profile
        .profile_raw
        .get("nozzle_diameter")
        .filter(|value| value.len() > 0)
        .map_or(nozzle_count, |value| value.len());
    let current_standard = match embedded_raw.get("nozzle_volume_type") {
        None => true,
        Some(value) if value.len() == 0 => true,
        Some(value) => {
            value.len() == nozzle_count
                && (0..value.len()).all(|index| {
                    value
                        .element(index)
                        .and_then(|item| item.token())
                        .as_deref()
                        == Some("Standard")
                })
        }
    };
    let new_standard = match overrides.tokens("nozzle_volume_type") {
        None => current_standard && loaded_count == nozzle_count,
        Some(tokens) if tokens.is_empty() => current_standard && loaded_count == nozzle_count,
        Some(tokens) => {
            tokens.len() == loaded_count
                && tokens.iter().all(|token| token == "Standard")
                && current_standard
                && loaded_count == nozzle_count
        }
    };
    let changed = colors_grown
        || overrides.contains_key("filament_colour")
        || !embedded_raw.contains_key("flush_volumes_matrix")
        || nozzle_count != loaded_count
        || !new_standard;
    if !changed {
        return None;
    }
    let embedded_support = embedded_raw
        .get("filament_is_support")
        .map_or(1, |value| value.len());
    let slot_for = |source: usize| filament_indices.get(source).copied().unwrap_or(source);
    let support_slot = profile
        .filament_raws
        .iter()
        .enumerate()
        .filter(|(_, raw)| raw.contains_key("filament_is_support"))
        .map(|(source, _)| slot_for(source) + 1)
        .max();
    let support_len = embedded_support.max(support_slot.unwrap_or(0));
    if palette_len > 0 && support_len != palette_len {
        return Some(SliceError::FilamentSupportCount {
            support_count: support_len,
            palette_count: palette_len,
        });
    }
    let _ = selected;
    None
}
