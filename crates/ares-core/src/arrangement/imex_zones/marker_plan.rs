//! `GCodeViewer::resolve_imex_marker_plan` (`GCodeViewer.cpp:1976-2182`): the preview
//! secondary-carriage plan for the active plate mode. The geometry is a direct port of the
//! pinned function; each carriage also carries the filament slot `resolve_filament_for_head`
//! resolves for its head (or `None` when unprintable).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::helpers::{
    ImexMirrorAxis, ImexRole, find_imex_mode_active_tools, group_imex_active_tools_by_gantry,
    imex_mirror_axis_for, resolve_filament_for_head,
};
use super::{IMEX_PRIMARY_MODE, compute_imex_zone_layout};
use crate::DynamicPrintConfig;
use crate::OrcaInt;
use crate::arrangement::imex::BoundingBoxf;

/// One secondary carriage (`GCodeViewer::ImexMarkerPlan::Carriage`, `GCodeViewer.hpp:256-265`)
/// with its resolved 1-based filament slot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexMarkerCarriage {
    pub phys_head: i32,
    /// 1-based filament slot whose colour the marker/box draws; `None` for the unprintable colour.
    pub filament: Option<i32>,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub x_term: f64,
    pub y_term: f64,
    pub box_offset_x: f64,
    pub box_offset_y: f64,
}

/// `GCodeViewer::ImexMarkerPlan` (`GCodeViewer.hpp:250-272`): the primary carriage and its
/// secondary carriages, in marker order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexMarkerPlan {
    pub carriages: Vec<ImexMarkerCarriage>,
    pub pri_head: i32,
    /// 1-based filament slot for the primary head; `None` for the unprintable colour.
    pub pri_filament: Option<i32>,
    pub pri_box_offset_x: f64,
    pub pri_box_offset_y: f64,
    pub box_wx: f64,
    pub box_wy: f64,
}

impl Default for ImexMarkerPlan {
    fn default() -> Self {
        Self {
            carriages: Vec::new(),
            pri_head: -1,
            pri_filament: None,
            pri_box_offset_x: 0.0,
            pri_box_offset_y: 0.0,
            box_wx: 0.0,
            box_wy: 0.0,
        }
    }
}

/// Inputs of `resolve_imex_marker_plan`: the printer config, the resolved plate mode, the
/// plate's XY extents and the plate head map/effective physical extruder map for the slots.
pub struct ImexMarkerInput<'a> {
    pub printer_cfg: &'a DynamicPrintConfig,
    pub mode: &'a str,
    pub bed_extents: BoundingBoxf,
    pub plate_map: &'a BTreeMap<i32, i32>,
    pub pem: &'a [OrcaInt],
}

fn filament_slot(plate_map: &BTreeMap<i32, i32>, pem: &[OrcaInt], head: i32) -> Option<i32> {
    resolve_filament_for_head(plate_map, pem, head).map(|slot| slot as i32 + 1)
}

fn zone0_center(bed_extents: BoundingBoxf, centers: &BTreeMap<i32, [f64; 2]>) -> [f64; 2] {
    if centers.is_empty() {
        return [
            0.5 * (bed_extents.min[0] + bed_extents.max[0]),
            0.5 * (bed_extents.min[1] + bed_extents.max[1]),
        ];
    }
    let mut center = *centers.values().next().expect("non-empty centers");
    for value in centers.values() {
        center[0] = center[0].min(value[0]);
        center[1] = center[1].min(value[1]);
    }
    center
}

fn add_secondary(
    (sec_tool_ids, sec_tool_roles, sec_aggregated): (
        &mut Vec<i32>,
        &mut BTreeMap<i32, ImexRole>,
        &mut BTreeSet<i32>,
    ),
    (phys_idx, role, aggregated): (i32, ImexRole, bool),
    pri_tool: i32,
) {
    if phys_idx < 0 || phys_idx == pri_tool {
        return;
    }
    match role {
        ImexRole::Copy | ImexRole::Mirror => {}
        ImexRole::Primary | ImexRole::Span => return,
    }
    sec_tool_roles.insert(phys_idx, role);
    sec_tool_ids.push(phys_idx);
    if aggregated {
        sec_aggregated.insert(phys_idx);
    }
}

