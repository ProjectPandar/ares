mod filament;
mod filament_dynamic;
mod filament_maps;
mod filament_retract;
mod filament_select;

pub(crate) use filament_dynamic::{FilamentVariantUse, refresh_dynamic_filament_variants};
pub(crate) use filament_maps::{StaticFilamentMapInput, update_static_filament_maps};
mod index;
mod nozzle;
mod nozzle_inventory;
pub(crate) use nozzle::{
    ProcessNozzle, filament_config_index_in, find_variant_index, printer_machine_config_index,
    process_filament_config_index, process_nozzle_config_index,
};
pub(in crate::options) use nozzle_inventory::volume_variant;
pub(crate) use nozzle_inventory::{NozzleInventory, format_nozzle_counts, parse_nozzle_counts};
mod printer;
mod process;
mod select;

pub(crate) use index::{canonical_variant, get_index_for_extruder};

use crate::{
    Nullable, SliceError,
    options::{OrcaInt, OrcaInts, ProjectSettings, project_config_views::ProjectConfigViews},
    project::raw_settings::ProjectSettingsRaw,
};

pub(crate) struct MaterializedProjectVariants {
    pub(crate) full: ProjectSettings,
    pub(crate) checkpoint: ProjectSettings,
    // PrintApply.cpp:1413-1432 retains this selection for region overlays.
    pub(crate) process_variant_indices: Vec<usize>,
    pub(crate) diagnostics: Vec<crate::SavedProjectDiagnostic>,
}

/// Whether the active nozzle inventory selects the printer-variant columns
/// (`PrintApply.cpp:1424` `extruder_count > 1 || different_extruder`); empty
/// printer-only vectors are read through that selection.
pub(crate) fn printer_variants_materialize(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
) -> bool {
    let inventory = NozzleInventory::read(raw);
    matches!(
        index::resolve_activation(settings, &inventory),
        Ok(Some(active)) if active.extruders
    )
}

pub(crate) fn materialize_project_variants(
    source: &ProjectSettings,
    filament_map: &OrcaInts,
    raw: &ProjectSettingsRaw,
) -> Result<MaterializedProjectVariants, SliceError> {
    let mut materialized = source.clone();
    let filament_count = source.filament.gcode.filament_diameter.0.len();
    let mut filament_map = expanded_filament_map(source, filament_map);
    if filament_count > 0 && filament_map.0.len() > filament_count {
        filament_map.0.truncate(filament_count);
    }
    // PrintApply.cpp:1425-1432: a map value outside [1, nozzle count] means nozzle 1.
    let nozzle_count = source.project.print.nozzle_diameter.0.len().max(1);
    for nozzle in &mut filament_map.0 {
        if nozzle.0 < 1 || nozzle.0 > nozzle_count as i32 {
            *nozzle = OrcaInt(1);
        }
    }
    materialized.project.gcode.filament_map = filament_map.clone();
    if filament_count > 0 {
        for map in [
            &mut materialized.project.gcode.filament_volume_map,
            &mut materialized.project.gcode.filament_nozzle_map,
        ] {
            if map.0.len() > filament_count {
                map.0.truncate(filament_count);
            }
        }
    }

    // PrintApply.cpp:1468–1494 keeps the effective IMEX map in the applied
    // config and its variant checkpoint. Size it by logical nozzles, not slots.
    let nozzle_count = source.project.print.nozzle_diameter.0.len();
    let printer = &mut materialized.printer.gcode;
    if printer.is_imex.0 {
        printer.physical_extruder_map = crate::options::effective_physical_extruder_map(
            Some(&printer.physical_extruder_map),
            nozzle_count,
        );
    }

    // PrintApply.cpp:1419–1455 selects the installed volume columns before
    // saving the filament-variant checkpoint.
    let inventory = NozzleInventory::read(raw);
    let Some(active) = index::resolve_activation(&materialized, &inventory)? else {
        let checkpoint = materialized.clone();
        return Ok(MaterializedProjectVariants {
            full: materialized,
            checkpoint,
            process_variant_indices: vec![0],
            diagnostics: Vec::new(),
        });
    };

    let process_indices = if active.extruders {
        // PrintApply.cpp:1423-1427: variant one shrinks the id/variant metadata,
        // so resolve and materialize the stride-two values first.
        let printer_indices =
            index::resolve_printer_indices_for_variant_two(&materialized, &active.variants);
        printer::materialize_variant_two(&mut materialized, &printer_indices)?;

        let printer_indices = index::resolve_printer_indices(&materialized, &active.variants)?;
        printer::materialize_variant_one(&mut materialized, &printer_indices)?;

        index::ensure_process_variant_columns(&mut materialized);
        let process_indices = index::resolve_process_indices(&materialized, &active.variants)?;
        process::materialize(&mut materialized, &process_indices)?;
        process_indices
    } else {
        // PrintApply.cpp:1431-1432
        vec![0]
    };

    // PrintApply.cpp:1165-1172 preserves this post-printer/process snapshot
    // before the multiple-filament variant materialization below.
    let checkpoint = materialized.clone();
    let filament_indices =
        index::resolve_filament_indices(source, &filament_map, &active.variants)?;
    filament::materialize(&mut materialized, &checkpoint, &filament_indices);
    remap_filament_self_index(&mut materialized, &checkpoint, &filament_indices);
    // PrintApply.cpp:1454: the applied config reports the first block once.
    let diagnostics = filament_variant_diagnostics(raw, &filament_indices);
    Ok(MaterializedProjectVariants {
        full: materialized,
        checkpoint,
        process_variant_indices: process_indices,
        diagnostics,
    })
}

