//! Lazy-deletion binary heap matching libstdc++ `greater` order (`TextureBakeDecimate.cpp:126-155`).

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HeapEntry {
    pub(super) cost: f64,
    pub(super) v1: i32,
    pub(super) v2: i32,
    pub(super) ver1: u32,
    pub(super) ver2: u32,
}

pub(super) fn heap_push(heap: &mut Vec<HeapEntry>, value: HeapEntry) {
    let mut hole = heap.len();
    heap.push(value);
    while hole > 0 {
        let parent = (hole - 1) / 2;
        if heap[parent].cost > value.cost {
            heap[hole] = heap[parent];
            hole = parent;
        } else {
            break;
        }
    }
    heap[hole] = value;
}

fn adjust_heap(heap: &mut [HeapEntry], hole: usize, len: usize, value: HeapEntry) {
    let top = hole;
    let mut hole = hole;
    let mut second_child = hole;
    while second_child < (len - 1) / 2 {
        second_child = 2 * (second_child + 1);
        if heap[second_child].cost > heap[second_child - 1].cost {
            second_child -= 1;
        }
        heap[hole] = heap[second_child];
        hole = second_child;
    }
    if (len & 1) == 0 && second_child == (len - 2) / 2 {
        second_child = 2 * (second_child + 1);
        heap[hole] = heap[second_child - 1];
        hole = second_child - 1;
    }
    while hole > top {
        let parent = (hole - 1) / 2;
        if heap[parent].cost > value.cost {
            heap[hole] = heap[parent];
            hole = parent;
        } else {
            break;
        }
    }
    heap[hole] = value;
}

pub(super) fn heap_pop(heap: &mut Vec<HeapEntry>) -> HeapEntry {
    let len = heap.len();
    if len == 1 {
        return heap.pop().unwrap();
    }
    let result = heap[0];
    let value = heap.pop().unwrap();
    adjust_heap(heap, 0, len - 1, value);
    result
}

pub(super) fn make_heap(heap: &mut [HeapEntry]) {
    let len = heap.len();
    if len < 2 {
        return;
    }
    let mut parent = (len - 2) / 2;
    loop {
        let value = heap[parent];
        adjust_heap(heap, parent, len, value);
        if parent == 0 {
            break;
        }
        parent -= 1;
    }
}