/// `GCodeViewer::resolve_imex_marker_plan` (`GCodeViewer.cpp:1976-2182`).
pub fn resolve_imex_marker_plan(input: ImexMarkerInput<'_>) -> ImexMarkerPlan {
    let ImexMarkerInput {
        printer_cfg,
        mode,
        bed_extents,
        plate_map,
        pem,
    } = input;
    let mut plan = ImexMarkerPlan::default();
    if printer_cfg.option("imex_firmware_managed_zones").bool() {
        return plan;
    }
    if mode.is_empty() || mode == IMEX_PRIMARY_MODE {
        return plan;
    }
    let tools_per_gantry = (printer_cfg.option("imex_tools_per_gantry").int() as i32).max(1);
    plan.box_wx = f64::from(printer_cfg.option("imex_nozzle_clearance_x").float() as f32);
    plan.box_wy = f64::from(printer_cfg.option("imex_nozzle_clearance_y").float() as f32);

    let entry = find_imex_mode_active_tools(printer_cfg, mode);
    let grouping = group_imex_active_tools_by_gantry(&entry, tools_per_gantry);
    let pri_tool = grouping.primary_phys;
    let mut sec_tool_ids = Vec::new();
    let mut sec_tool_roles = BTreeMap::new();
    let mut sec_aggregated = BTreeSet::new();
    for group in &grouping.groups {
        if group.aggregate && group.gantry_index != grouping.primary_gantry {
            add_secondary(
                (&mut sec_tool_ids, &mut sec_tool_roles, &mut sec_aggregated),
                (group.representative_phys, group.representative_role, true),
                pri_tool,
            );
        } else {
            for &(phys_idx, role) in &group.tools {
                add_secondary(
                    (&mut sec_tool_ids, &mut sec_tool_roles, &mut sec_aggregated),
                    (phys_idx, role, false),
                    pri_tool,
                );
            }
        }
    }
    if sec_tool_ids.is_empty() {
        return plan;
    }

    let layout = compute_imex_zone_layout(printer_cfg, mode, "", bed_extents);
    let zone0 = zone0_center(bed_extents, &layout.head_zone_centers);
    let zone_center_of = |head: i32| {
        layout
            .head_zone_centers
            .get(&head)
            .copied()
            .unwrap_or(zone0)
    };
    let pri_center = zone_center_of(pri_tool);
    let sec_center_of = |head: i32| {
        let mut center = zone_center_of(head);
        if sec_aggregated.contains(&head) {
            center[0] = pri_center[0];
        }
        center
    };

    plan.pri_box_offset_x = if pri_center[0] <= zone0[0] {
        0.0
    } else {
        -plan.box_wx
    };
    plan.pri_box_offset_y = -plan.box_wy;
    for &sec_tool in &sec_tool_ids {
        let center = sec_center_of(sec_tool);
        if center[0] > pri_center[0] {
            plan.pri_box_offset_x = 0.0;
        } else if center[0] < pri_center[0] {
            plan.pri_box_offset_x = -plan.box_wx;
        }
        if center[1] > pri_center[1] {
            plan.pri_box_offset_y = 0.0;
        } else if center[1] < pri_center[1] {
            plan.pri_box_offset_y = -plan.box_wy;
        }
    }

    plan.pri_head = pri_tool;
    plan.pri_filament = filament_slot(plate_map, pem, pri_tool);
    plan.carriages.reserve(sec_tool_ids.len());
    for sec_tool in sec_tool_ids {
        let sec_center = sec_center_of(sec_tool);
        let sec_role = sec_tool_roles[&sec_tool];
        let is_mirror = sec_role == ImexRole::Mirror;
        let cross_gantry =
            imex_mirror_axis_for(pri_tool, sec_tool, tools_per_gantry) == ImexMirrorAxis::Y;
        let mirror_x = is_mirror && !cross_gantry;
        let mirror_y = is_mirror && cross_gantry;
        let x_term = if mirror_x {
            (sec_center[0] + pri_center[0]) as f32
        } else {
            (sec_center[0] - pri_center[0]) as f32
        };
        let y_term = if mirror_y {
            (sec_center[1] + pri_center[1]) as f32
        } else {
            (sec_center[1] - pri_center[1]) as f32
        };
        let box_offset_x = if is_mirror && !cross_gantry {
            if sec_center[0] > pri_center[0] {
                -plan.box_wx
            } else if sec_center[0] < pri_center[0] {
                0.0
            } else {
                plan.pri_box_offset_x
            }
        } else {
            plan.pri_box_offset_x
        };
        let box_offset_y = if sec_center[1] > pri_center[1] {
            -plan.box_wy
        } else if sec_center[1] < pri_center[1] {
            0.0
        } else {
            plan.pri_box_offset_y
        };
        plan.carriages.push(ImexMarkerCarriage {
            phys_head: sec_tool,
            filament: filament_slot(plate_map, pem, sec_tool),
            mirror_x,
            mirror_y,
            x_term: f64::from(x_term),
            y_term: f64::from(y_term),
            box_offset_x,
            box_offset_y,
        });
    }
    plan
}
