// SPDX-License-Identifier:BSL-1.0

use super::{LessKey, NIL, RbTree};

impl<K: LessKey, V> RbTree<K, V> {
    #[inline(always)]
    pub(super) fn is_red(&self, node: u32) -> bool {
        node != NIL && self.nodes[node as usize].is_red
    }

    pub(super) fn rotate_left(&mut self, x: u32) {
        let y = self.nodes[x as usize].right;
        let y_left = self.nodes[y as usize].left;
        self.nodes[x as usize].right = y_left;
        if y_left != NIL {
            self.nodes[y_left as usize].parent = x;
        }
        let x_parent = self.nodes[x as usize].parent;
        self.nodes[y as usize].parent = x_parent;
        if x_parent == NIL {
            self.root = y;
        } else if self.nodes[x_parent as usize].left == x {
            self.nodes[x_parent as usize].left = y;
        } else {
            self.nodes[x_parent as usize].right = y;
        }
        self.nodes[y as usize].left = x;
        self.nodes[x as usize].parent = y;
    }

    pub(super) fn rotate_right(&mut self, x: u32) {
        let y = self.nodes[x as usize].left;
        let y_right = self.nodes[y as usize].right;
        self.nodes[x as usize].left = y_right;
        if y_right != NIL {
            self.nodes[y_right as usize].parent = x;
        }
        let x_parent = self.nodes[x as usize].parent;
        self.nodes[y as usize].parent = x_parent;
        if x_parent == NIL {
            self.root = y;
        } else if self.nodes[x_parent as usize].right == x {
            self.nodes[x_parent as usize].right = y;
        } else {
            self.nodes[x_parent as usize].left = y;
        }
        self.nodes[y as usize].right = x;
        self.nodes[x as usize].parent = y;
    }

    fn transplant(&mut self, u: u32, v: u32) {
        let u_parent = self.nodes[u as usize].parent;
        if u_parent == NIL {
            self.root = v;
        } else if self.nodes[u_parent as usize].left == u {
            self.nodes[u_parent as usize].left = v;
        } else {
            self.nodes[u_parent as usize].right = v;
        }
        if v != NIL {
            self.nodes[v as usize].parent = u_parent;
        }
    }

    pub(super) fn insert_fixup(&mut self, mut z: u32) {
        while self.is_red(self.nodes[z as usize].parent) {
            let p = self.nodes[z as usize].parent;
            let g = self.nodes[p as usize].parent;
            if p == self.nodes[g as usize].left {
                let u = self.nodes[g as usize].right;
                if self.is_red(u) {
                    self.nodes[p as usize].is_red = false;
                    self.nodes[u as usize].is_red = false;
                    self.nodes[g as usize].is_red = true;
                    z = g;
                } else {
                    if z == self.nodes[p as usize].right {
                        z = p;
                        self.rotate_left(z);
                    }
                    let p = self.nodes[z as usize].parent;
                    let g = self.nodes[p as usize].parent;
                    self.nodes[p as usize].is_red = false;
                    self.nodes[g as usize].is_red = true;
                    self.rotate_right(g);
                }
            } else {
                let u = self.nodes[g as usize].left;
                if self.is_red(u) {
                    self.nodes[p as usize].is_red = false;
                    self.nodes[u as usize].is_red = false;
                    self.nodes[g as usize].is_red = true;
                    z = g;
                } else {
                    if z == self.nodes[p as usize].left {
                        z = p;
                        self.rotate_right(z);
                    }
                    let p = self.nodes[z as usize].parent;
                    let g = self.nodes[p as usize].parent;
                    self.nodes[p as usize].is_red = false;
                    self.nodes[g as usize].is_red = true;
                    self.rotate_left(g);
                }
            }
        }
        self.nodes[self.root as usize].is_red = false;
    }

    pub(super) fn unlink_rb_node(&mut self, z: u32) {
        let z_left = self.nodes[z as usize].left;
        let z_right = self.nodes[z as usize].right;
        let (x, x_parent, removed_red);
        if z_left == NIL {
            removed_red = self.nodes[z as usize].is_red;
            x = z_right;
            x_parent = self.nodes[z as usize].parent;
            self.transplant(z, z_right);
        } else if z_right == NIL {
            removed_red = self.nodes[z as usize].is_red;
            x = z_left;
            x_parent = self.nodes[z as usize].parent;
            self.transplant(z, z_left);
        } else {
            let mut y = z_right;
            while self.nodes[y as usize].left != NIL {
                y = self.nodes[y as usize].left;
            }
            removed_red = self.nodes[y as usize].is_red;
            x = self.nodes[y as usize].right;
            if self.nodes[y as usize].parent == z {
                x_parent = y;
            } else {
                x_parent = self.nodes[y as usize].parent;
                self.transplant(y, x);
                self.nodes[y as usize].right = z_right;
                self.nodes[z_right as usize].parent = y;
            }
            self.transplant(z, y);
            self.nodes[y as usize].left = z_left;
            self.nodes[z_left as usize].parent = y;
            self.nodes[y as usize].is_red = self.nodes[z as usize].is_red;
        }
        if !removed_red {
            self.delete_fixup(x, x_parent);
        }
    }
}
