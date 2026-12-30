//! `PresetBundle.cpp:6796-6938,8038-8082`: published process/printer overlay.

use std::collections::BTreeSet;

use crate::{ConfigOverrides, PresetCatalogHandle, PresetSelection, SliceError, option_definition};

use super::keys::{
    is_structural_key, publish_base_key, publish_key_index, publishable_printer_keys,
};
use super::layout::resolve_slot_with_raw;
use super::{ConfigMap, raw_map, raw_tokens, strings};

#[derive(Clone)]
pub struct PublishedOverlayInput<'a> {
    pub catalog: &'a PresetCatalogHandle,
    pub selection: &'a PresetSelection,
    pub process: &'a ConfigOverrides,
    pub printer: &'a ConfigOverrides,
    pub filaments: &'a [ConfigOverrides],
    pub project: &'a ConfigOverrides,
    pub published: &'a crate::PublishedConfig,
}

#[derive(Clone, Debug)]
pub struct PublishedOverlayOutput {
    pub process: ConfigOverrides,
    pub printer: ConfigOverrides,
    pub filaments: Vec<ConfigOverrides>,
    pub slots: Vec<String>,
    pub project: ConfigOverrides,
    pub skipped_keys: Vec<String>,
    pub material_replacements: Vec<String>,
    pub mixed_slot_relocations: std::collections::BTreeMap<usize, usize>,
}

pub(super) fn is_vector_key(key: &str) -> bool {
    option_definition(key).is_some_and(|definition| {
        !matches!(
            definition.kind,
            crate::OptionValueKind::Float
                | crate::OptionValueKind::FloatOrPercent
                | crate::OptionValueKind::Percent
                | crate::OptionValueKind::Int
                | crate::OptionValueKind::Bool
                | crate::OptionValueKind::Enum
                | crate::OptionValueKind::String
                | crate::OptionValueKind::Point
        )
    })
}

pub(super) fn copy_element(
    target: &mut ConfigMap,
    key: &str,
    slot: usize,
    source: &ConfigMap,
    index: usize,
) {
    let Some(src) = source.get(key) else {
        return;
    };
    let Some(src_items) = (match src {
        crate::project::raw_settings::RawConfigValue::List(items) => Some(items),
        _ => None,
    }) else {
        return;
    };
    let Some(value) = src_items.get(index).cloned() else {
        return;
    };
    let dst = target
        .entry(key.to_owned())
        .or_insert_with(|| crate::project::raw_settings::RawConfigValue::List(Vec::new()));
    if let crate::project::raw_settings::RawConfigValue::List(items) = dst {
        if slot >= items.len() {
            items.resize(slot + 1, crate::project::raw_settings::RawConfigValue::Null);
        }
        items[slot] = value;
    }
}

pub(super) fn copy_key(target: &mut ConfigMap, key: &str, source: &ConfigMap) {
    if let Some(value) = source.get(key) {
        target.insert(key.to_owned(), value.clone());
    }
}

