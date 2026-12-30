//! `PublishSettings.cpp:598-628`: published extruder-layout slot mapping.

use crate::PublishedExtruderLayout;

use super::{ConfigMap, integers, raw_tokens, strings};

fn variant_string(extruder_type: &str, nozzle: &str) -> Option<String> {
    let extruder = match extruder_type {
        "0" | "Direct Drive" => "Direct Drive",
        "1" | "Bowden" => "Bowden",
        _ => return None,
    };
    let nozzle = match nozzle {
        "0" | "Standard" | "Hybrid" => "Standard",
        "1" | "High Flow" => "High Flow",
        "2" | "TPU High Flow" => "TPU High Flow",
        "3" | "E3D High Flow" => "E3D High Flow",
        "4" | "Extra High Flow" => "Extra High Flow",
        _ => return None,
    };
    Some(format!("{extruder} {nozzle}"))
}

fn generated_extruder_id(config: &ConfigMap, target_index: usize) -> i64 {
    let list = strings(config, "extruder_variant_list");
    let mut variant_index = 0usize;
    for (extruder_index, entry) in list.iter().enumerate() {
        for variant in entry.split(',') {
            let variant = variant.trim();
            if variant.is_empty() {
                continue;
            }
            if variant_index == target_index {
                return extruder_index as i64 + 1;
            }
            variant_index += 1;
        }
    }
    0
}

pub(super) struct SlotKeys<'a> {
    pub(super) id: &'a str,
    pub(super) variant: &'a str,
}

fn index_for_extruder(
    target: &ConfigMap,
    extruder_id: i64,
    extruder_type: &str,
    nozzle: &str,
    keys: &SlotKeys<'_>,
) -> Option<usize> {
    let variants = strings(target, keys.variant);
    let id_key = keys.id;
    let ids = if id_key.is_empty() {
        Vec::new()
    } else {
        integers(target, id_key)
    };
    let wanted = variant_string(extruder_type, nozzle)?;
    let has_id_opt = !id_key.is_empty() && target.contains_key(id_key);
    let complete_id_map = has_id_opt && ids.len() >= variants.len();
    for (index, variant) in variants.iter().enumerate() {
        if variant != &wanted {
            continue;
        }
        if has_id_opt {
            let id = if complete_id_map {
                ids.get(index).copied()?
            } else {
                generated_extruder_id(target, index)
            };
            if id == extruder_id {
                return Some(index);
            }
        } else {
            return Some(index);
        }
    }
    None
}

pub(crate) fn resolve_slot_raw(
    author: &PublishedExtruderLayout,
    author_index: usize,
    receiver_printer: &ConfigMap,
    receiver_project: &ConfigMap,
) -> Option<usize> {
    resolve_slot_with_raw(
        author,
        author_index,
        &SlotReceiver {
            printer: receiver_printer,
            project: receiver_project,
            target: receiver_printer,
        },
        &SlotKeys {
            id: "printer_extruder_id",
            variant: "printer_extruder_variant",
        },
    )
}

pub(crate) struct SlotReceiver<'a> {
    pub printer: &'a ConfigMap,
    pub project: &'a ConfigMap,
    pub target: &'a ConfigMap,
}

pub(crate) fn resolve_slot_with_raw(
    author: &PublishedExtruderLayout,
    author_index: usize,
    receiver: &SlotReceiver<'_>,
    keys: &SlotKeys<'_>,
) -> Option<usize> {
    let author_extruder = *author.extruder_ids.get(author_index)? as i64;
    let author_variant = author.variants.get(author_index)?;
    let nozzles = raw_tokens(receiver.printer.get("nozzle_diameter"));
    let extruder_types = strings(receiver.printer, "extruder_type");
    let volumes = strings(receiver.project, "nozzle_volume_type");
    if nozzles.is_empty()
        || extruder_types.is_empty()
        || volumes.is_empty()
        || author_extruder < 1
        || author_extruder as usize > nozzles.len()
    {
        return None;
    }
    let e = author_extruder as usize - 1;
    if e >= extruder_types.len() || e >= volumes.len() {
        return None;
    }
    let nozzle = volumes[e].as_str();
    if nozzle == "Hybrid" {
        return None;
    }
    let extruder_type = extruder_types[e].as_str();
    if variant_string(extruder_type, nozzle).as_deref() != Some(author_variant.as_str()) {
        return None;
    }
    index_for_extruder(
        receiver.target,
        author_extruder,
        extruder_type,
        nozzle,
        keys,
    )
}
