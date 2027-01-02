use super::Bounds;

fn move_median_to_first<T: Copy>(
    a: &mut [T],
    first: usize,
    end: usize,
    lt: &impl Fn(T, T) -> bool,
) {
    let result = first;
    let x = first + 1;
    let mid = first + (end - first) / 2;
    let last = end - 1;
    if lt(a[x], a[mid]) {
        if lt(a[mid], a[last]) {
            a.swap(result, mid);
        } else if lt(a[x], a[last]) {
            a.swap(result, last);
        } else {
            a.swap(result, x);
        }
    } else if lt(a[x], a[last]) {
        a.swap(result, x);
    } else if lt(a[mid], a[last]) {
        a.swap(result, last);
    } else {
        a.swap(result, mid);
    }
}

fn unguarded_partition<T: Copy>(
    a: &mut [T],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    lt: &impl Fn(T, T) -> bool,
) -> usize {
    loop {
        while lt(a[first], a[pivot]) {
            first += 1;
        }
        last -= 1;
        while lt(a[pivot], a[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        a.swap(first, last);
        first += 1;
    }
}

fn insertion_sort<T: Copy>(a: &mut [T], first: usize, last: usize, lt: &impl Fn(T, T) -> bool) {
    for i in first + 1..last {
        let val = a[i];
        let mut j = i;
        while j > first && lt(val, a[j - 1]) {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = val;
    }
}

fn adjust_heap<T: Copy>(
    a: &mut [T],
    (first, len): (usize, usize),
    mut hole: usize,
    value: T,
    lt: &impl Fn(T, T) -> bool,
) {
    let top = hole;
    let mut child = hole;
    while child < (len - 1) / 2 {
        child = 2 * (child + 1);
        if lt(a[first + child], a[first + child - 1]) {
            child -= 1;
        }
        a[first + hole] = a[first + child];
        hole = child;
    }
    if len.is_multiple_of(2) && child == (len - 2) / 2 {
        child = 2 * (child + 1);
        a[first + hole] = a[first + child - 1];
        hole = child - 1;
    }
    let mut parent = if hole > 0 { (hole - 1) / 2 } else { 0 };
    while hole > top && lt(a[first + parent], value) {
        a[first + hole] = a[first + parent];
        hole = parent;
        parent = if hole > 0 { (hole - 1) / 2 } else { 0 };
    }
    a[first + hole] = value;
}

fn heap_select<T: Copy>(
    a: &mut [T],
    first: usize,
    middle: usize,
    last: usize,
    lt: &impl Fn(T, T) -> bool,
) {
    let len = middle - first;
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            adjust_heap(a, (first, len), parent, a[first + parent], lt);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    for i in middle..last {
        if lt(a[i], a[first]) {
            let value = a[i];
            a[i] = a[first];
            adjust_heap(a, (first, len), 0, value, lt);
        }
    }
}

pub(super) fn nth_element<T: Copy>(a: &mut [T], nth: usize, lt: &impl Fn(T, T) -> bool) {
    let mut first = 0usize;
    let mut last = a.len();
    if first == last || nth == last {
        return;
    }
    let mut depth = 2 * (usize::BITS - (last - first).leading_zeros() - 1);
    while last - first > 3 {
        if depth == 0 {
            heap_select(a, first, nth + 1, last, lt);
            a.swap(first, nth);
            return;
        }
        depth -= 1;
        move_median_to_first(a, first, last, lt);
        let cut = unguarded_partition(a, first + 1, last, first, lt);
        if cut <= nth {
            first = cut;
        } else {
            last = cut;
        }
    }
    insertion_sort(a, first, last, lt);
}

pub(super) fn squared_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy) + dz * dz
}

pub(super) fn bounds_distance(point: [f64; 3], bounds: Bounds) -> f64 {
    let mut distance = 0.0;
    for (axis, &coordinate) in point.iter().enumerate() {
        let delta = if coordinate < bounds.min[axis] {
            bounds.min[axis] - coordinate
        } else if coordinate > bounds.max[axis] {
            coordinate - bounds.max[axis]
        } else {
            0.0
        };
        distance += delta * delta;
    }
    distance
}
