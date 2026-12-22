//! `ToolOrdering.cpp:1975–2080`: nozzle-state refinement via min-cost matching.

use std::collections::{BTreeMap, BTreeSet};

use super::super::context::Context;
use super::super::flow::{FlowLimits, MinFlushFlowSolver};
use crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult;

fn unplaceable(context: &Context, filament: usize) -> Vec<usize> {
    context
        .nozzle_groups
        .iter()
        .filter(|nozzle| {
            context.limits[nozzle.extruder].contains(&filament)
                || context.volume_limits[filament].contains(&nozzle.volume)
        })
        .map(|nozzle| nozzle.group_id)
        .collect()
}

fn flush_cost(context: &Context, extruder: usize, u_fils: &[usize], v_fil: usize) -> f32 {
    if u_fils.is_empty() {
        return 0.0;
    }
    u_fils
        .iter()
        .map(|&u_fil| context.matrices[extruder][u_fil][v_fil])
        .sum::<f32>()
        / u_fils.len() as f32
}

fn nozzle_cost(context: &Context, ext_id: usize, u_fils: &[usize], v_fil: Option<i32>) -> f32 {
    match v_fil {
        None => 0.0,
        Some(fil) if fil < 0 || fil as usize >= context.total => 0.0,
        Some(fil) if u_fils.contains(&(fil as usize)) => -1.0,
        Some(fil) => flush_cost(context, ext_id, u_fils, fil as usize),
    }
}

pub(super) fn refine(
    context: &Context,
    group_result: &LayeredNozzleGroupResult,
    nozzles_state: &BTreeMap<i32, i32>,
) -> LayeredNozzleGroupResult {
    let fils = group_result.used_filaments().to_vec();
    let fil_noz_map = group_result.layer_map(0);
    let mut nozzle_fils = vec![Vec::<usize>::new(); context.nozzle_groups.len()];
    for &fil in &fils {
        if let Some(&nozzle) = fil_noz_map.get(fil)
            && let Some(index) = usize::try_from(nozzle).ok()
            && index < nozzle_fils.len()
        {
            nozzle_fils[index].push(fil);
        }
    }
    let mut fil_unplaceable = BTreeMap::<usize, BTreeSet<usize>>::new();
    for &fil in &fils {
        fil_unplaceable.insert(fil, unplaceable(context, fil).into_iter().collect());
    }

    let mut extruder_nozzles = BTreeMap::<usize, Vec<usize>>::new();
    for nozzle in &context.nozzle_groups {
        extruder_nozzles
            .entry(nozzle.extruder)
            .or_default()
            .push(nozzle.group_id);
    }
    let build_costs = |ext_id: usize, ext_nozzles: &[usize]| {
        let mut global_to_local = BTreeMap::new();
        for (local, &nozzle) in ext_nozzles.iter().enumerate() {
            global_to_local.insert(nozzle, local);
        }
        let mut cost_matrix = vec![vec![f32::MAX; ext_nozzles.len()]; ext_nozzles.len()];
        let mut uv_unlink_limits = BTreeMap::<usize, Vec<usize>>::new();
        for (local_u, &u_node) in ext_nozzles.iter().enumerate() {
            let u_fils = &nozzle_fils[u_node];
            let unlink = u_fils
                .iter()
                .filter_map(|fil| fil_unplaceable.get(fil))
                .flatten()
                .filter_map(|nozzle| global_to_local.get(nozzle).copied())
                .collect::<BTreeSet<_>>();
            let unlink = unlink.into_iter().collect::<Vec<_>>();
            for local_v in (0..ext_nozzles.len()).filter(|local_v| !unlink.contains(local_v)) {
                let v_node = ext_nozzles[local_v] as i32;
                cost_matrix[local_u][local_v] =
                    nozzle_cost(context, ext_id, u_fils, nozzles_state.get(&v_node).copied());
            }
            uv_unlink_limits.insert(local_u, unlink);
        }
        (cost_matrix, uv_unlink_limits)
    };
    let mut global_uv_match = BTreeMap::<i32, i32>::new();
    for (ext_id, ext_nozzles) in extruder_nozzles {
        if ext_nozzles.is_empty() {
            continue;
        }
        let (cost_matrix, uv_unlink_limits) = build_costs(ext_id, &ext_nozzles);
        let u_nodes = (0..ext_nozzles.len() as i32).collect::<Vec<_>>();
        let v_nodes = u_nodes.clone();
        let link = BTreeMap::new();
        let mut solver = MinFlushFlowSolver::new(
            &cost_matrix,
            &u_nodes,
            &v_nodes,
            FlowLimits {
                link: &link,
                unlink: &uv_unlink_limits,
                u_capacity: &[],
                v_capacity: &[],
                group_capacity: &[],
            },
        );
        let local_match = solver.solve();
        for (local_u, &global_u) in ext_nozzles.iter().enumerate() {
            let Some(&local_v) = local_match.get(local_u) else {
                continue;
            };
            if local_v < 0 || local_v as usize >= ext_nozzles.len() {
                continue;
            }
            let global_v = ext_nozzles[local_v as usize] as i32;
            global_uv_match.insert(global_u as i32, global_v);
        }
    }

    let mut new_map = group_result.layer_map(-1).to_vec();
    for &fil in &fils {
        let Some(&original) = new_map.get(fil) else {
            continue;
        };
        if let Some(&mapped) = global_uv_match.get(&original) {
            new_map[fil] = mapped;
        }
    }
    LayeredNozzleGroupResult::single(new_map, &context.nozzle_groups, &fils)
        .unwrap_or_else(|| group_result.clone())
}
