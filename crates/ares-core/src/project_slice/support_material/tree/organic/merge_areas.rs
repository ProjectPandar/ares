//! `TreeSupport3D.cpp::merge_influence_areas`.

mod compaction;
mod ordering;

use super::super::model_volumes::{TreeModelVolumes, run_items};
use super::{TreeSettings, layer_growth::SupportElementMerging};
use crate::{
    CancelToken, SliceError,
    geometry::{ClipperError, CoordinateScale},
};
use compaction::{LeafMerge, SetMerge};

pub(super) fn merge_influence_areas(
    volumes: &mut TreeModelVolumes<'_>,
    config: &TreeSettings,
    location: (usize, CoordinateScale),
    nodes: &mut [SupportElementMerging],
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let input_size = nodes.len();
    if input_size == 0 {
        return Ok(());
    }
    ordering::build_recursive(nodes);
    // TreeSupport3D.cpp:2386-2391 selects the initial bucket layout from the
    // runtime TBB arena concurrency. Ares deliberately fixes that input to a
    // single worker (num_threads = 1) so the layout never depends on the
    // machine; see docs/architecture/2026-10-14-organic-merge-single-worker-spec.md
    // superseding ARD-0102's keep-native-parallelism clause.
    let num_buckets_min = (input_size + 2) / 4;
    let num_buckets_max = input_size / 2;
    let (num_buckets_initial, bucket_size) = if num_buckets_min >= 1 {
        (num_buckets_min, 4)
    } else {
        (num_buckets_max, 2)
    };
    let mut buckets = Vec::with_capacity(num_buckets_initial + 1);
    let mut start = 0;
    for _ in 0..num_buckets_initial {
        buckets.push(start..start + bucket_size);
        start += bucket_size;
    }
    let last = buckets
        .last_mut()
        .expect("native pathing merges multiple nodes");
    if last.end >= input_size {
        last.end = last.end.min(input_size);
    } else {
        debug_assert_eq!(start + 1, input_size);
        buckets.push(start..input_size);
    }
    {
        let mut rest = &mut *nodes;
        let mut cursor = 0;
        let mut items = Vec::with_capacity(num_buckets_initial);
        for bucket in &buckets[..num_buckets_initial] {
            let (_, tail) = rest.split_at_mut(bucket.start - cursor);
            let (slice, next) = tail.split_at_mut(bucket.end - bucket.start);
            rest = next;
            cursor = bucket.end;
            items.push(LeafMerge::new(config, location, slice));
        }
        run_items(volumes, &mut items, cancel, geometry_error)?;
        for (bucket, item) in buckets[..num_buckets_initial].iter_mut().zip(items) {
            bucket.end = bucket.start + item.end;
        }
    }
    while buckets.len() > 1 {
        let pair_count = buckets.len() / 2;
        {
            let mut rest = &mut *nodes;
            let mut cursor = 0;
            let mut items = Vec::with_capacity(pair_count);
            for index in 0..pair_count {
                let even = index * 2;
                let base = buckets[even].start;
                let end = buckets[even + 1].end;
                let (_, tail) = rest.split_at_mut(base - cursor);
                let (slice, next) = tail.split_at_mut(end - base);
                rest = next;
                cursor = end;
                items.push(SetMerge::new(
                    config,
                    location,
                    slice,
                    (buckets[even].end - base, buckets[even + 1].start - base),
                ));
            }
            run_items(volumes, &mut items, cancel, geometry_error)?;
            for (index, item) in items.into_iter().enumerate() {
                let even = index * 2;
                buckets[even].end = buckets[even].start + item.dst_end;
            }
        }
        let new_size = buckets.len().div_ceil(2);
        for index in 1..new_size {
            buckets[index] = buckets[index * 2].clone();
        }
        buckets.truncate(new_size);
    }
    Ok(())
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("organic support geometry: {error:?}"))
}
