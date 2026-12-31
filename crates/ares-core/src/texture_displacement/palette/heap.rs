//! libstdc++ `__heap_select` + `__sort_heap` (`bits/stl_heap.h`, `bits/stl_algo.h`)
//! for `std::partial_sort`'s tie order in `mix_targets`.

use super::MixTarget;

fn comp(a: &MixTarget, b: &MixTarget) -> bool {
    a.weight > b.weight
}

fn push_heap(data: &mut [MixTarget], hole: usize, top: usize, value: MixTarget) {
    let mut hole = hole;
    let mut parent = (hole.wrapping_sub(1)) / 2;
    while hole > top && comp(&data[parent], &value) {
        data[hole] = data[parent];
        hole = parent;
        parent = (hole.wrapping_sub(1)) / 2;
    }
    data[hole] = value;
}

fn adjust_heap(data: &mut [MixTarget], hole: usize, len: usize, value: MixTarget) {
    let top = hole;
    let mut hole = hole;
    let mut second = hole;
    while second < (len - 1) / 2 {
        second = 2 * (second + 1);
        if comp(&data[second], &data[second - 1]) {
            second -= 1;
        }
        data[hole] = data[second];
        hole = second;
    }
    if len.is_multiple_of(2) && second == (len - 2) / 2 {
        second = 2 * (second + 1);
        data[hole] = data[second - 1];
        hole = second - 1;
    }
    push_heap(data, hole, top, value);
}

fn make_heap(data: &mut [MixTarget]) {
    let len = data.len();
    if len < 2 {
        return;
    }
    let mut parent = (len - 2) / 2;
    loop {
        let value = data[parent];
        adjust_heap(data, parent, len, value);
        if parent == 0 {
            return;
        }
        parent -= 1;
    }
}

fn pop_heap(data: &mut [MixTarget], heap_len: usize) {
    if heap_len == 0 {
        return;
    }
    let value = data[heap_len];
    data[heap_len] = data[0];
    adjust_heap(&mut data[..heap_len], 0, heap_len, value);
}

fn sort_heap(data: &mut [MixTarget]) {
    let mut len = data.len();
    while len > 1 {
        len -= 1;
        pop_heap(data, len);
    }
}

/// `std::partial_sort(first, first + keep, last, comp)` keeping the largest
/// `keep` weights in `comp` order.
pub(super) fn partial_sort_top(data: &mut Vec<MixTarget>, keep: usize) {
    if keep == 0 || data.len() <= keep {
        return;
    }
    make_heap(&mut data[..keep]);
    for index in keep..data.len() {
        if comp(&data[index], &data[0]) {
            let value = data[index];
            data[index] = data[0];
            adjust_heap(&mut data[..keep], 0, keep, value);
        }
    }
    sort_heap(&mut data[..keep]);
    data.truncate(keep);
}
