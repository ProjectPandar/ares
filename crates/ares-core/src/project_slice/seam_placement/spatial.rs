mod bvh;

pub(super) use bvh::{FirstHitScratch, Hit, TriangleBvh};

use super::mesh::Vec3;

const NONE: usize = usize::MAX;
const HAS_LEFT_BIT: u32 = 1 << 31;
const RIGHT_MASK: u32 = 0x7FFF_FFFF;
const KD_EPSILON: f32 = 1e-4;

#[derive(Clone, Copy)]
struct KdNode {
    point: Vec3,
    index: u32,
    children: u32,
}

pub(super) struct PointKdTree {
    nodes: Vec<KdNode>,
}

impl PointKdTree {
    pub(super) fn new(points: &[Vec3]) -> Self {
        assert!(points.len() < RIGHT_MASK as usize);
        if points.is_empty() {
            return Self { nodes: Vec::new() };
        }
        let mut indices = (0..points.len()).collect::<Vec<_>>();
        let mut nodes = Vec::with_capacity(points.len());
        PointBuild {
            nodes: &mut nodes,
            input: &mut indices,
            points,
        }
        .build(0, (0, points.len() - 1));
        Self { nodes }
    }

    pub(super) fn preordered_indices(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        self.nodes.iter().map(|node| node.index as usize)
    }

    pub(super) fn in_radius_for_each(
        &self,
        _points: &[Vec3],
        target: Vec3,
        radius: f32,
        mut visit: impl FnMut(usize),
    ) {
        self.in_radius_for_each_node(target, radius, |_, original_index| visit(original_index));
    }

    pub(super) fn in_radius_for_each_node(
        &self,
        target: Vec3,
        radius: f32,
        visit: impl FnMut(usize, usize),
    ) {
        if self.nodes.is_empty() {
            return;
        }
        let radius_squared = radius * radius;
        let mut search = PointRadiusSearch {
            target,
            radius_squared,
            radius_eps: radius_squared + KD_EPSILON,
            visit,
        };
        search.visit::<0>(self, 0);
    }

    pub(super) fn closest(&self, _points: &[Vec3], target: Vec3) -> usize {
        if self.nodes.is_empty() {
            return NONE;
        }
        let mut search = PointClosestSearch {
            target,
            best: NONE,
            best_distance_squared: f32::MAX,
        };
        search.visit(self, 0, 0);
        search.best
    }
}

struct PointClosestSearch {
    target: Vec3,
    best: usize,
    best_distance_squared: f32,
}

impl PointClosestSearch {
    fn visit(&mut self, tree: &PointKdTree, node: usize, dimension: usize) {
        let entry = &tree.nodes[node];
        let distance_squared = (self.target - entry.point).norm_squared();
        if distance_squared <= self.best_distance_squared {
            self.best = entry.index as usize;
            self.best_distance_squared = distance_squared;
        }
        let children = entry.children;
        if children == 0 {
            return;
        }
        let delta = self.target.axis(dimension) - entry.point.axis(dimension);
        let both = delta * delta < self.best_distance_squared + KD_EPSILON;
        let next_dimension = (dimension + 1) % 3;
        if (children & HAS_LEFT_BIT) != 0 && (both || delta <= 0.0) {
            self.visit(tree, node + 1, next_dimension);
        }
        let right = (children & RIGHT_MASK) as usize;
        if right != 0 && (both || delta > 0.0) {
            self.visit(tree, right, next_dimension);
        }
    }
}

struct PointRadiusSearch<F> {
    target: Vec3,
    radius_squared: f32,
    radius_eps: f32,
    visit: F,
}

