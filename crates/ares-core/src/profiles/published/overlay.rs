//! `PresetBundle.cpp:6796-6938,8038-8082`: published process/printer overlay.

use std::collections::BTreeSet;

use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{PresetCatalogHandle, PresetSelection, SliceError, option_definition};

use super::keys::{
    is_structural_key, publish_base_key, publish_key_index, publishable_printer_keys,
};
use super::layout::resolve_slot_with_raw;
use super::{ConfigMap, raw_tokens, strings};

#[derive(Clone)]
pub(crate) struct PublishedOverlayInput<'a> {
    pub catalog: &'a PresetCatalogHandle,
    pub installed_filaments: &'a [String],
    pub selection: &'a PresetSelection,
    pub process: &'a ProjectSettingsRaw,
    pub printer: &'a ProjectSettingsRaw,
    pub filaments: &'a [ProjectSettingsRaw],
    pub project: &'a ProjectSettingsRaw,
    pub published: &'a crate::PublishedConfig,
}

#[derive(Clone, Debug)]
pub(crate) struct PublishedOverlayOutput {
    pub process: ProjectSettingsRaw,
    pub printer: ProjectSettingsRaw,
    pub filaments: Vec<ProjectSettingsRaw>,
    pub slots: Vec<String>,
    pub project: ProjectSettingsRaw,
    pub skipped_keys: Vec<String>,
    pub material_replacements: Vec<String>,
    pub mixed_slot_relocations: std::collections::BTreeMap<usize, usize>,
}

pub(super) fn is_vector_key(key: &str) -> bool {
    option_definition(key)
        .is_some_and(|definition| crate::profiles::project_refresh::is_vector(definition.kind))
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

pub(super) struct ReceiverMaps<'a> {
    pub printer: &'a ConfigMap,
    pub project: &'a ConfigMap,
}

struct IdentityContext<'a> {
    layout: &'a crate::PublishedExtruderLayout,
    receiver_printer: &'a ConfigMap,
    receiver_project: &'a ConfigMap,
    printer_pass: bool,
}

fn vector_len(target: &ConfigMap, base: &str) -> Option<usize> {
    match target.get(base) {
        Some(crate::project::raw_settings::RawConfigValue::List(items)) => Some(items.len()),
        _ => None,
    }
}

fn resolve_identity_slot(
    context: &IdentityContext<'_>,
    index: usize,
    target: &ConfigMap,
) -> Option<usize> {
    let (id_key, variant_key) = if context.printer_pass {
        ("printer_extruder_id", "printer_extruder_variant")
    } else {
        ("print_extruder_id", "print_extruder_variant")
    };
    resolve_slot_with_raw(
        context.layout,
        index,
        &super::layout::SlotReceiver {
            printer: context.receiver_printer,
            project: context.receiver_project,
            target,
        },
        &super::layout::SlotKeys {
            id: id_key,
            variant: variant_key,
        },
    )
}

struct VariantApply<'a, 'b> {
    target: &'a mut ConfigMap,
    payload: &'b ConfigMap,
    base: &'b str,
    index: usize,
    dst_len: usize,
    by_identity: bool,
    identity: &'a IdentityContext<'a>,
    collapsed: &'a mut BTreeSet<String>,
}

fn apply_variant_value(variant: VariantApply<'_, '_>) -> bool {
    if variant.by_identity {
        let Some(slot) = resolve_identity_slot(variant.identity, variant.index, variant.target)
        else {
            return false;
        };
        if slot >= variant.dst_len {
            return false;
        }
        copy_element(
            variant.target,
            variant.base,
            slot,
            variant.payload,
            variant.index,
        );
        return true;
    }
    if variant.dst_len == 1 {
        if !variant.collapsed.insert(variant.base.to_owned()) {
            return false;
        }
        copy_element(
            variant.target,
            variant.base,
            0,
            variant.payload,
            variant.index,
        );
        return true;
    }
    if variant.index >= variant.dst_len {
        return false;
    }
    copy_element(
        variant.target,
        variant.base,
        variant.index,
        variant.payload,
        variant.index,
    );
    true
}

struct KeyPass<'a, 'b> {
    payload: &'a ConfigMap,
    collapsed: &'a mut BTreeSet<String>,
    identity: &'a IdentityContext<'b>,
    by_identity: bool,
}

