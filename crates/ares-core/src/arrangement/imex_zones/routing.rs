//! `imex_resolve_routing` (`IMEXHelpers.cpp:472-512`).

use super::IMEX_PRIMARY_MODE;
use super::helpers::{find_active_tools, imex_primary_tool_for_mode, parse_imex_active_tools};
use crate::OrcaInt;
use crate::options::PrinterGCodeSourceOptions;

/// `ImexRole` imported through the sibling helper.
use super::helpers::ImexRole;

/// `ImexRouting` (`IMEXHelpers.hpp:465-492`).
#[derive(Clone, Debug)]
pub(crate) struct ImexRouting {
    pub tools: Vec<(i32, ImexRole)>,
    pub primary_phys: i32,
    pub primary_logical: i32,
    pub routed_heads: Vec<i32>,
}

fn imex_primary_logical_from_objects(
    used_slots_1b: &[i32],
    pem: &[OrcaInt],
    primary_physical: i32,
) -> i32 {
    if pem.is_empty() {
        return -1;
    }
    for &slot_1b in used_slots_1b {
        let slot_0b = slot_1b - 1;
        if slot_0b >= 0
            && (slot_0b as usize) < pem.len()
            && pem[slot_0b as usize].0 == primary_physical
        {
            return slot_0b;
        }
    }
    -1
}

/// `imex_resolve_routing` (`IMEXHelpers.cpp:472-512`): the active roster, declared primary,
/// the primary's logical filament and the physical heads the plate's used filaments reach.
pub(crate) fn imex_resolve_routing(
    printer: &PrinterGCodeSourceOptions,
    parallel_mode: &str,
    used_slots_1b: &[i32],
    pem: &[OrcaInt],
) -> ImexRouting {
    let mut out = ImexRouting {
        tools: Vec::new(),
        primary_phys: -1,
        primary_logical: -1,
        routed_heads: Vec::new(),
    };
    if parallel_mode.is_empty() || parallel_mode == IMEX_PRIMARY_MODE {
        return out;
    }
    let active_tools = find_active_tools(
        &printer.imex_mode_names.0,
        &printer.imex_mode_active_tools.0,
        parallel_mode,
    );
    out.tools = parse_imex_active_tools(&active_tools);
    out.primary_phys = imex_primary_tool_for_mode(&active_tools);
    if out.primary_phys >= 0 {
        out.primary_logical =
            imex_primary_logical_from_objects(used_slots_1b, pem, out.primary_phys);
    }
    for &slot_1b in used_slots_1b {
        let slot_0b = slot_1b - 1;
        if slot_0b >= 0 && (slot_0b as usize) < pem.len() {
            out.routed_heads.push(pem[slot_0b as usize].0);
        }
    }
    out.routed_heads.sort_unstable();
    out.routed_heads.dedup();
    out
}
