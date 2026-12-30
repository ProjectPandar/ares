//! Per-slot published key application and mixed-component parsing.

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::keys::{is_structural_key, publish_base_key, publish_key_index};
use super::variant::match_variant_raw;
use super::{ConfigMap, integers, strings};

pub(super) struct SlotKeyContext<'a> {
    pub payload: &'a ConfigMap,
    pub skipped: &'a mut Vec<String>,
    pub label: &'a str,
}

pub(super) fn apply_slot_keys(
    target: &mut ConfigMap,
    entry: &PublishedMaterialEntry,
    keys: &[String],
    context: &mut SlotKeyContext<'_>,
) -> bool {
    let payload = context.payload;
    let skipped = &mut *context.skipped;
    let label = context.label;
    let mut applied = false;
    let target_snapshot = target.clone();
    let author_slot = entry.slot as usize;
    let self_index = integers(context.payload, "filament_self_index");
    let variants = strings(context.payload, "filament_extruder_variant");
    for key in keys {
        let base = publish_base_key(key);
        if is_structural_key(base)
            || base == "filament_extruder_variant"
            || base == "filament_self_index"
        {
            continue;
        }
        let Some(RawConfigValue::List(src_items)) = payload.get(base) else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        let Some(RawConfigValue::List(dst_items)) = target.get_mut(base) else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        if dst_items.is_empty() {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        }
        let column = publish_key_index(key);
        if column.is_some() && !crate::filament_options_with_variant().contains(&base) {
            skipped.push(format!(
                "material:{label} ({key}, not a per-variant key on this build)"
            ));
            continue;
        }
        let Some(column) = column else {
            if author_slot >= src_items.len() {
                skipped.push(format!("material:{label} ({key})"));
                continue;
            }
            dst_items[0] = src_items[author_slot].clone();
            applied = true;
            continue;
        };
        if column >= self_index.len()
            || column >= variants.len()
            || self_index[column] - 1 != i64::from(entry.slot)
        {
            skipped.push(format!(
                "material:{label} ({key}, file column {column} does not belong to this slot)"
            ));
            continue;
        }
        if column >= src_items.len() {
            skipped.push(format!(
                "material:{label} ({key}, file column {column} is out of range)"
            ));
            continue;
        }
        let variant = &variants[column];
        let Some(local) = match_variant_raw(&target_snapshot, None, variant) else {
            skipped.push(format!(
                "material:{label} ({key}, variant \"{variant}\" not in receiver preset)"
            ));
            continue;
        };
        if local >= dst_items.len() {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        }
        dst_items[local] = src_items[column].clone();
        applied = true;
    }
    applied
}

/// `FilamentMixer.cpp:172-190` `parse_mixed_components`: `stoi` prefixes,
/// negative values dropped, malformed tokens skipped.
pub(super) fn parse_components(text: &str) -> Vec<u32> {
    text.split(',')
        .filter_map(|token| {
            let token = token.trim_start();
            let (sign, rest) = match token.strip_prefix('-') {
                Some(rest) => (-1i64, rest),
                None => (1i64, token.strip_prefix('+').unwrap_or(token)),
            };
            let digits = rest
                .bytes()
                .take_while(u8::is_ascii_digit)
                .collect::<Vec<_>>();
            if digits.is_empty() {
                return None;
            }
            let value = std::str::from_utf8(&digits).ok()?.parse::<i64>().ok()? * sign;
            (value >= 0).then_some(value as u32)
        })
        .collect()
}

pub(super) fn is_vector_key(key: &str) -> bool {
    super::overlay::is_vector_key(key)
}