fn apply_published_key(
    target: &mut ConfigMap,
    key: &str,
    base: &str,
    src_value: &crate::project::raw_settings::RawConfigValue,
    pass: &mut KeyPass<'_, '_>,
) -> bool {
    if !is_vector_key(base) {
        if key.contains('#') || !target.contains_key(base) {
            return false;
        }
        copy_key(target, base, pass.payload);
        return true;
    }
    let crate::project::raw_settings::RawConfigValue::List(src_items) = src_value else {
        return false;
    };
    let Some(dst_len) = vector_len(target, base) else {
        return false;
    };
    if key.len() > base.len() {
        let Some(index) = publish_key_index(key) else {
            return false;
        };
        if index >= src_items.len() {
            return false;
        }
        let variant = VariantApply {
            target,
            payload: pass.payload,
            base,
            index,
            dst_len,
            by_identity: pass.by_identity,
            identity: pass.identity,
            collapsed: pass.collapsed,
        };
        return apply_variant_value(variant);
    }
    if src_items.len() != dst_len {
        return false;
    }
    copy_key(target, base, pass.payload);
    true
}

pub(super) fn apply_process_printer(
    process: &mut ConfigMap,
    printer: &mut ConfigMap,
    receiver: &ReceiverMaps<'_>,
    published: &crate::PublishedConfig,
    skipped: &mut Vec<String>,
) {
    let payload = published.config.as_map().clone();
    let mut applied = BTreeSet::new();
    let mut contract_excluded = BTreeSet::new();
    let printer_keys = publishable_printer_keys();
    let printer_count = raw_tokens(receiver.printer.get("nozzle_diameter"))
        .len()
        .max(1);

    let mut apply_pass = |target: &mut ConfigMap, printer_pass: bool| {
        let allowlist = if printer_pass {
            Some(printer_keys)
        } else {
            None
        };
        let layout = if printer_pass {
            &published.printer_layout
        } else {
            &published.print_layout
        };
        let identity = IdentityContext {
            layout,
            receiver_printer: receiver.printer,
            receiver_project: receiver.project,
            printer_pass,
        };
        let by_identity = !layout.extruder_ids.is_empty() && (printer_pass || printer_count >= 2);
        let keys = published.published_keys.clone();
        let mut collapsed = BTreeSet::new();
        let mut pass = KeyPass {
            payload: &payload,
            collapsed: &mut collapsed,
            identity: &identity,
            by_identity,
        };
        for key in &keys {
            if applied.contains(key) {
                continue;
            }
            let base = publish_base_key(key);
            if is_structural_key(base) {
                continue;
            }
            let contract_excluded_key = allowlist.is_some_and(|allowlist| {
                crate::options::PrinterOptionsBuilder::is_known_field(base)
                    && !allowlist.contains(&base)
            });
            if contract_excluded_key {
                contract_excluded.insert(base.to_owned());
                continue;
            }
            let Some(src_value) = payload.get(base) else {
                continue;
            };
            if apply_published_key(target, key, base, src_value, &mut pass) {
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
    let mut process = input.process.as_map().clone();
    let mut printer = input.printer.as_map().clone();
    let receiver_printer = printer.clone();
    let mut project = input.project.as_map().clone();
    let published_config = input.published.config.as_map().clone();
    for key in ["wipe_tower_x", "wipe_tower_y", "wipe_tower_rotation_angle"] {
        if let Some(value) = published_config.get(key) {
            project.insert(key.to_owned(), value.clone());
        }
    }
    let receiver_project = project.clone();
    let mut skipped = Vec::new();
    let mut process_skipped = Vec::new();
    let mut material_replacements = Vec::new();
    let mut mixed_slot_relocations = std::collections::BTreeMap::new();
    apply_process_printer(
        &mut process,
        &mut printer,
        &ReceiverMaps {
            printer: &receiver_printer,
            project: &receiver_project,
        },
        input.published,
        &mut process_skipped,
    );
    let mut slots = strings(&project, "filament_settings_id");
    let mut filaments = input
        .filaments
        .iter()
        .map(|filament| filament.as_map().clone())
        .collect::<Vec<_>>();
    if filaments.len() < slots.len() {
        filaments.resize(slots.len(), ConfigMap::new());
    }
    filaments.truncate(slots.len());
    super::overlay_materials::apply_materials(super::overlay_materials::MaterialInput {
        catalog: input.catalog,
        installed_filaments: input.installed_filaments,
        selection: input.selection,
        receiver_printer: &receiver_printer,
        published: input.published,
        slots: &mut slots,
        filaments: &mut filaments,
        project: &mut project,
        skipped: &mut skipped,
        replacements: &mut material_replacements,
        relocations: &mut mixed_slot_relocations,
    })?;
    skipped.extend(process_skipped);
    let wrap = |map: ConfigMap| {
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(map);
        raw
    };
    let output_filaments = filaments.into_iter().map(&wrap).collect::<Vec<_>>();
    Ok(PublishedOverlayOutput {
        process: wrap(process),
        printer: wrap(printer),
        filaments: output_filaments,
        slots,
        project: wrap(project),
        skipped_keys: skipped,
        material_replacements,
        mixed_slot_relocations,
    })
}
