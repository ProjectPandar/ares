//! CGAL `spatial_sort` insertion order: Boost `rand48` shuffle, multiscale
//! Hilbert median sort (`Hilbert_sort_median_3.h`, `Multiscale_sort.h`,
//! `spatial_sort.h:55-75`) and libstdc++ `nth_element` (`stl_algo.h:1829-1960`).
use std::collections::HashMap;

type Point = [f64; 3];

struct Rand48 {
    state: u64,
}

impl Rand48 {
    fn new() -> Self {
        Self {
            state: (1u64 << 16) | 0x330e,
        }
    }

    fn next(&mut self) -> u32 {
        self.state =
            (self.state.wrapping_mul(0x0005_deec_e66d).wrapping_add(0xb)) & ((1u64 << 48) - 1);
        (self.state >> 17) as u32
    }

    // boost::random_number_generator uses uniform_int_distribution<int>(0, n-1)
    // on the 31-bit rand48 range: rejection against floor(2^31 / n).
    fn below(&mut self, n: u32) -> u32 {
        let bucket = 0x8000_0000u32 / n;
        loop {
            let r = self.next() / bucket;
            if r < n {
                return r;
            }
        }
    }
}

struct Cmp<'a> {
    pts: &'a [Point],
    axis: usize,
    up: bool,
}

impl Cmp<'_> {
    fn lt(&self, i: u32, j: u32) -> bool {
        let (a, b) = (
            self.pts[i as usize][self.axis],
            self.pts[j as usize][self.axis],
        );
        if self.up { a > b } else { a < b }
    }
}

fn move_median_to_first(a: &mut [u32], first: usize, end: usize, cmp: &Cmp) {
    let result = first;
    let x = first + 1;
    let mid = first + (end - first) / 2;
    let last = end - 1;
    let comp = |i: usize, j: usize, a: &[u32]| cmp.lt(a[i], a[j]);
    if comp(x, mid, a) {
        if comp(mid, last, a) {
            a.swap(result, mid);
        } else if comp(x, last, a) {
            a.swap(result, last);
        } else {
            a.swap(result, x);
        }
    } else if comp(x, last, a) {
        a.swap(result, x);
    } else if comp(mid, last, a) {
        a.swap(result, last);
    } else {
        a.swap(result, mid);
    }
}