pub(crate) fn refresh_filament_map(
    checkpoint: &ProjectSettings,
    filament_map: &OrcaInts,
    current: &ProjectSettings,
    raw: &ProjectSettingsRaw,
) -> Result<ProjectConfigViews, SliceError> {
    refresh_filament_variants(
        checkpoint,
        filament_map,
        current,
        raw,
        &NozzleInventory::read(raw),
    )
}

pub(crate) fn refresh_filament_variants(
    checkpoint: &ProjectSettings,
    filament_map: &OrcaInts,
    current: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    inventory: &NozzleInventory,
) -> Result<ProjectConfigViews, SliceError> {
    // Print.cpp:3171-3175 assigns the recommendation without CLI-entry growth.
    let filament_map = filament_map.clone();
    let mut refreshed = current.clone();
    refreshed.project.gcode.filament_map = filament_map.clone();
    let mut diagnostics = Vec::new();
    if let Some(active) = index::resolve_activation(checkpoint, inventory)? {
        let filament_indices =
            index::resolve_filament_indices(checkpoint, &filament_map, &active.variants)?;
        // Print.cpp:3174-3195: select from the saved full config, then apply
        // only filament_options_with_variant to m_config, not process options.
        filament::materialize(&mut refreshed, checkpoint, &filament_indices);
        remap_filament_self_index(&mut refreshed, checkpoint, &filament_indices);
        // Print.cpp:4661-4731: the grouping write-back repeats the variant-column
        // report on the refreshed config.
        diagnostics = filament_variant_diagnostics(raw, &filament_indices);
    }
    // Print.cpp:3193-3195 applies the newly computed retract overrides last.
    let mut views =
        crate::options::project_config_views::resolve_project_config_views(refreshed, raw)?;
    views.saved_diagnostics = diagnostics;
    Ok(views)
}

// Print.cpp:5008-5015,5153-5155: without a layered grouping producer,
// the nozzle config index is the mapped physical extruder, not a variant search.
// Layered/dynamic multi-nozzle grouping remains outside this rewrite slice.
pub(crate) fn mapped_extruder_id(settings: &ProjectSettings, filament: usize) -> usize {
    let heads = settings.project.print.nozzle_diameter.0.len();
    settings
        .project
        .gcode
        .filament_map
        .0
        .get(filament)
        .and_then(|id| id.0.checked_sub(1))
        .and_then(|slot| usize::try_from(slot).ok())
        .filter(|&slot| slot < heads)
        .unwrap_or(0)
}

// PrintObject.cpp:4363-4374; PrintConfig.cpp:11421-11429; Config.hpp:612-629.
// Non-nil singletons broadcast. Nil/out-of-range source columns retain the target.
pub(in crate::options) fn apply_nullable_vector<T: Clone>(
    target: &mut Vec<Nullable<T>>,
    source: &[Nullable<T>],
    indices: &[usize],
) {
    if indices.is_empty() {
        target.clear();
        target.extend_from_slice(source);
        return;
    }
    target.resize(indices.len(), source[0].clone());
    let broadcast = source.len() == 1 && !matches!(source[0], Nullable::Nil);
    for (value, &index) in target.iter_mut().zip(indices) {
        let index = if broadcast { 0 } else { index };
        if let Some(selected @ Nullable::Value(_)) = source.get(index) {
            value.clone_from(selected);
        }
    }
}

