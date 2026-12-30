//! Compact facet and incidence storage shared by the ordered hull state.

use smallvec::SmallVec;

use super::{Facet, Id, Point};

pub(super) type List = SmallVec<[Id; 3]>;
pub(super) type ShortList = SmallVec<[Id; 1]>;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(super) struct Incidence(SmallVec<[Id; 8]>);

impl Incidence {
    pub(super) fn insert(&mut self, id: Id) -> bool {
        match self.0.binary_search(&id) {
            Ok(_) => false,
            Err(index) => {
                self.0.insert(index, id);
                true
            }
        }
    }

    pub(super) fn remove(&mut self, id: &Id) -> bool {
        match self.0.binary_search(id) {
            Ok(index) => {
                self.0.remove(index);
                true
            }
            Err(_) => false,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn contains(&self, id: &Id) -> bool {
        self.0.binary_search(id).is_ok()
    }

    pub(super) fn iter(&self) -> std::slice::Iter<'_, Id> {
        self.0.iter()
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct FacetFlags(u16);

impl std::ops::Deref for Facet {
    type Target = FacetFlags;
    fn deref(&self) -> &FacetFlags {
        &self.flags
    }
}

impl std::ops::DerefMut for Facet {
    fn deref_mut(&mut self) -> &mut FacetFlags {
        &mut self.flags
    }
}

impl FacetFlags {
    pub(super) fn ridge_set_exists(&self) -> bool {
        self.0 & 1 != 0
    }
    pub(super) fn set_ridge_set_exists(&mut self, value: bool) {
        if value {
            self.0 |= 1;
        } else {
            self.0 &= !1;
        }
    }
    pub(super) fn has_plane(&self) -> bool {
        self.0 & 2 != 0
    }
    pub(super) fn set_has_plane(&mut self, value: bool) {
        if value {
            self.0 |= 2;
        } else {
            self.0 &= !2;
        }
    }
    pub(super) fn top(&self) -> bool {
        self.0 & 4 != 0
    }
    pub(super) fn set_top(&mut self, value: bool) {
        if value {
            self.0 |= 4;
        } else {
            self.0 &= !4;
        }
    }
    pub(super) fn not_furthest(&self) -> bool {
        self.0 & 8 != 0
    }
    pub(super) fn set_not_furthest(&mut self, value: bool) {
        if value {
            self.0 |= 8;
        } else {
            self.0 &= !8;
        }
    }
    pub(super) fn visible(&self) -> bool {
        self.0 & 16 != 0
    }
    pub(super) fn set_visible(&mut self, value: bool) {
        if value {
            self.0 |= 16;
        } else {
            self.0 &= !16;
        }
    }
    pub(super) fn coplanar_horizon(&self) -> bool {
        self.0 & 32 != 0
    }
    pub(super) fn set_coplanar_horizon(&mut self, value: bool) {
        if value {
            self.0 |= 32;
        } else {
            self.0 &= !32;
        }
    }
    pub(super) fn merge_horizon(&self) -> bool {
        self.0 & 64 != 0
    }
    pub(super) fn set_merge_horizon(&mut self, value: bool) {
        if value {
            self.0 |= 64;
        } else {
            self.0 &= !64;
        }
    }
    pub(super) fn simplicial(&self) -> bool {
        self.0 & 128 != 0
    }
    pub(super) fn set_simplicial(&mut self, value: bool) {
        if value {
            self.0 |= 128;
        } else {
            self.0 &= !128;
        }
    }
    pub(super) fn is_new(&self) -> bool {
        self.0 & 256 != 0
    }
    pub(super) fn set_new(&mut self, value: bool) {
        if value {
            self.0 |= 256;
        } else {
            self.0 &= !256;
        }
    }
    pub(super) fn flipped(&self) -> bool {
        self.0 & 512 != 0
    }
    pub(super) fn set_flipped(&mut self, value: bool) {
        if value {
            self.0 |= 512;
        } else {
            self.0 &= !512;
        }
    }
    pub(super) fn tested(&self) -> bool {
        self.0 & 1024 != 0
    }
    pub(super) fn set_tested(&mut self, value: bool) {
        if value {
            self.0 |= 1024;
        } else {
            self.0 &= !1024;
        }
    }
    pub(super) fn keep_centrum(&self) -> bool {
        self.0 & 2048 != 0
    }
    pub(super) fn set_keep_centrum(&mut self, value: bool) {
        if value {
            self.0 |= 2048;
        } else {
            self.0 &= !2048;
        }
    }
    pub(super) fn new_merge(&self) -> bool {
        self.0 & 4096 != 0
    }
    pub(super) fn set_new_merge(&mut self, value: bool) {
        if value {
            self.0 |= 4096;
        } else {
            self.0 &= !4096;
        }
    }
    pub(super) fn degenerate(&self) -> bool {
        self.0 & 8192 != 0
    }
    pub(super) fn set_degenerate(&mut self, value: bool) {
        if value {
            self.0 |= 8192;
        } else {
            self.0 &= !8192;
        }
    }
    pub(super) fn redundant(&self) -> bool {
        self.0 & 16384 != 0
    }
    pub(super) fn set_redundant(&mut self, value: bool) {
        if value {
            self.0 |= 16384;
        } else {
            self.0 &= !16384;
        }
    }
    pub(super) fn centrum_set(&self) -> bool {
        self.0 & 32768 != 0
    }
    pub(super) fn set_centrum_set(&mut self, value: bool) {
        if value {
            self.0 |= 32768;
        } else {
            self.0 &= !32768;
        }
    }
    pub(super) fn initial(top: bool) -> Self {
        let mut flags = Self::default();
        flags.set_top(top);
        flags.set_simplicial(true);
        flags
    }
}
#[derive(Default)]
pub(super) struct FacetBuffers {
    neighbors: Vec<List>,
    ridges: Vec<Vec<Id>>,
    outside: Vec<ShortList>,
    coplanar: Vec<ShortList>,
}

impl FacetBuffers {
    pub(super) fn take_neighbors(&mut self, values: impl Into<List>) -> List {
        let mut list = self.neighbors.pop().unwrap_or_default();
        list.clear();
        list.extend(values.into());
        list
    }

    pub(super) fn take_ridges(&mut self) -> Vec<Id> {
        let mut list = self.ridges.pop().unwrap_or_default();
        list.clear();
        list
    }

    pub(super) fn take_outside(&mut self) -> ShortList {
        let mut list = self.outside.pop().unwrap_or_default();
        list.clear();
        list
    }

    pub(super) fn take_coplanar(&mut self) -> ShortList {
        let mut list = self.coplanar.pop().unwrap_or_default();
        list.clear();
        list
    }

    pub(super) fn recycle_neighbors(&mut self, mut list: List) {
        if list.spilled() {
            list.clear();
            self.neighbors.push(list);
        }
    }

    pub(super) fn recycle_ridges(&mut self, mut list: Vec<Id>) {
        if list.capacity() > 0 {
            list.clear();
            self.ridges.push(list);
        }
    }

    pub(super) fn recycle_outside(&mut self, mut list: ShortList) {
        if list.spilled() {
            list.clear();
            self.outside.push(list);
        }
    }

    pub(super) fn recycle_coplanar(&mut self, mut list: ShortList) {
        if list.spilled() {
            list.clear();
            self.coplanar.push(list);
        }
    }
}

pub(super) fn recompute_furthest(facet: &mut Facet, points: &[Point]) {
    let mut maximum = (0, -f64::MAX);
    for (i, &point) in facet.outside.iter().enumerate() {
        let dist = facet.distance(points[point]);
        if dist > maximum.1 {
            maximum = (i, dist);
        }
    }
    let point = facet.outside.swap_remove(maximum.0);
    facet.outside.push(point);
    facet.furthest = maximum.1;
    facet.set_not_furthest(false);
}

pub(super) trait IdSet {
    fn remove_id(&mut self, id: Id);
}

impl IdSet for List {
    fn remove_id(&mut self, id: Id) {
        if let Some(index) = self.iter().position(|&i| i == id) {
            self.swap_remove(index);
        }
    }
}

impl IdSet for Vec<Id> {
    fn remove_id(&mut self, id: Id) {
        if let Some(index) = self.iter().position(|&i| i == id) {
            self.swap_remove(index);
        }
    }
}

pub(super) fn remove<T: IdSet>(set: &mut T, id: Id) {
    set.remove_id(id);
}
