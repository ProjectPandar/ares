// SPDX-License-Identifier:BSL-1.0

//! Zero-allocation contiguous arena Red-Black Tree mimicking C++ `std::map`
//! for the Voronoi sweep-line beachline.
//!
//! Key Voronoi invariants preserved:
//! 1. `remove_by_index` and `change_key_of_node` perform ZERO key comparisons
//!    (sweep-line `node_comparison_predicate` is only valid when one operand is
//!    a newly-inserted/queried bisector at the current sweep X).
//! 2. Two-child deletion splices the successor node's links into the deleted
//!    slot rather than copying payloads, keeping all external `Index` handles
//!    (`CircleEvent`, `EndPointPair`) permanently stable until erased.

use std::fmt;

const NIL: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Index(pub(crate) u32);

impl fmt::Display for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Index({})", self.0)
    }
}

pub(crate) trait LessKey {
    fn is_less(&self, other: &Self) -> bool;
}

struct RbNode<K, V> {
    kv: Option<(K, V)>,
    parent: u32,
    left: u32,
    right: u32,
    prev: u32,
    next: u32,
    is_red: bool,
}

pub(crate) struct RbTree<K, V> {
    nodes: Vec<RbNode<K, V>>,
    root: u32,
    head: u32,
    tail: u32,
    free_head: u32,
    len: usize,
}

impl<K, V> Default for RbTree<K, V> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            root: NIL,
            head: NIL,
            tail: NIL,
            free_head: NIL,
            len: 0,
        }
    }
}

impl<K: LessKey, V> RbTree<K, V> {
    #[cfg(any(test, feature = "console_debug"))]
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub(crate) fn first(&self) -> Option<Index> {
        (self.head != NIL).then_some(Index(self.head))
    }

    #[inline(always)]
    pub(crate) fn last(&self) -> Option<Index> {
        (self.tail != NIL).then_some(Index(self.tail))
    }

    #[inline(always)]
    pub(crate) fn is_pos_valid(&self, index: Option<Index>) -> bool {
        let Some(Index(idx)) = index else {
            return false;
        };
        (idx as usize) < self.nodes.len() && self.nodes[idx as usize].kv.is_some()
    }

    #[inline(always)]
    pub(crate) fn is_at_first(&self, pos: Option<Index>) -> bool {
        pos.map(|i| i.0) == (self.head != NIL).then_some(self.head)
    }

    #[inline(always)]
    pub(crate) fn is_at_last(&self, pos: Option<Index>) -> bool {
        match pos {
            Some(idx) => idx.0 == self.tail && self.tail != NIL,
            None => self.tail == NIL,
        }
    }

    #[inline(always)]
    pub(crate) fn next_pos(&self, current: Option<Index>) -> Option<Index> {
        let idx = current?.0;
        let next = self.nodes.get(idx as usize)?.next;
        (next != NIL).then_some(Index(next))
    }

