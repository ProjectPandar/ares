//! `MutableSkipHeapPriorityQueue<Error, 32, false>` (`MutablePriorityQueue.hpp`).

use super::math::Error;

const BLOCK: usize = 32;
const MASK: usize = BLOCK - 1;

#[inline]
fn is_block_leaf(node: usize) -> bool {
    node & (BLOCK >> 1) != 0
}

#[inline]
fn is_padding(node: usize) -> bool {
    node & MASK == 0
}

#[inline]
fn block_offset(node: usize) -> usize {
    node & MASK
}

#[inline]
fn block_base(node: usize) -> usize {
    node & !MASK
}

#[inline]
fn is_block_root(node: usize) -> bool {
    block_offset(node) == 1
}

#[inline]
fn child_no(node: usize) -> usize {
    debug_assert!(is_block_leaf(node));
    node & ((BLOCK >> 1) - 1)
}

#[inline]
fn child_of(node: usize) -> usize {
    if !is_block_leaf(node) {
        node + block_offset(node)
    } else {
        (block_base(node) + 1 + child_no(node) * 2) * BLOCK + 1
    }
}

#[inline]
fn parent_of(node: usize) -> usize {
    let node_root = block_base(node);
    if !is_block_root(node) {
        node_root + block_offset(node) / 2
    } else {
        let parent_base = block_base(node_root.wrapping_div(BLOCK).wrapping_sub(1));
        let child = ((node.wrapping_sub(BLOCK))
            .wrapping_div(BLOCK)
            .wrapping_sub(parent_base))
            / 2;
        parent_base.wrapping_add(BLOCK / 2).wrapping_add(child)
    }
}

pub(super) struct SkipHeap {
    heap: Vec<Error>,
}

impl SkipHeap {
    pub(super) fn new(capacity: usize) -> Self {
        let heap = Vec::with_capacity(capacity + (capacity + (BLOCK - 1)) / (BLOCK - 1));
        Self { heap }
    }

    pub(super) fn empty(&self) -> bool {
        self.heap.is_empty()
    }

    pub(super) fn top(&self) -> Error {
        self.heap[1]
    }

    pub(super) fn set(&mut self, index: usize, item: Error) {
        self.heap[index] = item;
    }

    fn pop_back(&mut self) {
        debug_assert!(self.heap.len() > 1);
        debug_assert!(!is_padding(self.heap.len() - 1));
        self.heap.pop();
        if is_padding(self.heap.len() - 1) {
            self.heap.pop();
        }
    }

    pub(super) fn push(&mut self, item: Error, indices: &mut [usize]) {
        if is_padding(self.heap.len()) {
            self.heap.push(Error::default());
        }
        let index = self.heap.len();
        self.heap.push(item);
        indices[item.triangle_index as usize] = index;
        self.update_heap_up(1, index, indices);
    }

    pub(super) fn pop(&mut self, indices: &mut [usize]) {
        debug_assert!(!self.heap.is_empty());
        if self.heap.len() > 2 {
            self.heap[1] = *self.heap.last().unwrap();
            self.pop_back();
            let item = self.heap[1];
            indices[item.triangle_index as usize] = 1;
            self.update_heap_down(1, self.heap.len() - 1, indices);
        } else {
            self.heap.clear();
        }
    }

    pub(super) fn remove(&mut self, index: usize, indices: &mut [usize]) {
        debug_assert!(index < self.heap.len());
        debug_assert!(!is_padding(index));
        if index + 1 == self.heap.len() {
            self.pop_back();
            return;
        }
        self.heap[index] = *self.heap.last().unwrap();
        let item = self.heap[index];
        indices[item.triangle_index as usize] = index;
        self.pop_back();
        self.update_heap_down(index, self.heap.len() - 1, indices);
        self.update_heap_up(1, index, indices);
    }

    pub(super) fn update(&mut self, index: usize, indices: &mut [usize]) {
        debug_assert!(!is_padding(index));
        let item = self.heap[index];
        self.remove(index, indices);
        self.push(item, indices);
    }

    fn update_heap_up(&mut self, top: usize, bottom: usize, indices: &mut [usize]) {
        debug_assert!(!is_padding(top));
        debug_assert!(!is_padding(bottom));
        let mut child_index = bottom;
        loop {
            let parent_index = parent_of(child_index);
            if child_index == 1 || parent_index < top {
                break;
            }
            let parent = self.heap[parent_index];
            let child = self.heap[child_index];
            if parent.value.partial_cmp(&child.value) != Some(std::cmp::Ordering::Less) {
                indices[parent.triangle_index as usize] = child_index;
                indices[child.triangle_index as usize] = parent_index;
                self.heap[parent_index] = child;
                self.heap[child_index] = parent;
            }
            child_index = parent_index;
        }
    }

    fn update_heap_down(&mut self, top: usize, bottom: usize, indices: &mut [usize]) {
        debug_assert!(!is_padding(top));
        debug_assert!(!is_padding(bottom));
        let mut parent_index = top;
        loop {
            let mut child_index = child_of(parent_index);
            if child_index > bottom {
                break;
            }
            let parent = self.heap[parent_index];
            let mut child = self.heap[child_index];
            let child2_index = child_index
                + if is_block_leaf(parent_index) {
                    BLOCK
                } else {
                    1
                };
            if child2_index <= bottom
                && child.value.partial_cmp(&self.heap[child2_index].value)
                    != Some(std::cmp::Ordering::Less)
            {
                child = self.heap[child2_index];
                child_index = child2_index;
            }
            if parent.value < child.value {
                return;
            }
            indices[parent.triangle_index as usize] = child_index;
            indices[child.triangle_index as usize] = parent_index;
            self.heap[parent_index] = child;
            self.heap[child_index] = parent;
            parent_index = child_index;
        }
    }
}
