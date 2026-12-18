// SPDX-License-Identifier:BSL-1.0

use super::{LessKey, NIL, RbTree};

pub(crate) struct RbIter<'a, K, V> {
    pub(super) tree: &'a RbTree<K, V>,
    pub(super) front: u32,
    pub(super) back: u32,
    pub(super) remaining: usize,
}

impl<'a, K, V> Iterator for RbIter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let node = &self.tree.nodes[self.front as usize];
        self.front = node.next;
        self.remaining -= 1;
        let (k, v) = node.kv.as_ref().unwrap();
        Some((k, v))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<K, V> DoubleEndedIterator for RbIter<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let node = &self.tree.nodes[self.back as usize];
        self.back = node.prev;
        self.remaining -= 1;
        let (k, v) = node.kv.as_ref().unwrap();
        Some((k, v))
    }
}

impl<K, V> ExactSizeIterator for RbIter<'_, K, V> {}

impl<K: LessKey, V> RbTree<K, V> {
    pub(super) fn delete_fixup(&mut self, mut x: u32, mut x_parent: u32) {
        if self.root == NIL {
            return;
        }
        while x != self.root && !self.is_red(x) {
            if x == self.nodes[x_parent as usize].left {
                let mut w = self.nodes[x_parent as usize].right;
                if self.is_red(w) {
                    self.nodes[w as usize].is_red = false;
                    self.nodes[x_parent as usize].is_red = true;
                    self.rotate_left(x_parent);
                    w = self.nodes[x_parent as usize].right;
                }
                let wl = self.nodes[w as usize].left;
                let wr = self.nodes[w as usize].right;
                if !self.is_red(wl) && !self.is_red(wr) {
                    self.nodes[w as usize].is_red = true;
                    x = x_parent;
                    x_parent = self.nodes[x as usize].parent;
                } else {
                    if !self.is_red(wr) {
                        if wl != NIL {
                            self.nodes[wl as usize].is_red = false;
                        }
                        self.nodes[w as usize].is_red = true;
                        self.rotate_right(w);
                        w = self.nodes[x_parent as usize].right;
                    }
                    self.nodes[w as usize].is_red = self.nodes[x_parent as usize].is_red;
                    self.nodes[x_parent as usize].is_red = false;
                    let wr = self.nodes[w as usize].right;
                    if wr != NIL {
                        self.nodes[wr as usize].is_red = false;
                    }
                    self.rotate_left(x_parent);
                    x = self.root;
                    break;
                }
            } else {
                let mut w = self.nodes[x_parent as usize].left;
                if self.is_red(w) {
                    self.nodes[w as usize].is_red = false;
                    self.nodes[x_parent as usize].is_red = true;
                    self.rotate_right(x_parent);
                    w = self.nodes[x_parent as usize].left;
                }
                let wl = self.nodes[w as usize].left;
                let wr = self.nodes[w as usize].right;
                if !self.is_red(wr) && !self.is_red(wl) {
                    self.nodes[w as usize].is_red = true;
                    x = x_parent;
                    x_parent = self.nodes[x as usize].parent;
                } else {
                    if !self.is_red(wl) {
                        if wr != NIL {
                            self.nodes[wr as usize].is_red = false;
                        }
                        self.nodes[w as usize].is_red = true;
                        self.rotate_left(w);
                        w = self.nodes[x_parent as usize].left;
                    }
                    self.nodes[w as usize].is_red = self.nodes[x_parent as usize].is_red;
                    self.nodes[x_parent as usize].is_red = false;
                    let wl = self.nodes[w as usize].left;
                    if wl != NIL {
                        self.nodes[wl as usize].is_red = false;
                    }
                    self.rotate_right(x_parent);
                    x = self.root;
                    break;
                }
            }
        }
        if x != NIL {
            self.nodes[x as usize].is_red = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Index, LessKey, NIL, RbTree};
    use std::collections::BTreeMap;

    impl LessKey for i32 {
        fn is_less(&self, other: &Self) -> bool {
            self < other
        }
    }

    fn verify_invariants(tree: &RbTree<i32, i32>) {
        if tree.root == NIL {
            assert_eq!(tree.len(), 0);
            assert_eq!(tree.head, NIL);
            assert_eq!(tree.tail, NIL);
            return;
        }
        assert!(!tree.nodes[tree.root as usize].is_red);
        assert_eq!(tree.nodes[tree.root as usize].parent, NIL);

        fn check_node(tree: &RbTree<i32, i32>, u: u32, parent: u32) -> (usize, usize) {
            if u == NIL {
                return (1, 0);
            }
            let node = &tree.nodes[u as usize];
            assert!(node.kv.is_some());
            assert_eq!(node.parent, parent);
            if node.is_red {
                assert!(!tree.is_red(node.left));
                assert!(!tree.is_red(node.right));
            }
            let (bh_l, cnt_l) = check_node(tree, node.left, u);
            let (bh_r, cnt_r) = check_node(tree, node.right, u);
            assert_eq!(bh_l, bh_r);
            let bh = bh_l + usize::from(!node.is_red);
            (bh, cnt_l + cnt_r + 1)
        }

        let (_, count) = check_node(tree, tree.root, NIL);
        assert_eq!(count, tree.len());
    }

    #[test]
    fn rbtree_matches_btreemap_and_keeps_handles_stable() {
        let mut rb = RbTree::<i32, i32>::default();
        let mut bt = BTreeMap::<i32, Index>::new();
        let mut rng = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next_u32 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng as u32) % 200
        };

        for step in 0..2_000 {
            let k = next_u32() as i32;
            if step % 3 != 2 {
                let idx = if let Some((&hk, &hi)) = bt.range(k..).next() {
                    let _ = hk;
                    rb.insert_with_hint(k, k * 10, hi)
                } else {
                    rb.insert(k, k * 10)
                };
                let _ = bt.entry(k).or_insert(idx);
            } else if let Some(&idx) = bt.get(&k) {
                let _ = bt.remove(&k);
                let mut cur = Some(idx);
                let removed = rb.remove_by_index(&mut cur);
                assert_eq!(removed, Some((k, k * 10)));
            }
            verify_invariants(&rb);
            for (&ek, &eidx) in &bt {
                assert_eq!(rb.get_at(eidx), Some((&ek, &(ek * 10))));
            }
            let rb_items: Vec<(i32, i32)> = rb.iter().map(|(&a, &b)| (a, b)).collect();
            let bt_items: Vec<(i32, i32)> = bt.keys().map(|&a| (a, a * 10)).collect();
            assert_eq!(rb_items, bt_items);
        }
    }
}
