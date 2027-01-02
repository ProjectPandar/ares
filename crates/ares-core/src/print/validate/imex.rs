use std::collections::BTreeSet;

use crate::{
    ObjectRef, OrcaInt, WarningLink,
    arrangement::imex_zones::{
        IMEX_PRIMARY_MODE, ImexRole, imex_primary_tool_for_mode, parse_imex_active_tools,
    },
    project::{
        Project, effective_config::types::BoundedResolvedProjectConfig,
        raw_settings::ProjectSettingsRaw,
    },
};

pub(super) struct BlockReason {
    pub(super) message: String,
    pub(super) link: Option<WarningLink>,
}

/// `PartPlate::has_imex_multimaterial_conflict` (`PartPlate.cpp:1267-1324`): the effective
/// mode's conflict test, using the unexpanded plate filaments and the same
/// `imex_multicolor_block_reason` rule as `Print::validate`.
pub(crate) fn has_imex_multimaterial_conflict(
    printer: &crate::options::PrinterGCodeSourceOptions,
    mixed: Option<&crate::project::raw_settings::RawConfigValue>,
    used: &[usize],
    mode: &str,
) -> bool {
    if !printer.is_imex.0 || mode.is_empty() || mode == IMEX_PRIMARY_MODE {
        return false;
    }
    if used.iter().any(|&slot| {
        mixed
            .and_then(|flags| flags.element(slot))
            .and_then(|flag| flag.token())
            .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
    }) {
        return true;
    }
    let roster = crate::arrangement::imex_zones::find_active_tools(
        &printer.imex_mode_names.0,
        &printer.imex_mode_active_tools.0,
        mode,
    );
    let primary = imex_primary_tool_for_mode(&roster);
    let map = &printer.physical_extruder_map.0;
    !multicolor_block_reason(
        roster.as_str(),
        primary,
        printer.imex_tools_per_gantry.0,
        used,
        map,
    )
    .unwrap_or_default()
    .is_empty()
}

// Print.cpp:2013–2137 uses the first print object's mode and Print::extruders(true).
pub(super) fn block_reason(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    raw: &ProjectSettingsRaw,
) -> Option<BlockReason> {
    let printer = &resolved.views.full.printer.gcode;
    if !printer.is_imex.0 {
        return None;
    }
    let mode = resolved
        .objects
        .first()?
        .object
        .imex_parallel_mode
        .0
        .as_str();
    if mode.is_empty() || mode == IMEX_PRIMARY_MODE {
        return None;
    }
    let used = &resolved.usage.supported_used_filaments;
    let first_link = resolved.objects.first().map(|object| {
        WarningLink::object(ObjectRef::from_object(
            &project.objects()[object.source_object_index],
        ))
    });
    let mixed = raw.get("filament_is_mixed");
    if used.iter().any(|&slot| {
        mixed
            .and_then(|flags| flags.element(slot))
            .and_then(|flag| flag.token())
            .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
    }) {
        return Some(BlockReason {
            message: "Mixed filaments are not supported in IDEX/IQEX parallel modes. Switch this plate to Primary mode.".to_owned(),
            link: first_link,
        });
    }

    let roster = printer
        .imex_mode_names
        .0
        .iter()
        .position(|name| name == mode)
        .and_then(|row| printer.imex_mode_active_tools.0.get(row))
        .map_or("", String::as_str);
    let primary = imex_primary_tool_for_mode(roster);
    let map = &printer.physical_extruder_map.0;
    let routed: BTreeSet<_> = used
        .iter()
        .filter_map(|&slot| map.get(slot).map(|tool| tool.0))
        .collect();
    if used.len() > 1
        && let Some(reason) =
            multicolor_block_reason(roster, primary, printer.imex_tools_per_gantry.0, used, map)
    {
        return Some(BlockReason {
            message: reason,
            link: None,
        });
    }
    if primary < 0 || map.is_empty() || routed.contains(&primary) {
        return None;
    }
    let message = if routed.is_empty() {
        let primary = primary + 1;
        format!(
            "IDEX/IQEX mode \"{mode}\" prints with T{primary}, but none of this plate's filaments are on a configured tool. Assign a filament loaded on T{primary}, or switch this plate to Primary mode."
        )
    } else {
        let routed = tool_list(&routed, ", ");
        let primary = primary + 1;
        format!(
            "IDEX/IQEX mode \"{mode}\" prints with T{primary}, but this plate's filaments are on {routed}. Assign a filament loaded on T{primary}, or switch this plate to Primary mode."
        )
    };
    Some(BlockReason {
        message,
        link: first_link,
    })
}

