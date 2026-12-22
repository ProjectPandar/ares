//! Final2.5 FilamentGroup.cpp:245–414,472–495,571–623,1313–1329.
use super::{context::Context, sequence};
use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;
use std::collections::{BTreeMap, BTreeSet};

mod manual;
mod select_best;
pub(super) use manual::solve as solve_manual;
pub(super) use select_best::select_best_group_for_ams;

#[derive(Clone)]
pub(super) struct Remembered {
    pub(super) labels: Vec<usize>,
    pub(super) score: f64,
    pub(super) preference: usize,
}

impl Remembered {
    fn worse_than(&self, other: &Self) -> bool {
        self.preference < other.preference
            || (self.preference == other.preference && self.score > other.score)
    }
}

// std::priority_queue<MemoryedGroup, vector<MemoryedGroup>, greater<MemoryedGroup>>.
// Preserve libstdc++ push/pop equal-key traversal rather than adding a map/serial tie-break.
#[derive(Default)]
pub(super) struct Memory(Vec<Remembered>);

impl Memory {
    pub(super) fn push(&mut self, item: Remembered) {
        self.0.push(item);
        let mut hole = self.0.len() - 1;
        while hole > 0 {
            let parent = (hole - 1) / 2;
            if !self.0[parent].worse_than(&self.0[hole]) {
                break;
            }
            self.0.swap(parent, hole);
            hole = parent;
        }
    }

    pub(super) fn pop(&mut self) -> Option<Remembered> {
        let value = self.0.pop()?;
        if self.0.is_empty() {
            return Some(value);
        }
        let result = std::mem::replace(&mut self.0[0], value);
        let value = self.0[0].clone();
        let mut hole = 0;
        while 2 * hole + 1 < self.0.len() {
            let left = 2 * hole + 1;
            let right = left + 1;
            let child = if right < self.0.len() && !self.0[right].worse_than(&self.0[left]) {
                right
            } else {
                left
            };
            self.0[hole] = self.0[child].clone();
            hole = child;
        }
        self.0[hole] = value;
        while hole > 0 {
            let parent = (hole - 1) / 2;
            if !self.0[parent].worse_than(&self.0[hole]) {
                break;
            }
            self.0.swap(parent, hole);
            hole = parent;
        }
        Some(result)
    }

    pub(super) fn remember(&mut self, item: Remembered, one_change_budget: f64) {
        let Some(best) = self.0.first() else {
            self.push(item);
            return;
        };
        if best.preference > item.preference {
            return;
        }
        if best.preference < item.preference {
            self.0.clear();
            self.push(item);
            return;
        }
        let acceptable = |candidate: &Remembered, best: &Remembered| {
            let tolerance = (10.0_f64 * 6.0)
                .max(one_change_budget * 5.0)
                .max(best.score * 0.01);
            (candidate.score - best.score).abs() <= tolerance
        };
        if best.score <= item.score {
            if acceptable(&item, best) {
                self.push(item);
            }
            return;
        }
        let mut replacement = Self::default();
        replacement.push(item.clone());
        while let Some(old) = self.pop() {
            if acceptable(&old, &item) {
                replacement.push(old);
            }
        }
        *self = replacement;
    }
}

