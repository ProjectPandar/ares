//! Second-pass descent and ordered application from `TreeSupport.cpp:3157–3400`.

use std::collections::VecDeque;

use super::{
    data::TreeSupportData,
    drop_settings::DropSettings,
    grouping::Group,
    heights::LayerHeightData,
    line_cut::LineCutCache,
    movement,
    neighbor_movement::NeighborMovement,
    nodes::{NodeArena, NodeId, NodeSeed, NodeType},
};
use crate::{
    geometry::{
        BoundingBox, ClipperError, ExPolygon, Point, Polygon,
        clip_clipper_expolygons_with_subject_bbox, difference_ex_polygons,
    },
    project_slice::belt::floor_context::BeltFloorContext,
};

pub(super) struct DropPass<'a> {
    pub(super) group_index: usize,
    pub(super) arena: &'a mut NodeArena,
    pub(super) data: &'a mut TreeSupportData,
    pub(super) settings: &'a DropSettings,
    pub(super) current_height: &'a LayerHeightData,
    pub(super) next_height: &'a LayerHeightData,
    pub(super) next_nodes: &'a mut Vec<NodeId>,
    pub(super) unsupported: &'a mut VecDeque<NodeId>,
    pub(super) cuts: &'a mut LineCutCache,
    pub(super) buildplate_only: bool,
    pub(super) is_slim: bool,
    pub(super) is_strong: bool,
    pub(super) floor: Option<BeltFloorContext>,
}

enum DropResult {
    Skip,
    Invalidate,
    UnsupportedLeaf,
    Landed,
    Circle {
        seed: NodeSeed,
        parent_radius: f64,
        distance_to_outline: f64,
    },
    Polygon {
        children: Vec<(NodeSeed, ExPolygon)>,
        landed: bool,
    },
}