fn unguarded_partition(
    a: &mut [u32],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    cmp: &Cmp,
) -> usize {
    loop {
        while cmp.lt(a[first], a[pivot]) {
            first += 1;
        }
        last -= 1;
        while cmp.lt(a[pivot], a[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        a.swap(first, last);
        first += 1;
    }
}

fn partition_pivot(a: &mut [u32], first: usize, last: usize, cmp: &Cmp) -> usize {
    move_median_to_first(a, first, last, cmp);
    unguarded_partition(a, first + 1, last, first, cmp)
}

fn unguarded_linear_insert(a: &mut [u32], mut last: usize, cmp: &Cmp) {
    let val = a[last];
    while last > 0 && cmp.lt(val, a[last - 1]) {
        a[last] = a[last - 1];
        last -= 1;
    }
    a[last] = val;
}

fn insertion_sort(a: &mut [u32], first: usize, last: usize, cmp: &Cmp) {
    for i in first + 1..last {
        if cmp.lt(a[i], a[first]) {
            let val = a[i];
            a.copy_within(first..i, first + 1);
            a[first] = val;
        } else {
            unguarded_linear_insert(a, i, cmp);
        }
    }
}

#[derive(Clone, Copy)]
struct HeapRange {
    first: usize,
    len: usize,
}

fn adjust_heap(a: &mut [u32], range: HeapRange, hole: usize, value: u32, cmp: &Cmp) {
    let (first, len) = (range.first, range.len);
    let mut hole = hole;
    let top = hole;
    let mut child = hole;
    while child < (len - 1) / 2 {
        child = 2 * (child + 1);
        if cmp.lt(a[first + child], a[first + child - 1]) {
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
    while hole > top && cmp.lt(a[first + parent], value) {
        a[first + hole] = a[first + parent];
        hole = parent;
        parent = if hole > 0 { (hole - 1) / 2 } else { 0 };
    }
    a[first + hole] = value;
}

fn heap_select(a: &mut [u32], first: usize, middle: usize, last: usize, cmp: &Cmp) {
    let len = middle - first;
    let range = HeapRange { first, len };
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            let value = a[first + parent];
            adjust_heap(a, range, parent, value, cmp);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    for i in middle..last {
        if cmp.lt(a[i], a[first]) {
            let value = a[i];
            a[i] = a[first];
            adjust_heap(a, range, 0, value, cmp);
        }
    }
}

fn nth_element(a: &mut [u32], nth: usize, cmp: &Cmp) {
    let mut first = 0usize;
    let mut last = a.len();
    if first == last || nth == last {
        return;
    }
    let mut depth = 2 * (usize::BITS - (last - first).leading_zeros() - 1);
    while last - first > 3 {
        if depth == 0 {
            heap_select(a, first, nth + 1, last, cmp);
            a.swap(first, nth);
            return;
        }
        depth -= 1;
        let cut = partition_pivot(a, first, last, cmp);
        if cut <= nth {
            first = cut;
        } else {
            last = cut;
        }
    }
    insertion_sort(a, first, last, cmp);
}

#[derive(Clone, Copy)]
struct Hilbert {
    x: usize,
    upx: bool,
    upy: bool,
    upz: bool,
}

fn hilbert_sort(a: &mut [u32], begin: usize, end: usize, pts: &[Point], h: Hilbert) {
    let Hilbert { x, upx, upy, upz } = h;
    if end - begin <= 8 {
        return;
    }
    let cmp = |axis, up| Cmp { pts, axis, up };
    let y = (x + 1) % 3;
    let z = (x + 2) % 3;
    let split = |a: &mut [u32], first: usize, last: usize, axis: usize, up: bool| -> usize {
        if first >= last {
            return first;
        }
        let mid = first + (last - first) / 2;
        let c = cmp(axis, up);
        nth_element(&mut a[first..last], mid - first, &c);
        mid
    };
    let m4 = split(a, begin, end, x, upx);
    let m2 = split(a, begin, m4, y, upy);
    let m1 = split(a, begin, m2, z, upz);
    let m3 = split(a, m2, m4, z, !upz);
    let m6 = split(a, m4, end, y, !upy);
    let m5 = split(a, m4, m6, z, upz);
    let m7 = split(a, m6, end, z, !upz);
    let ranges = [
        (
            begin,
            m1,
            Hilbert {
                x: z,
                upx: upz,
                upy: upx,
                upz: upy,
            },
        ),
        (
            m1,
            m2,
            Hilbert {
                x: y,
                upx: upy,
                upy: upz,
                upz: upx,
            },
        ),
        (
            m2,
            m3,
            Hilbert {
                x: y,
                upx: upy,
                upy: upz,
                upz: upx,
            },
        ),
        (
            m3,
            m4,
            Hilbert {
                x,
                upx,
                upy: !upy,
                upz: !upz,
            },
        ),
        (
            m4,
            m5,
            Hilbert {
                x,
                upx,
                upy: !upy,
                upz: !upz,
            },
        ),
        (
            m5,
            m6,
            Hilbert {
                x: y,
                upx: !upy,
                upy: upz,
                upz: !upx,
            },
        ),
        (
            m6,
            m7,
            Hilbert {
                x: y,
                upx: !upy,
                upy: upz,
                upz: !upx,
            },
        ),
        (
            m7,
            end,
            Hilbert {
                x: z,
                upx: !upz,
                upy: !upx,
                upz: upy,
            },
        ),
    ];
    for (first, last, h) in ranges {
        hilbert_sort(a, first, last, pts, h);
    }
}

fn multiscale_sort(a: &mut [u32], begin: usize, end: usize, pts: &[Point]) {
    let mut middle = begin;
    if end - begin >= 64 {
        middle = begin + ((end - begin) as f64 * 0.125) as usize;
        multiscale_sort(a, begin, middle, pts);
    }
    hilbert_sort(
        a,
        middle,
        end,
        pts,
        Hilbert {
            x: 0,
            upx: false,
            upy: false,
            upz: false,
        },
    );
}

/// Sorted original indices (CGAL `spatial_sort` for Point_3).
pub(super) fn spatial_order(pts: &[Point]) -> Vec<u32> {
    let n = pts.len();
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut rng = Rand48::new();
    for i in 1..n {
        let j = rng.below((i + 1) as u32) as usize;
        order.swap(i, j);
    }
    multiscale_sort(&mut order, 0, n, pts);
    order
}

/// Vertex ids in insertion order after CGAL duplicate handling: a duplicate
/// point keeps the info of the last duplicate in spatial order, and only the
/// first occurrence inserts it (`Delaunay_triangulation_3.h:410-474`).
pub(super) fn unique_order(pts: &[Point]) -> Vec<u32> {
    let order = spatial_order(pts);
    let key = |p: Point| p.map(|x| if x == 0.0 { 0 } else { x.to_bits() });
    let mut last: HashMap<[u64; 3], u32> = HashMap::new();
    for &i in &order {
        last.insert(key(pts[i as usize]), i);
    }
    let mut inserted = HashMap::new();
    let mut out = Vec::new();
    for &i in &order {
        let k = key(pts[i as usize]);
        inserted.entry(k).or_insert_with(|| {
            out.push(last[&k]);
        });
    }
    out
}
