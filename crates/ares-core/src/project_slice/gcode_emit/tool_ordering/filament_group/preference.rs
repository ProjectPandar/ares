//! ToolOrdering.cpp:1682–1745,1803–1812 and FilamentGroup.cpp:381–389:
//! master-extruder preference and the Bowden support-only grouping reward.
use super::{FilamentUsageType, context::Context};

// ToolOrdering.cpp:1682–1745,1842–1856: without loaded filaments, the
// master-preferred candidate wins the tie against the original grouping.
pub(crate) fn apply_master_extruder_preference(context: &Context, result: &mut [usize]) {
    let mut nozzles = [Vec::new(), Vec::new()];
    for nozzle in &context.nozzle_groups {
        nozzles[nozzle.extruder].push(nozzle.group_id);
    }
    if nozzles.iter().any(Vec::is_empty) {
        return;
    }
    let mut occupancy = [0; 2];
    for &id in &context.used {
        occupancy[context.nozzle_groups[result[id]].extruder] += 1;
    }
    let Some(master) = context.master.filter(|&master| master < 2) else {
        return;
    };
    let other = 1 - master;
    let printable_swap = context.used.iter().all(|&id| {
        let head = context.nozzle_groups[result[id]].extruder;
        !context.limits[1 - head].contains(&id)
    });
    let size_ok = |counts: [usize; 2]| (0..2).all(|head| counts[head] <= context.capacity[head]);
    let capacity_swap = !size_ok(occupancy) || size_ok([occupancy[1], occupancy[0]]);
    // ToolOrdering.cpp:1803-1812: keep a support-only filament on Bowden.
    let holds_preferred_support = |head: usize| {
        context.prefer_non_model.get(head) == Some(&true)
            && context.used.iter().any(|&id| {
                context.nozzle_groups[result[id]].extruder == head
                    && context.usage_types.get(id) == Some(&FilamentUsageType::SupportOnly)
            })
    };
    if occupancy[other] > occupancy[master]
        && !holds_preferred_support(master)
        && !holds_preferred_support(other)
        && printable_swap
        && capacity_swap
    {
        let mut next = [0; 2];
        for &id in &context.used {
            let head = 1 - context.nozzle_groups[result[id]].extruder;
            let groups = &nozzles[head];
            result[id] = groups[next[head] % groups.len()];
            next[head] += 1;
        }
    }
}

/// FilamentGroup.cpp:381-389: +100 for EVERY SupportOnly filament in a group
/// whose group number is marked preferred (`prefer_non_model_filament[g]`).
pub(super) fn support_preference_reward(context: &Context, map: &[usize]) -> usize {
    let mut reward = 0;
    for (group, _) in context.nozzle_groups.iter().enumerate() {
        if context.prefer_non_model.get(group) != Some(&true) {
            continue;
        }
        for &id in &context.used {
            let support_only = map[id] == group
                && context.usage_types.get(id) == Some(&FilamentUsageType::SupportOnly);
            reward += usize::from(support_only) * 100;
        }
    }
    reward
}