impl DropPass<'_> {
    pub(super) fn run(&mut self, group: &Group) -> Result<(), ClipperError> {
        // Neighbour movement reads post-merge validity throughout this group.
        let results = group
            .nodes
            .iter()
            .enumerate()
            .map(|(index, &id)| self.evaluate(id, group, index))
            .collect::<Result<Vec<_>, _>>()?;
        for (&id, result) in group.nodes.iter().zip(results) {
            self.apply(id, result);
        }
        Ok(())
    }

    fn evaluate(
        &mut self,
        id: NodeId,
        group: &Group,
        index: usize,
    ) -> Result<DropResult, ClipperError> {
        if !self.arena.nodes[id].valid {
            return Ok(DropResult::Skip);
        }
        if self.arena.nodes[id].node_type == NodeType::Polygon {
            return self.plan_polygon(id);
        }
        if let Some(result) = self.reject_buried(id)? {
            return Ok(result);
        }
        let center = NeighborMovement {
            arena: self.arena,
            settings: self.settings,
            cuts: self.cuts,
            is_slim: self.is_slim,
            is_strong: self.is_strong,
        }
        .for_node(id, group, index)?;
        let (outer, distance) = self.outward_direction(id)?;
        let node = &self.arena.nodes[id];
        let direction = if node.is_sharp_tail && node.distance_mm_to_top < 3.0 {
            node.skin_direction
        } else if distance > 0.0 {
            outer
        } else {
            center
        };
        let maximum = self.settings.move_distance(self.arena, id);
        let movement = movement::normal(
            direction,
            self.settings.scale.scaled_delta(maximum),
            self.settings.scale,
        );
        let position = self.arena.nodes[id].position;
        self.plan_circle(
            id,
            Point::new(position.x() + movement.x(), position.y() + movement.y()),
        )
    }

    fn plan_polygon(&mut self, id: NodeId) -> Result<DropResult, ClipperError> {
        let polygon = &self.arena.nodes[id].overhang;
        let bounds = BoundingBox::from_expolygon(polygon)
            .expect("polygon support node has a contour")
            .inflated(self.settings.scale.scaled_delta(0.0001) as i64);
        let collision = self.data.collision(0.0, self.next_height.object_layer)?;
        let clip = clip_clipper_expolygons_with_subject_bbox(collision, bounds);
        let polygons = difference_ex_polygons(std::slice::from_ref(polygon), &clip)?;
        let mut children = Vec::with_capacity(polygons.len());
        let mut landed = false;
        for polygon in polygons {
            // Support/TreeSupport.cpp:3191–3218 tests each surviving polygon separately.
            if self.floor.is_some_and(|floor| {
                floor.polygon_landed(
                    polygon.contour(),
                    self.next_height.print_z,
                    self.settings.scale,
                )
            }) {
                landed = true;
                continue;
            }
            children.push((
                self.next_seed(id, centroid(polygon.contour()), true),
                polygon,
            ));
        }
        Ok(DropResult::Polygon { children, landed })
    }

    fn reject_buried(&mut self, id: NodeId) -> Result<Option<DropResult>, ClipperError> {
        if self.group_index == 0 {
            return Ok(None);
        }
        let position = self.arena.nodes[id].position;
        if !movement::is_inside_any(
            self.data.collision(0.0, self.current_height.object_layer)?,
            position,
        ) {
            return Ok(None);
        }
        let radius = self.settings.node_radius(self.arena, id);
        let projected = movement::projection_onto(
            self.data.collision(0.0, self.current_height.object_layer)?,
            position,
        );
        let direction = Point::new(position.x() - projected.x(), position.y() - projected.y());
        if movement::distance_squared(direction, self.settings.scale) >= radius * radius {
            return Ok(Some(if self.buildplate_only {
                DropResult::UnsupportedLeaf
            } else {
                DropResult::Invalidate
            }));
        }
        if let Some(parent) = self.arena.nodes[id].parent
            && self
                .cuts
                .intersects(position, self.arena.nodes[parent].position)?
        {
            return Ok(Some(DropResult::Invalidate));
        }
        Ok(None)
    }

    fn outward_direction(&mut self, id: NodeId) -> Result<(Point, f64), ClipperError> {
        let node = &self.arena.nodes[id];
        let position = node.position;
        let radius = self
            .settings
            .radius(node.distance_mm_to_top + self.next_height.height);
        let avoidance = self.data.avoidance(radius, self.next_height.object_layer)?;
        let projected = movement::projection_onto(avoidance, position);
        let direction = Point::new(projected.x() - position.x(), projected.y() - position.y());
        let distance = movement::distance_squared(direction, self.settings.scale);
        let maximum = self.settings.max_move_distance;
        // Preserve the reference's unsigned 64-bit size_t SQ before conversion.
        let object_layer = self.current_height.object_layer as u64;
        let object_layer_squared = object_layer.wrapping_mul(object_layer) as f64;
        if self.cuts.is_cut(position, projected)?
            || distance > maximum * maximum * object_layer_squared
            || !movement::is_inside_any(avoidance, position)
        {
            let mut candidate = position;
            let between_samples = maximum + self.settings.radius_resolution + 0.0001;
            if movement::move_out(
                self.data.collision(radius, self.next_height.object_layer)?,
                &mut candidate,
                between_samples,
                between_samples,
                self.settings.scale,
            )? {
                let direction =
                    Point::new(candidate.x() - position.x(), candidate.y() - position.y());
                return Ok((
                    direction,
                    movement::distance_squared(direction, self.settings.scale),
                ));
            }
            return Ok((Point::new(0, 0), 0.0));
        }
        Ok((direction, distance))
    }

    fn plan_circle(&mut self, id: NodeId, position: Point) -> Result<DropResult, ClipperError> {
        // Support/TreeSupport.cpp:3351–3369 stops the whole circle before creating a child.
        if self.floor.is_some_and(|floor| {
            floor.circle_landed(
                (position, self.arena.nodes[id].radius),
                self.next_height.print_z,
                self.settings.scale,
            )
        }) {
            return Ok(DropResult::Landed);
        }
        let collision = self.data.collision(0.0, self.next_height.object_layer)?;
        let projected = movement::projection_onto(collision, position);
        // OrcaSlicer 2.5.0 TreeSupport.cpp:3359-3360 includes the XY clearance.
        let to_buildplate = !movement::is_inside_any(collision, position);
        let old_position = self.arena.nodes[id].position;
        let direction = Point::new(
            projected.x() - old_position.x(),
            projected.y() - old_position.y(),
        );
        let x = direction.x() as f64;
        let y = direction.y() as f64;
        let distance_to_outline = self.settings.scale.unscale(1) * (x * x + y * y).sqrt();
        Ok(DropResult::Circle {
            seed: self.next_seed(id, position, to_buildplate),
            parent_radius: self.arena.nodes[id].radius,
            distance_to_outline,
        })
    }

    fn apply(&mut self, id: NodeId, result: DropResult) {
        match result {
            DropResult::Skip => {}
            DropResult::Invalidate => self.arena.nodes[id].valid = false,
            DropResult::UnsupportedLeaf => self.unsupported.push_front(id),
            DropResult::Landed => self.arena.nodes[id].to_buildplate = false,
            DropResult::Circle {
                seed,
                parent_radius,
                distance_to_outline,
            } => {
                let next = self.arena.create_node(seed);
                let node = &mut self.arena.nodes[next];
                node.radius = parent_radius.max(node.radius.min(distance_to_outline));
                self.settings.move_distance(self.arena, next);
                self.next_nodes.push(next);
            }
            DropResult::Polygon { children, landed } => {
                if landed {
                    self.arena.nodes[id].to_buildplate = false;
                }
                for (seed, overhang) in children {
                    let next = self.arena.create_node(seed);
                    let node = &mut self.arena.nodes[next];
                    node.max_move_distance = 0.0;
                    node.overhang = overhang;
                    self.next_nodes.push(next);
                }
            }
        }
    }

    fn next_seed(&self, id: NodeId, position: Point, to_buildplate: bool) -> NodeSeed {
        let node = &self.arena.nodes[id];
        NodeSeed {
            position,
            distance_to_top: node.distance_to_top + 1,
            roof_layers_below: node.roof_layers_below - i32::from(node.distance_to_top >= 0),
            to_buildplate,
            parent: Some(id),
            print_z: self.next_height.print_z,
            height: self.next_height.height,
            distance_mm_to_top: 0.0,
            radius: 0.0,
        }
    }
}

// Polygon.cpp:141-156, with the rounded Point(Vec2d) constructor.
fn centroid(polygon: &Polygon) -> Point {
    let points = polygon.points();
    let mut previous = points[points.len() - 1];
    let mut area = 0.0;
    let mut x = 0.0;
    let mut y = 0.0;
    for &point in points {
        let cross = previous.x() as f64 * point.y() as f64 - previous.y() as f64 * point.x() as f64;
        area += cross;
        x += (previous.x() as f64 + point.x() as f64) * cross;
        y += (previous.y() as f64 + point.y() as f64) * cross;
        previous = point;
    }
    Point::new(
        (x / (3.0 * area)).round() as i64,
        (y / (3.0 * area)).round() as i64,
    )
}