impl<F: FnMut(usize, usize)> PointRadiusSearch<F> {
    fn visit<const DIM: usize>(&mut self, tree: &PointKdTree, node: usize) {
        let entry = &tree.nodes[node];
        if (self.target - entry.point).norm_squared() < self.radius_squared {
            (self.visit)(node, entry.index as usize);
        }
        let children = entry.children;
        if children == 0 {
            return;
        }
        let delta = component::<DIM>(self.target) - component::<DIM>(entry.point);
        let both = delta * delta < self.radius_eps;
        if (children & HAS_LEFT_BIT) != 0 && (both || delta <= 0.0) {
            self.visit_next::<DIM>(tree, node + 1);
        }
        let right = (children & RIGHT_MASK) as usize;
        if right != 0 && (both || delta > 0.0) {
            self.visit_next::<DIM>(tree, right);
        }
    }

    #[inline]
    fn visit_next<const DIM: usize>(&mut self, tree: &PointKdTree, node: usize) {
        match DIM {
            0 => self.visit::<1>(tree, node),
            1 => self.visit::<2>(tree, node),
            _ => self.visit::<0>(tree, node),
        }
    }
}

#[inline(always)]
fn component<const DIM: usize>(value: Vec3) -> f32 {
    match DIM {
        0 => value.x,
        1 => value.y,
        _ => value.z,
    }
}

struct PointBuild<'a> {
    nodes: &'a mut Vec<KdNode>,
    input: &'a mut [usize],
    points: &'a [Vec3],
}

impl PointBuild<'_> {
    fn build(&mut self, dimension: usize, range: (usize, usize)) {
        let (left, right) = range;
        if left == right {
            let idx = self.input[left];
            self.nodes.push(KdNode {
                point: self.points[idx],
                index: idx as u32,
                children: 0,
            });
            return;
        }
        let center = (left + right) / 2;
        self.partition(dimension, range, center);
        let idx = self.input[center];
        let node_pos = self.nodes.len();
        self.nodes.push(KdNode {
            point: self.points[idx],
            index: idx as u32,
            children: 0,
        });
        let next_dimension = (dimension + 1) % 3;
        let mut children = 0_u32;
        if center > left {
            children |= HAS_LEFT_BIT;
            self.build(next_dimension, (left, center - 1));
        }
        if center < right {
            let right_pos = self.nodes.len() as u32;
            children |= right_pos;
            self.build(next_dimension, (center + 1, right));
        }
        self.nodes[node_pos].children = children;
    }

    fn partition(&mut self, dimension: usize, range: (usize, usize), target: usize) {
        let (mut left, mut right) = range;
        while left < right {
            let center = (left + right) / 2;
            let mut left_value = self.points[self.input[left]].axis(dimension);
            let mut center_value = self.points[self.input[center]].axis(dimension);
            let mut right_value = self.points[self.input[right]].axis(dimension);
            if left_value > center_value {
                self.input.swap(left, center);
                std::mem::swap(&mut left_value, &mut center_value);
            }
            if left_value > right_value {
                self.input.swap(left, right);
                right_value = left_value;
            }
            if center_value > right_value {
                self.input.swap(center, right);
                center_value = right_value;
            }
            let pivot = center_value;
            if right <= left + 2 {
                break;
            }
            let pivot_index = self.partition_pass(center, (left, right), dimension, pivot);
            match target.cmp(&pivot_index) {
                std::cmp::Ordering::Less => right = pivot_index - 1,
                std::cmp::Ordering::Equal => break,
                std::cmp::Ordering::Greater => left = pivot_index + 1,
            }
        }
    }

    fn partition_pass(
        &mut self,
        center: usize,
        range: (usize, usize),
        dimension: usize,
        pivot: f32,
    ) -> usize {
        let (left, right) = range;
        let mut first = left;
        let mut last = right - 1;
        self.input.swap(center, last);
        loop {
            first += 1;
            while self.points[self.input[first]].axis(dimension) < pivot {
                first += 1;
            }
            last -= 1;
            while self.points[self.input[last]].axis(dimension) > pivot && first < last {
                last -= 1;
            }
            if first >= last {
                break;
            }
            self.input.swap(first, last);
        }
        self.input.swap(first, right - 1);
        first
    }
}