fn nozzle_hash(volume: i32, head: usize, loaded_filament: i32) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    for value in [
        volume as u64 + 0xa5a5_a5a5_a5a5_a5a5,
        head as u64 + 0x5a5a_5a5a_5a5a_5a5a,
    ] {
        hash ^= value;
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    if loaded_filament >= 0 {
        hash ^= loaded_filament as u64 + 0x3c3c_3c3c_3c3c_3c3c;
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

pub(super) fn calc_one_change_budget(context: &Context) -> f64 {
    let n = context.used.len();
    if n < 2 {
        return 0.0;
    }
    let mut pairs = Vec::with_capacity(n * (n - 1));
    for matrix in &context.matrices {
        for (index, &from) in context.used.iter().enumerate() {
            for &to in &context.used[index + 1..] {
                pairs.push(matrix[from][to].max(matrix[to][from]));
            }
        }
    }
    let middle = pairs.len() / 2;
    let (_, median, _) = pairs.select_nth_unstable_by(middle, f32::total_cmp);
    f64::from(*median) * sequence::FLUSH_VOLUME_TO_SCORE * 1.2
}

// FilamentGroup.cpp:272–416,1314–1329: enumerate physical nozzle assignments.
// Without loaded filaments, the primary result wins over all remembered maps.
/// `estimate_dedup_enum_count` (`FilamentGroup.cpp:215-243`) with the
/// `ENUM_THRESHOLD` dispatch of `calc_min_flush_group` (`:955-972`): the raw
/// product early-returns past 10,000,000 before the dedup divisor, then the
/// divisor is the product of factorials of the `fnv_hash_nozzle` classes
/// (`:82-101`) with no loaded filament. Factorials saturate instead of
/// overflowing (see `ard-filament-group-kmedoids.md`).
pub(super) fn use_kmedoids(
    groups: &[NozzleGroup],
    used_count: usize,
    nozzle_status: &BTreeMap<i32, i32>,
) -> bool {
    dedup_estimate(groups, used_count, nozzle_status) >= 10_000
}

fn dedup_estimate(
    groups: &[NozzleGroup],
    used_count: usize,
    nozzle_status: &BTreeMap<i32, i32>,
) -> i128 {
    let k = groups.len();
    if used_count == 0 || k == 0 {
        return 0;
    }
    let mut total: i128 = 1;
    for _ in 0..used_count {
        total *= k as i128;
        if total > 10_000_000 {
            return total;
        }
    }
    if k <= 1 {
        return total;
    }
    let mut classes: BTreeMap<u64, usize> = BTreeMap::new();
    for group in groups {
        let loaded = nozzle_status
            .get(&(group.group_id as i32))
            .copied()
            .unwrap_or(-1);
        let hash = nozzle_hash(group.volume, usize::from(group.group_id > 0), loaded);
        *classes.entry(hash).or_insert(0) += 1;
    }
    let mut divisor: i128 = 1;
    for count in classes.into_values() {
        divisor = divisor.saturating_mul(factorial(count));
    }
    total / divisor.max(1)
}

fn factorial(count: usize) -> i128 {
    let mut result: i128 = 1;
    for factor in 2..=count {
        result = result.saturating_mul(factor as i128);
    }
    result
}

/// Per-used-filament forbidden nozzle groups (`rebuild_nozzle_unprintables`,
/// `FilamentGroup.cpp:1379-1409`, for the auto/single context whose volume
/// map is the hybrid wildcard): head limits plus declared volume limits.
fn unplaceable_limits(context: &Context) -> Vec<BTreeSet<usize>> {
    context
        .used
        .iter()
        .map(|&id| {
            context
                .nozzle_groups
                .iter()
                .filter(|nozzle| {
                    context.limits[nozzle.extruder].contains(&id)
                        || context.volume_limits[id].contains(&nozzle.volume)
                })
                .map(|nozzle| nozzle.group_id)
                .collect()
        })
        .collect()
}

pub(super) fn solve_multi_nozzle(context: &Context) -> Vec<usize> {
    if context.use_kmedoids {
        return super::kmedoids::solve(context, &unplaceable_limits(context));
    }
    let nozzle_count = context.nozzle_groups.len();
    let hashes = context
        .nozzle_groups
        .iter()
        .map(|nozzle| {
            let loaded = context
                .nozzle_status
                .get(&(nozzle.group_id as i32))
                .copied()
                .unwrap_or(-1);
            nozzle_hash(nozzle.volume, usize::from(nozzle.group_id > 0), loaded)
        })
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let mut bits = vec![0_u64; nozzle_count];
    let mut map = vec![context.master_seed(); context.total];
    let mut best = map.clone();
    let mut best_preference = 0;
    let mut best_score = f64::MAX;
    for mut mask in 0..nozzle_count.pow(context.used.len() as u32) {
        bits.fill(0);
        let mut placeable = 0;
        for (index, &id) in context.used.iter().enumerate() {
            let group = mask % nozzle_count;
            mask /= nozzle_count;
            map[id] = group;
            bits[group] |= 1 << index;
            let nozzle = &context.nozzle_groups[group];
            if !context.limits[nozzle.extruder].contains(&id)
                && !context.volume_limits[id].contains(&nozzle.volume)
            {
                placeable += 1;
            }
        }
        let mut key = hashes
            .iter()
            .copied()
            .zip(bits.iter().copied())
            .filter(|(_, bits)| *bits != 0)
            .map(assignment_hash)
            .collect::<Vec<_>>();
        key.sort_unstable();
        if !seen.insert(key) {
            continue;
        }
        // Native applies any available size entry by nozzle ID, not by head.
        let size_ok = bits
            .iter()
            .zip(context.capacity)
            .all(|(bits, limit)| bits.count_ones() as usize <= limit);
        // ToolOrdering.cpp:1623 always selects BestCost. Its filament records
        // set is_support but leave usage_type at ModelOnly (1593–1602;
        // FilamentGroupUtils.hpp:34–42), so neither extra reward can apply.
        let preference = placeable * 10000 + if size_ok { 5000 } else { 0 };
        let mut score = sequence::score_multi_nozzle(context, &map);
        // FilamentGroup.cpp:399–401 indexes by nozzle ID; the later swap uses heads.
        if context.master.is_some_and(|master| {
            bits.get(master)
                .is_some_and(|bits| (bits.count_ones() as usize) < context.used.len().div_ceil(2))
        }) {
            score += 10.0;
        }
        if preference > best_preference || (preference == best_preference && score < best_score) {
            best_preference = preference;
            best_score = score;
            best.clone_from(&map);
        }
    }
    best
}

fn assignment_hash((nozzle, bits): (u64, u64)) -> u64 {
    nozzle
        ^ bits
            .wrapping_add(0x9e37_79b9)
            .wrapping_add(nozzle << 6)
            .wrapping_add(nozzle >> 2)
}

pub(super) fn solve(context: &Context) -> Vec<usize> {
    // FilamentGroup.cpp:334–340,391–394: k = 1 leaves one assignment.
    if context.nozzle_groups.len() == 1 {
        let mut map = vec![context.master_seed(); context.total];
        for &id in &context.used {
            map[id] = 0;
        }
        return map;
    }
    if context.use_kmedoids {
        return super::kmedoids::solve(context, &unplaceable_limits(context));
    }
    let one_change_budget = calc_one_change_budget(context);
    let mut seen = BTreeSet::new();
    let mut memory = Memory::default();
    let mut best_score = f64::MAX;
    let mut best_preference = 0;
    let mut primary = vec![context.master_seed(); context.total];
    let hashes = std::array::from_fn::<_, 2, _>(|head| {
        let loaded = context
            .nozzle_status
            .get(&(head as i32))
            .copied()
            .unwrap_or(-1);
        nozzle_hash(context.volumes[head], head, loaded)
    });
    for mask in 0..(1_usize << context.used.len()) {
        let labels = (0..context.used.len())
            .map(|index| (mask >> index) & 1)
            .collect::<Vec<_>>();
        let mut occupancy = [0; 2];
        let mut bits = [0_u64; 2];
        let mut placeable = 0;
        let mut full = vec![context.master_seed(); context.total];
        for (index, (&id, &head)) in context.used.iter().zip(&labels).enumerate() {
            occupancy[head] += 1;
            bits[head] |= 1 << index;
            full[id] = head;
            if !context.limits[head].contains(&id)
                && !context.volume_limits[id].contains(&context.volumes[head])
            {
                placeable += 1;
            }
        }
        let mut key = (0..2)
            .filter(|head| occupancy[*head] > 0)
            .map(|head| assignment_hash((hashes[head], bits[head])))
            .collect::<Vec<_>>();
        key.sort_unstable();
        if !seen.insert(key) {
            continue;
        }
        // BestCost, with source-default ModelOnly usage_type: support preference adds zero.
        let preference = placeable * 10000
            + if (0..2).all(|head| occupancy[head] <= context.capacity[head]) {
                5000
            } else {
                0
            };
        let mut score = sequence::score(context, &full);
        if context.master.is_some_and(|master| {
            occupancy
                .get(master)
                .is_some_and(|&count| count < context.used.len().div_ceil(2))
        }) {
            score += 10.0;
        }
        if preference > best_preference || (preference == best_preference && score < best_score) {
            best_score = score;
            best_preference = preference;
            primary = full;
        }
        memory.remember(
            Remembered {
                labels,
                score,
                preference,
            },
            one_change_budget,
        );
    }
    select_best_group_for_ams(context, primary, memory)
}