    #[inline(always)]
    pub(crate) fn prev_pos(&self, current: Option<Index>) -> Option<Index> {
        let idx = current?.0;
        let prev = self.nodes.get(idx as usize)?.prev;
        (prev != NIL).then_some(Index(prev))
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn get_at(&self, index: Index) -> Option<(&K, &V)> {
        let (k, v) = self.nodes.get(index.0 as usize)?.kv.as_ref()?;
        Some((k, v))
    }

    #[inline(always)]
    pub(crate) fn get_k_at(&self, index: Index) -> Option<&K> {
        Some(&self.nodes.get(index.0 as usize)?.kv.as_ref()?.0)
    }

    #[inline(always)]
    pub(crate) fn get_v_at(&self, index: Index) -> Option<&V> {
        Some(&self.nodes.get(index.0 as usize)?.kv.as_ref()?.1)
    }

    #[inline(always)]
    pub(crate) fn change_key_of_node(&mut self, index: Index, new_key: K) -> Option<Index> {
        let kv = self.nodes.get_mut(index.0 as usize)?.kv.as_mut()?;
        kv.0 = new_key;
        Some(index)
    }

    pub(crate) fn clear(&mut self) {
        self.nodes.clear();
        self.root = NIL;
        self.head = NIL;
        self.tail = NIL;
        self.free_head = NIL;
        self.len = 0;
    }

    #[inline]
    pub(crate) fn lower_bound(&self, key: &K) -> Option<Index> {
        let mut cur = self.root;
        let mut result = NIL;
        while cur != NIL {
            let node = &self.nodes[cur as usize];
            let node_k = &node.kv.as_ref().unwrap().0;
            if !node_k.is_less(key) {
                result = cur;
                cur = node.left;
            } else {
                cur = node.right;
            }
        }
        (result != NIL).then_some(Index(result))
    }

    pub(crate) fn insert(&mut self, key: K, value: V) -> Index {
        if self.root == NIL {
            let idx = self.alloc_node(key, value, NIL, NIL, NIL);
            self.nodes[idx as usize].is_red = false;
            self.root = idx;
            self.head = idx;
            self.tail = idx;
            return Index(idx);
        }
        let mut cur = self.root;
        let mut parent = NIL;
        let mut attach_left = false;
        while cur != NIL {
            parent = cur;
            let node = &self.nodes[cur as usize];
            let node_k = &node.kv.as_ref().unwrap().0;
            if key.is_less(node_k) {
                attach_left = true;
                cur = node.left;
            } else if node_k.is_less(&key) {
                attach_left = false;
                cur = node.right;
            } else {
                return Index(cur);
            }
        }
        Index(self.attach_child(key, value, parent, attach_left))
    }

    pub(crate) fn insert_with_hint(&mut self, key: K, value: V, hint: Index) -> Index {
        let h = hint.0;
        if (h as usize) >= self.nodes.len() || self.nodes[h as usize].kv.is_none() {
            return self.insert(key, value);
        }
        let hint_k = &self.nodes[h as usize].kv.as_ref().unwrap().0;
        if key.is_less(hint_k) {
            let prev = self.nodes[h as usize].prev;
            if prev == NIL {
                return Index(self.attach_child(key, value, h, true));
            }
            let prev_k = &self.nodes[prev as usize].kv.as_ref().unwrap().0;
            if prev_k.is_less(&key) {
                let (parent, left) = if self.nodes[h as usize].left == NIL {
                    (h, true)
                } else {
                    (prev, false)
                };
                return Index(self.attach_child(key, value, parent, left));
            }
            if !key.is_less(prev_k) {
                return Index(prev);
            }
            return self.insert(key, value);
        }
        if hint_k.is_less(&key) {
            let next = self.nodes[h as usize].next;
            if next == NIL {
                return Index(self.attach_child(key, value, h, false));
            }
            let next_k = &self.nodes[next as usize].kv.as_ref().unwrap().0;
            if key.is_less(next_k) {
                let (parent, left) = if self.nodes[h as usize].right == NIL {
                    (h, false)
                } else {
                    (next, true)
                };
                return Index(self.attach_child(key, value, parent, left));
            }
            if !next_k.is_less(&key) {
                return Index(next);
            }
            return self.insert(key, value);
        }
        hint
    }

    pub(crate) fn remove_by_index(&mut self, cursor_index: &mut Option<Index>) -> Option<(K, V)> {
        let z = (*cursor_index)?.0;
        if (z as usize) >= self.nodes.len() || self.nodes[z as usize].kv.is_none() {
            return None;
        }
        let prev = self.nodes[z as usize].prev;
        let next = self.nodes[z as usize].next;
        *cursor_index = if prev != NIL {
            Some(Index(prev))
        } else if next != NIL {
            Some(Index(next))
        } else {
            None
        };

        if prev != NIL {
            self.nodes[prev as usize].next = next;
        } else {
            self.head = next;
        }
        if next != NIL {
            self.nodes[next as usize].prev = prev;
        } else {
            self.tail = prev;
        }

        self.unlink_rb_node(z);
        let kv = self.nodes[z as usize].kv.take();
        self.nodes[z as usize].next = self.free_head;
        self.free_head = z;
        self.len -= 1;
        kv
    }

    pub(crate) fn iter(&self) -> RbIter<'_, K, V> {
        RbIter {
            tree: self,
            front: self.head,
            back: self.tail,
            remaining: self.len,
        }
    }

    fn alloc_node(&mut self, key: K, value: V, parent: u32, prev: u32, next: u32) -> u32 {
        self.len += 1;
        let node = RbNode {
            kv: Some((key, value)),
            parent,
            left: NIL,
            right: NIL,
            prev,
            next,
            is_red: true,
        };
        if self.free_head != NIL {
            let idx = self.free_head;
            self.free_head = self.nodes[idx as usize].next;
            self.nodes[idx as usize] = node;
            idx
        } else {
            if self.nodes.is_empty() {
                self.nodes.reserve(64);
            }
            let idx = self.nodes.len() as u32;
            self.nodes.push(node);
            idx
        }
    }

    fn attach_child(&mut self, key: K, value: V, parent: u32, attach_left: bool) -> u32 {
        let (prev, next) = if attach_left {
            (self.nodes[parent as usize].prev, parent)
        } else {
            (parent, self.nodes[parent as usize].next)
        };
        let idx = self.alloc_node(key, value, parent, prev, next);
        if attach_left {
            debug_assert_eq!(self.nodes[parent as usize].left, NIL);
            self.nodes[parent as usize].left = idx;
        } else {
            debug_assert_eq!(self.nodes[parent as usize].right, NIL);
            self.nodes[parent as usize].right = idx;
        }
        if prev != NIL {
            self.nodes[prev as usize].next = idx;
        } else {
            self.head = idx;
        }
        if next != NIL {
            self.nodes[next as usize].prev = idx;
        } else {
            self.tail = idx;
        }
        self.insert_fixup(idx);
        idx
    }
}

mod balance;
mod fixup;
pub(crate) use fixup::RbIter;
