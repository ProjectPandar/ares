mod beading;
mod domains;

use crate::{
    arachne::{
        extrusion_line::ExtrusionJunction,
        skeletal::{EdgeId, StorageId},
    },
    geometry::Point,
};

use super::{super::SkeletalTrapezoidation, toolpaths::SegmentConditions};

struct QuadJunctionSides {
    from: Vec<ExtrusionJunction>,
    to: Vec<ExtrusionJunction>,
    quad_end: EdgeId,
}

impl SkeletalTrapezoidation<'_> {
    pub(super) fn generate_junctions(&mut self) {
        let edges = self.graph.active_edges().collect::<Vec<_>>();
        for edge in edges {
            let Some(junctions) = self.junctions_for_edge(edge) else {
                continue;
            };
            let id = StorageId::from_index(self.extrusion_junction_storage.len());
            self.extrusion_junction_storage.push(junctions);
            self.graph.edge_mut(edge).data.set_extrusion_junctions(id);
        }
    }

    pub(super) fn get_quad_max_r_edge_to(&self, quad_start: EdgeId) -> EdgeId {
        assert!(self.graph.edge(quad_start).prev.is_none());
        let mut selected = None;
        let mut max_radius = -1;
        let mut current = Some(quad_start);
        while let Some(edge) = current {
            let to = self.graph.edge(edge).to.unwrap();
            let radius = self.graph.node(to).data.distance_to_boundary;
            if radius > max_radius {
                max_radius = radius;
                selected = Some(edge);
            }
            current = self.graph.edge(edge).next;
        }
        let mut selected = selected.unwrap();
        let half_edge = self.graph.edge(selected);
        if half_edge.next.is_none() {
            let from = half_edge.from.unwrap();
            let to = half_edge.to.unwrap();
            let epsilon = self.config.coordinate_scale.checked_scale(0.005).unwrap();
            if self.graph.node(to).data.distance_to_boundary - epsilon
                < self.graph.node(from).data.distance_to_boundary
            {
                selected = half_edge.prev.unwrap();
            }
        }
        assert!(self.graph.edge(selected).next.is_some());
        selected
    }

    pub(super) fn connect_quad_junctions_with_passed(
        &mut self,
        quad_start: EdgeId,
        force_new_path: bool,
        passed_odd_edges: &mut Vec<bool>,
    ) {
        // SkeletalTrapezoidation.cpp:2026-2041 warns and continues when side counts or
        // perimeter indices mismatch in release builds.
        let sides = self.quad_junction_sides(quad_start);
        let segment_count = sides.from.len().min(sides.to.len());
        let from_node = self.graph.edge(quad_start).to.unwrap();
        let to_node = self.graph.edge(sides.quad_end).from.unwrap();
        let tolerance = self.config.coordinate_scale.checked_scale(0.005).unwrap();
        let central_edge = self.graph.edge(quad_start).next.unwrap();
        let opposite_central_edge = self.graph.edge(central_edge).twin.unwrap();
        for reverse_index in 0..segment_count {
            let from = sides.from[sides.from.len() - 1 - reverse_index];
            let to = sides.to[sides.to.len() - 1 - reverse_index];
            let innermost = reverse_index == segment_count - 1;
            let from_data = &self.graph.node(from_node).data;
            let to_data = &self.graph.node(to_node).data;
            let from_is_odd = from_data.bead_count > 0
                && from_data.bead_count % 2 == 1
                && from_data.transition_ratio == 0.0
                && innermost
                && point_is_near(from.point, self.graph.node(from_node).point, tolerance);
            let to_is_odd = to_data.bead_count > 0
                && to_data.bead_count % 2 == 1
                && to_data.transition_ratio == 0.0
                && innermost
                && point_is_near(to.point, self.graph.node(to_node).point, tolerance);
            let is_odd = from_is_odd && to_is_odd;
            if is_odd
                && passed_odd_edges
                    .get(opposite_central_edge.0)
                    .copied()
                    .unwrap_or(false)
            {
                continue;
            }
            if central_edge.0 >= passed_odd_edges.len() {
                passed_odd_edges.resize(central_edge.0 + 1, false);
            }
            passed_odd_edges[central_edge.0] = true;
            self.add_toolpath_segment(
                from,
                to,
                SegmentConditions {
                    is_odd,
                    force_new_path,
                    from_is_three_way: from_is_odd
                        && self.graph.node_is_multi_intersection(from_node),
                    to_is_three_way: to_is_odd && self.graph.node_is_multi_intersection(to_node),
                },
            );
        }
    }

    fn quad_junction_sides(&mut self, quad_start: EdgeId) -> QuadJunctionSides {
        let edge_to_peak = self.get_quad_max_r_edge_to(quad_start);
        let edge_from_peak = self.graph.edge(edge_to_peak).next.unwrap();
        let opposite_edge = self.graph.edge(edge_from_peak).twin.unwrap();
        self.ensure_edge_junction_storage(edge_to_peak);
        self.ensure_edge_junction_storage(opposite_edge);
        // SkeletalTrapezoidation.cpp:2005-2024 warns and continues if adjacent edges have
        // further links in release builds.
        let mut from = self.edge_junctions(edge_to_peak);
        if let Some(previous) = self.graph.edge(edge_to_peak).prev {
            from = append_adjacent_junctions(from, self.edge_junctions(previous));
        }
        let mut to = self.edge_junctions(opposite_edge);
        if let Some(next) = self.graph.edge(edge_from_peak).next {
            let adjacent = self.graph.edge(next).twin.unwrap();
            to = append_adjacent_junctions(to, self.edge_junctions(adjacent));
        }
        let mut quad_end = quad_start;
        while let Some(next) = self.graph.edge(quad_end).next {
            quad_end = next;
        }
        QuadJunctionSides { from, to, quad_end }
    }

    fn ensure_edge_junction_storage(&mut self, edge: EdgeId) {
        if self.graph.edge(edge).data.extrusion_junctions().is_some() {
            return;
        }
        let id = StorageId::from_index(self.extrusion_junction_storage.len());
        self.extrusion_junction_storage.push(Vec::new());
        self.graph.edge_mut(edge).data.set_extrusion_junctions(id);
    }

    fn edge_junctions(&self, edge: EdgeId) -> Vec<ExtrusionJunction> {
        let id = self.graph.edge(edge).data.extrusion_junctions().unwrap();
        self.extrusion_junction_storage[id.index()].clone()
    }

    fn junctions_for_edge(
        &mut self,
        edge: crate::arachne::skeletal::EdgeId,
    ) -> Option<Vec<ExtrusionJunction>> {
        let half_edge = self.graph.edge(edge);
        let from = half_edge.from.unwrap();
        let to = half_edge.to.unwrap();
        let end_radius = self.graph.node(from).data.distance_to_boundary;
        let start_radius = self.graph.node(to).data.distance_to_boundary;
        let from_bead_count = self.graph.node(from).data.bead_count;
        let to_bead_count = self.graph.node(to).data.bead_count;
        if end_radius >= start_radius || (from_bead_count == to_bead_count && from_bead_count >= 0)
        {
            return None;
        }
        let beading_id = self.get_or_create_beading(to);
        let beading = &self.beading_storage[beading_id.index()];
        // SkeletalTrapezoidation.cpp:1765-1769 warns and continues if total_thickness < start_R * 2.
        let mut junctions = Vec::new();
        let locations = &beading.beading.toolpath_locations;
        let mut junction_index = (locations.len().max(1) - 1) / 2;
        while junction_index < locations.len() && locations[junction_index] > start_radius + 1 {
            if junction_index == 0 {
                junction_index = locations.len();
                break;
            }
            junction_index -= 1;
        }
        let snap_distance = self.config.coordinate_scale.checked_scale(0.005).unwrap();
        if junction_index + 1 < locations.len()
            && locations[junction_index + 1] <= start_radius + snap_distance
            && beading.beading.total_thickness < start_radius + snap_distance
        {
            junction_index += 1;
        }
        while junction_index < locations.len() {
            let bead_radius = locations[junction_index];
            if bead_radius < end_radius {
                break;
            }
            let point = if bead_radius > start_radius - snap_distance {
                self.graph.node(to).point
            } else {
                interpolate_point(
                    self.graph.node(to).point,
                    self.graph.node(from).point,
                    bead_radius - start_radius,
                    end_radius - start_radius,
                )
            };
            junctions.push(ExtrusionJunction::new(
                point,
                beading.beading.bead_widths[junction_index],
                junction_index,
            ));
            if junction_index == 0 {
                break;
            }
            junction_index -= 1;
        }
        Some(junctions)
    }
}

fn interpolate_point(start: Point, end: Point, numerator: i64, denominator: i64) -> Point {
    let coordinate = |start: i64, end: i64| {
        start + (((end - start) as i128 * numerator as i128) / denominator as i128) as i64
    };
    Point::new(
        coordinate(start.x(), end.x()),
        coordinate(start.y(), end.y()),
    )
}

fn point_is_near(left: Point, right: Point, tolerance: i64) -> bool {
    let dx = left.x() - right.x();
    let dy = left.y() - right.y();
    (dx as i128 * dx as i128 + dy as i128 * dy as i128) < tolerance as i128 * tolerance as i128
}

fn append_adjacent_junctions(
    mut junctions: Vec<ExtrusionJunction>,
    adjacent: Vec<ExtrusionJunction>,
) -> Vec<ExtrusionJunction> {
    while junctions
        .last()
        .zip(adjacent.first())
        .is_some_and(|(current, next)| current.perimeter_index <= next.perimeter_index)
    {
        junctions.pop();
    }
    junctions.extend(adjacent);
    junctions
}
