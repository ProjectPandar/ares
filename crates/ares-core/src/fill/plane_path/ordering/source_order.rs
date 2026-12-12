use crate::geometry::{Line, Point, Polyline, point_hash_map::PointHashMap};

/// `ClipperUtils.cpp:1133-1197` `restore_source_path_order`: sort
/// and orient clipped fragments so they run in the same order and
/// direction as the generated source path. A fragment's position
/// is the first of its vertices found in the source (exact vertex
/// lookup); a fragment with no surviving source vertex lies on one
/// source segment, found by nearest-segment search. Each fragment
/// also orients along the source, and the sort key is
/// `(source index, signed offset of its start along that segment)`.
pub(crate) fn restore_source_path_order(source: &Polyline, fragments: &mut Vec<Polyline>) {
    let src = source.points();
    if src.len() < 2 || fragments.is_empty() {
        return;
    }
    // `unordered_map::emplace` keeps the first index for a repeated
    // source vertex; guard the overwriting insert the same way.
    let mut source_index = PointHashMap::new();
    for (index, point) in src.iter().enumerate() {
        if source_index.get_mut(*point).is_none() {
            source_index.insert(*point, index);
        }
    }
    let mut keys: Vec<(usize, f64)> = Vec::with_capacity(fragments.len());
    for fragment in fragments.iter_mut() {
        let front = fragment
            .points()
            .iter()
            .find_map(|point| source_index.get_mut(*point).copied());
        let back = fragment
            .points()
            .iter()
            .rev()
            .find_map(|point| source_index.get_mut(*point).copied());
        let (mut front, mut back, source_dir) = match (front, back) {
            (Some(front), Some(back)) => {
                let lo = src[if front > 0 { front - 1 } else { 0 }];
                let hi = src[usize::min(back + 1, src.len() - 1)];
                (front, back, delta(lo, hi))
            }
            _ => {
                let first = fragment
                    .front()
                    .expect("clipped fragments are non-empty polylines");
                let segment = nearest_segment(src, first);
                (segment, segment, delta(src[segment], src[segment + 1]))
            }
        };
        if front > back {
            fragment.reverse();
            std::mem::swap(&mut front, &mut back);
        } else if front == back {
            let direction = delta(
                fragment.front().expect("fragment is non-empty"),
                fragment.back().expect("fragment is non-empty"),
            );
            if dot(direction, source_dir) < 0.0 {
                fragment.reverse();
            }
        }
        let seg = delta(src[front], src[usize::min(front + 1, src.len() - 1)]);
        let start = delta(src[front], fragment.front().expect("fragment is non-empty"));
        keys.push((front, dot(start, seg)));
    }
    let mut order: Vec<usize> = (0..fragments.len()).collect();
    order.sort_by(|&a, &b| {
        keys[a]
            .0
            .cmp(&keys[b].0)
            .then_with(|| keys[a].1.partial_cmp(&keys[b].1).expect("finite offsets"))
    });
    let mut pool: Vec<Option<Polyline>> = std::mem::take(fragments).into_iter().map(Some).collect();
    let mut sorted = Vec::with_capacity(pool.len());
    for index in order {
        sorted.push(pool[index].take().expect("each fragment sorted once"));
    }
    *fragments = sorted;
}

fn nearest_segment(src: &[Point], point: Point) -> usize {
    let mut best = f64::MAX;
    let mut segment = 0;
    for index in 0..src.len() - 1 {
        let distance = Line::new(src[index], src[index + 1]).distance_to_squared(point);
        if distance < best {
            best = distance;
            segment = index;
        }
    }
    segment
}

fn delta(from: Point, to: Point) -> (f64, f64) {
    ((to.x() - from.x()) as f64, (to.y() - from.y()) as f64)
}

fn dot(left: (f64, f64), right: (f64, f64)) -> f64 {
    left.0 * right.0 + left.1 * right.1
}
