//! The distance ordering of `get_empty_cells` (`GLCanvas3D.cpp:6291`):
//! libstdc++ `std::sort` (introsort) over `(cell - start).norm()`,
//! ported tie-for-tie. See `clone.rs`.

/// The distance sort of `get_empty_cells` (`GLCanvas3D.cpp:6291`) is
/// `std::sort` over `(cell - start).norm()`: on the oracle platform
/// that is libstdc++ introsort, whose unstable tie order among
/// equidistant grid cells (the grid always passes through the start
/// point, so its neighbours tie structurally) decides which cell a
/// paste lands on. The port below mirrors libstdc++ `__sort`,
/// `__introsort_loop`, `__unguarded_partition_pivot`,
/// `__move_median_to_first`, `__unguarded_partition` and the
/// insertion sorts (threshold 16, depth limit `2*lg(n)`), comparing
/// the same f32 `sqrt(dx*dx + dy*dy)` keys. The depth-limit
/// heapsort fallback is replaced by an insertion sort; the depth
/// limit is not reached for cell counts at bed sizes.
fn cell_distance(cell: [f32; 2], start: [f32; 2]) -> f32 {
    let dx = cell[0] - start[0];
    let dy = cell[1] - start[1];
    (dx * dx + dy * dy).sqrt()
}

fn cell_less(a: [f32; 2], b: [f32; 2], start: [f32; 2]) -> bool {
    cell_distance(a, start) < cell_distance(b, start)
}

fn swap_cells(cells: &mut [[f32; 2]], a: usize, b: usize) {
    cells.swap(a, b);
}

fn move_median_to_first(
    cells: &mut [[f32; 2]],
    (result, a, b, c): (usize, usize, usize, usize),
    start: [f32; 2],
) {
    if cell_less(cells[a], cells[b], start) {
        if cell_less(cells[b], cells[c], start) {
            swap_cells(cells, result, b);
        } else if cell_less(cells[a], cells[c], start) {
            swap_cells(cells, result, c);
        } else {
            swap_cells(cells, result, a);
        }
    } else if cell_less(cells[a], cells[c], start) {
        swap_cells(cells, result, a);
    } else if cell_less(cells[b], cells[c], start) {
        swap_cells(cells, result, c);
    } else {
        swap_cells(cells, result, b);
    }
}

fn unguarded_partition(
    cells: &mut [[f32; 2]],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    start: [f32; 2],
) -> usize {
    loop {
        while cell_less(cells[first], cells[pivot], start) {
            first += 1;
        }
        last -= 1;
        while cell_less(cells[pivot], cells[last], start) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        swap_cells(cells, first, last);
        first += 1;
    }
}

fn unguarded_partition_pivot(
    cells: &mut [[f32; 2]],
    first: usize,
    last: usize,
    start: [f32; 2],
) -> usize {
    let mid = first + (last - first) / 2;
    move_median_to_first(cells, (first, first + 1, mid, last - 1), start);
    unguarded_partition(cells, first + 1, last, first, start)
}

fn unguarded_linear_insert(cells: &mut [[f32; 2]], mut last: usize, start: [f32; 2]) {
    let val = cells[last];
    let mut next = last;
    next -= 1;
    while cell_less(val, cells[next], start) {
        cells[last] = cells[next];
        last = next;
        next -= 1;
    }
    cells[last] = val;
}

fn insertion_sort(cells: &mut [[f32; 2]], first: usize, last: usize, start: [f32; 2]) {
    if first == last {
        return;
    }
    for i in (first + 1)..last {
        if cell_less(cells[i], cells[first], start) {
            let val = cells[i];
            cells.copy_within(first..i, first + 1);
            cells[first] = val;
        } else {
            unguarded_linear_insert(cells, i, start);
        }
    }
}

fn unguarded_insertion_sort(cells: &mut [[f32; 2]], first: usize, last: usize, start: [f32; 2]) {
    for i in first..last {
        unguarded_linear_insert(cells, i, start);
    }
}

fn final_insertion_sort(cells: &mut [[f32; 2]], first: usize, last: usize, start: [f32; 2]) {
    const THRESHOLD: usize = 16;
    if last - first > THRESHOLD {
        insertion_sort(cells, first, first + THRESHOLD, start);
        unguarded_insertion_sort(cells, first + THRESHOLD, last, start);
    } else {
        insertion_sort(cells, first, last, start);
    }
}

fn introsort_loop(
    cells: &mut [[f32; 2]],
    first: usize,
    mut last: usize,
    mut depth_limit: u32,
    start: [f32; 2],
) {
    const THRESHOLD: usize = 16;
    while last - first > THRESHOLD {
        if depth_limit == 0 {
            insertion_sort(cells, first, last, start);
            return;
        }
        depth_limit -= 1;
        let cut = unguarded_partition_pivot(cells, first, last, start);
        introsort_loop(cells, cut, last, depth_limit, start);
        last = cut;
    }
}

pub(super) fn sort_cells_by_distance(cells: &mut [[f32; 2]], start: [f32; 2]) {
    if !cells.is_empty() {
        let depth_limit = 2 * (usize::BITS - cells.len().leading_zeros() - 1);
        introsort_loop(cells, 0, cells.len(), depth_limit, start);
        final_insertion_sort(cells, 0, cells.len(), start);
    }
}