pub(super) fn apply_process_printer(
    process: &mut ConfigMap,
    printer: &mut ConfigMap,
    receiver_printer: &ConfigMap,
    receiver_project: &ConfigMap,
    published: &crate::PublishedConfig,
    skipped: &mut Vec<String>,
) {
    let payload = raw_map(&published.config);
    let mut applied = BTreeSet::new();
    let mut contract_excluded = BTreeSet::new();
    let printer_keys = publishable_printer_keys();
    let printer_option_set = crate::printer_options_with_variant_1()
        .iter()
        .chain(crate::printer_options_with_variant_2())
        .chain(crate::printer_extruder_options())
        .copied()
        .collect::<BTreeSet<_>>();
    let printer_count = raw_tokens(receiver_printer.get("nozzle_diameter"))
        .len()
        .max(1);

    let mut apply_pass = |target: &mut ConfigMap, printer_pass: bool| {
        let allowlist = if printer_pass {
            Some(printer_keys)
        } else {
            None
        };
        let mut collapsed = BTreeSet::new();
        let layout = if printer_pass {
            &published.printer_layout
        } else {
            &published.print_layout
        };
        let by_identity = !layout.extruder_ids.is_empty() && (printer_pass || printer_count >= 2);
        for key in &published.published_keys {
            if applied.contains(key) {
                continue;
            }
            let base = publish_base_key(key);
            if is_structural_key(base) {
                continue;
            }
            if let Some(allowlist) = allowlist
                && printer_option_set.contains(base)
                && !allowlist.contains(&base)
            {
                contract_excluded.insert(base.to_owned());
                continue;
            }
            let Some(src_value) = payload.get(base) else {
                continue;
            };
            if is_vector_key(base) {
                if !target.get(base).is_some_and(|value| {
                    matches!(value, crate::project::raw_settings::RawConfigValue::List(_))
                }) {
                    continue;
                }
                if key.len() > base.len() {
                    let Some(index) = publish_key_index(key) else {
                        continue;
                    };
                    let src_len = match src_value {
                        crate::project::raw_settings::RawConfigValue::List(items) => items.len(),
                        _ => continue,
                    };
                    if index >= src_len {
                        continue;
                    }
                    let dst_len = target.get(base).map_or(0, |value| match value {
                        crate::project::raw_settings::RawConfigValue::List(items) => items.len(),
                        _ => 0,
                    });
                    if by_identity {
                        let slot = if printer_pass {
                            resolve_slot_with_raw(
                                layout,
                                index,
                                receiver_printer,
                                receiver_project,
                                target,
                                "printer_extruder_id",
                                "printer_extruder_variant",
                            )
                        } else {
                            resolve_slot_with_raw(
                                layout,
                                index,
                                receiver_printer,
                                receiver_project,
                                target,
                                "print_extruder_id",
                                "print_extruder_variant",
                            )
                        };
                        let Some(slot) = slot else { continue };
                        if slot >= dst_len {
                            continue;
                        }
                        copy_element(target, base, slot, &payload, index);
                        applied.insert(key.clone());
                        continue;
                    }
                    if dst_len == 1 {
                        if !collapsed.insert(base.to_owned()) {
                            continue;
                        }
                        copy_element(target, base, 0, &payload, index);
                    } else {
                        if index >= dst_len {
                            continue;
                        }
                        copy_element(target, base, index, &payload, index);
                    }
                    applied.insert(key.clone());
                } else {
                    let src_len = match src_value {
                        crate::project::raw_settings::RawConfigValue::List(items) => items.len(),
                        _ => continue,
                    };
                    let dst_len = target.get(base).map_or(0, |value| match value {
                        crate::project::raw_settings::RawConfigValue::List(items) => items.len(),
                        _ => 0,
                    });
                    if src_len != dst_len {
                        continue;
                    }
                    copy_key(target, base, &payload);
                    applied.insert(key.clone());
                }
            } else {
                if key.contains('#') {
                    continue;
                }
                if !target.contains_key(base) {
                    continue;
                }
                copy_key(target, base, &payload);
                applied.insert(key.clone());
            }
        }
    };
    apply_pass(process, false);
    apply_pass(printer, true);
    for key in &published.published_keys {
        if applied.contains(key) {
            continue;
        }
        let base = publish_base_key(key);
        if is_structural_key(base) || contract_excluded.contains(base) {
            continue;
        }
        skipped.push(key.clone());
    }
}

pub fn apply_published_overlay(
    input: &PublishedOverlayInput,
) -> Result<PublishedOverlayOutput, SliceError> {
    let _ = input.catalog;
    let mut process = raw_map(input.process);
    let mut printer = raw_map(input.printer);
    let receiver_printer = printer.clone();
    let mut project = raw_map(input.project);
    let receiver_project = project.clone();
    let mut skipped = Vec::new();
    let mut material_replacements = Vec::new();
    let mut mixed_slot_relocations = std::collections::BTreeMap::new();
    apply_process_printer(
        &mut process,
        &mut printer,
        &receiver_printer,
        &receiver_project,
        input.published,
        &mut skipped,
    );
    let mut slots = strings(&project, "filament_settings_id");
    let mut filaments = input
        .filaments
        .iter()
        .map(|value| raw_map(value))
        .collect::<Vec<_>>();
    if filaments.len() < slots.len() {
        filaments.resize(slots.len(), ConfigMap::new());
    }
    filaments.truncate(slots.len());
    super::overlay_materials::apply_materials(
        input.selection,
        &receiver_printer,
        &receiver_project,
        input.published,
        &mut slots,
        &mut filaments,
        &mut project,
        &mut skipped,
        &mut material_replacements,
        &mut mixed_slot_relocations,
    );
    let output_filaments = filaments
        .into_iter()
        .map(overrides_from_raw)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PublishedOverlayOutput {
        process: overrides_from_raw(process)?,
        printer: overrides_from_raw(printer)?,
        filaments: output_filaments,
        slots,
        project: overrides_from_raw(project)?,
        skipped_keys: skipped,
        material_replacements,
        mixed_slot_relocations,
    })
}

fn overrides_from_raw(map: ConfigMap) -> Result<ConfigOverrides, SliceError> {
    super::overrides_from_raw(map)
}