// PrintObject.cpp:4366-4375; Config.hpp:612-629.
// Plain-vector sibling: singletons broadcast, other shapes read the
// source column each slot names; out-of-range columns retain the
// filled or existing target value.
pub(in crate::options) fn apply_plain_vector<T: Clone>(
    target: &mut Vec<T>,
    source: &[T],
    indices: &[usize],
) {
    if indices.is_empty() {
        target.clear();
        target.extend_from_slice(source);
        return;
    }
    target.resize(indices.len(), source[0].clone());
    let broadcast = source.len() == 1;
    for (value, &index) in target.iter_mut().zip(indices) {
        let index = if broadcast { 0 } else { index };
        if let Some(selected) = source.get(index) {
            value.clone_from(selected);
        }
    }
}

fn expanded_filament_map(source: &ProjectSettings, map: &OrcaInts) -> OrcaInts {
    let mut expanded = map.clone();
    normalize_cli_filament_map(
        &mut expanded,
        source.filament.gcode.filament_diameter.0.len(),
        source.project.print.nozzle_diameter.0.len() == 1,
    );
    expanded
}

// OrcaSlicer.cpp:6973–6980 normalizes the overlaid map before Print::apply.
pub(crate) fn normalize_cli_filament_map(
    map: &mut OrcaInts,
    filament_count: usize,
    single_head: bool,
) {
    if map.0.len() < filament_count {
        map.0.resize(filament_count, OrcaInt(1));
    }
    if single_head {
        for value in map.0.iter_mut().take(filament_count) {
            *value = OrcaInt(1);
        }
    }
}

// OrcaSlicer 2.5.0 PrintConfig.cpp:11954-11962 remaps IDs last with get_at;
// Config.hpp:676-680 reuses the first ID for an index beyond the list length.
fn remap_filament_self_index(
    settings: &mut ProjectSettings,
    source: &ProjectSettings,
    indices: &[usize],
) {
    let ids = &source.project.preset.filament_self_index.0;
    let Some(first) = ids.first() else {
        return;
    };
    settings.project.preset.filament_self_index = OrcaInts(
        indices
            .iter()
            .map(|&index| *ids.get(index).unwrap_or(first))
            .collect(),
    );
}

/// `PrintConfig.cpp:11860-11976`: every missing or empty filament variant
/// option and every out-of-range slot warning in set order.
fn filament_variant_diagnostics(
    raw: &ProjectSettingsRaw,
    indices: &[usize],
) -> Vec<crate::SavedProjectDiagnostic> {
    let keys: std::collections::BTreeSet<_> =
        crate::options::registry::filament_options_with_variant()
            .iter()
            .copied()
            .filter(|key| *key != "filament_self_index")
            .collect();
    let max_self = (0..raw.decoded_vector_len("filament_self_index"))
        .filter_map(|index| {
            raw.get("filament_self_index")
                .and_then(|value| value.element(index))
                .and_then(|item| item.token())
                .and_then(|token| token.parse::<usize>().ok())
        })
        .max()
        .unwrap_or(0);
    let filament_count = raw.decoded_vector_len("filament_map").max(max_self);
    let variant_columns = raw.decoded_vector_len("filament_self_index");
    let mut events = Vec::new();
    for key in keys {
        let definition = crate::options::registry::option_definition(key);
        let static_member = definition.is_some_and(|definition| definition.full_config_default);
        let len = match raw.get(key) {
            Some(value) if value.len() > 0 => value.len(),
            Some(_) => {
                // PrintConfig.cpp:11874-11876 gives an empty vector with a
                // registered default one entry per filament before gathering.
                if definition.is_some_and(|definition| !definition.default_value.is_empty()) {
                    filament_count
                } else {
                    events.push(crate::SavedProjectDiagnostic::PrinterVariantOptionMissing { key });
                    continue;
                }
            }
            None if static_member => {
                // OrcaSlicer.cpp:4250-4256 installs the static FullPrintConfig
                // member; the CLI-sized variant columns cover every slot.
                variant_columns.max(indices.len()).max(1)
            }
            None => {
                events.push(crate::SavedProjectDiagnostic::PrinterVariantOptionMissing { key });
                continue;
            }
        };
        for &slot in indices {
            if slot >= len {
                events.push(
                    crate::SavedProjectDiagnostic::PrinterVariantOptionOutOfRange { key, slot },
                );
            }
        }
    }
    events
}
