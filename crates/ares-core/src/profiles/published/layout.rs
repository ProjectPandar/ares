//! `PublishSettings.cpp:598-628`: published extruder-layout slot mapping.

use crate::PublishedExtruderLayout;
use crate::options::{NozzleVolumeType, OrcaInt, canonical_variant, get_index_for_extruder};

use super::{ConfigMap, integers, raw_tokens, strings};

pub(super) struct SlotKeys<'a> {
    pub(super) id: &'a str,
    pub(super) variant: &'a str,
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
    let author_extruder = *author.extruder_ids.get(author_index)?;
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
    let nozzle = super::variant::parse_nozzle_volume(&volumes[e])?;
    if nozzle == NozzleVolumeType::Hybrid {
        return None;
    }
    let extruder_type = super::variant::parse_extruder_type(&extruder_types[e])?;
    if canonical_variant(extruder_type, nozzle) != *author_variant {
        return None;
    }
    let variants = strings(receiver.target, keys.variant);
    let ids = receiver.target.get(keys.id).map(|_| {
        integers(receiver.target, keys.id)
            .into_iter()
            .map(|id| OrcaInt(id as i32))
            .collect::<Vec<_>>()
    });
    let groups = strings(receiver.target, "extruder_variant_list");
    get_index_for_extruder(
        (author_extruder, author_variant.as_str()),
        ids.as_deref(),
        &variants,
        &groups,
        1,
    )
}