// IMEXHelpers.cpp:131–213 checks gantry topology before routing each colour.
fn multicolor_block_reason(
    roster: &str,
    primary: i32,
    tools_per_gantry: i32,
    used: &[usize],
    map: &[OrcaInt],
) -> Option<String> {
    if used.len() <= 1 {
        return None;
    }
    if !map.is_empty() {
        let mut seen = BTreeSet::new();
        for &filament in used {
            if filament >= map.len() {
                continue;
            }
            if !seen.insert(map[filament].0) {
                return Some("Multi-color prints in IDEX/IQEX parallel modes require each filament to have its own dedicated physical extruder. Two or more of the active filaments are routed to the same physical head via the printer's physical extruder map (an MMU/AFC manifold), which the slaved gantry cannot follow.".to_owned());
            }
        }
    }
    if primary < 0 {
        return Some("The active IDEX/IQEX mode does not define a primary tool, so multi-color printing cannot be scheduled. Open the printer settings IDEX/IQEX Modes editor and assign a Primary role to one tool.".to_owned());
    }
    let tools_per_gantry = tools_per_gantry.max(1);
    let primary_gantry = primary / tools_per_gantry;
    let mut gantries = BTreeSet::new();
    let mut span = BTreeSet::new();
    for (tool, role) in parse_imex_active_tools(roster) {
        let gantry = tool / tools_per_gantry;
        gantries.insert(gantry);
        if gantry == primary_gantry && role == ImexRole::Span {
            span.insert(tool);
        }
    }
    if gantries.len() < 2 {
        return Some("Multi-color in this mode isn't a parallel-print scenario — all of the active tools sit on a single gantry, so there's no second gantry being copied or mirrored to. Switch the plate to Primary mode for multi-color printing on a single gantry, or define an IDEX/IQEX mode that includes tools on a second gantry.".to_owned());
    }
    if span.is_empty() {
        return Some("Multi-color prints in IDEX/IQEX parallel modes require a Span tool on the primary's gantry — without one, the mode doesn't declare a within-gantry multicolor partner. Either reduce the print to a single filament, switch to Primary mode, or open the printer settings IDEX/IQEX Modes editor and mark a tool on the primary's gantry as Span.".to_owned());
    }
    let mut color_heads = span;
    color_heads.insert(primary);
    for &slot in used {
        let physical = if map.is_empty() {
            i32::try_from(slot).ok()
        } else {
            map.get(slot).map(|head| head.0).filter(|&head| head >= 0)
        };
        if physical.is_some_and(|head| color_heads.contains(&head)) {
            continue;
        }
        let tools = tool_list(&color_heads, "/");
        let filament = slot as u64 + 1;
        let route = physical.map_or_else(
            || "isn't routed to any tool".to_owned(),
            |head| format!("is routed to T{}", head + 1),
        );
        return Some(format!(
            "In this Span mode, colors are printed only by {tools}, but filament {filament} {route}. Use filaments routed to {tools}, or switch this plate to Primary mode."
        ));
    }
    None
}

fn tool_list(tools: &BTreeSet<i32>, separator: &str) -> String {
    tools
        .iter()
        .map(|tool| format!("T{}", tool + 1))
        .collect::<Vec<_>>()
        .join(separator)
}
