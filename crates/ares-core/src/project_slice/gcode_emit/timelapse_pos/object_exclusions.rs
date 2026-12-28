//! `TimelapsePosPicker.cpp:144–189,191–370,563–683`: instance exclusions,
//! raft bounds, camera/rod limits and the clear-to-X0 check.

use crate::geometry::{self, ClipperError, CoordinateScale, ExPolygon, FillRule, Point, Polygon};
use crate::project_slice::gcode_emit::footprint;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{
    bounding_box_polygon, camera_limit_polygon, expand_object_projection, scale_round, scale_trunc,
};

#[derive(Clone, Copy)]
pub(super) struct RealBBox {
    pub(super) min_x: f64,
    pub(super) min_y: f64,
    pub(super) max_x: f64,
    pub(super) max_y: f64,
    pub(super) min_z: f64,
    pub(super) max_z: f64,
}

struct InstanceProjection {
    min_z: i32,
    max_z: i32,
    polygon: Polygon,
}

#[derive(Default)]
struct Collected {
    projections: Vec<InstanceProjection>,
    cameras: Vec<Polygon>,
    sum_x: f64,
    sum_y: f64,
    count: usize,
}

pub(super) struct ExclusionSpec<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) xy_offset: (f64, f64),
    pub(super) clearance: f64,
    pub(super) object_list: &'a [usize],
    pub(super) current_object: Option<usize>,
    pub(super) by_object: bool,
    pub(super) z_target: Option<f32>,
}

pub(in crate::project_slice::gcode_emit) struct ObjectExclusions {
    projections: Vec<InstanceProjection>,
    camera: Vec<ExPolygon>,
    center: Point,
    scale: CoordinateScale,
}

fn collect_object(
    spec: &ExclusionSpec<'_>,
    offset: (f64, f64),
    object_index: usize,
    collected: &mut Collected,
) -> Result<(), ClipperError> {
    let (_, group) = spec.traversal.print_object_config(object_index);
    for instance_pos in 0..group.instance_indices.len() {
        collect_instance(spec, offset, object_index, instance_pos, collected)?;
    }
    Ok(())
}

fn collect_instance(
    spec: &ExclusionSpec<'_>,
    offset: (f64, f64),
    object_index: usize,
    instance_pos: usize,
    collected: &mut Collected,
) -> Result<(), ClipperError> {
    let scale = spec.traversal.scale;
    let bounds = real_instance_bbox(spec.traversal, object_index, instance_pos, offset);
    let rectangle = (bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y);
    if instance_pos == 0 {
        collected
            .cameras
            .push(camera_limit_polygon(rectangle, spec.clearance, scale));
    }
    // `get_objects_center` (:563–583): round endpoints into Points, halve in f32.
    let min_x = bounds.min_x.round() as i64;
    let max_x = bounds.max_x.round() as i64;
    let min_y = bounds.min_y.round() as i64;
    let max_y = bounds.max_y.round() as i64;
    collected.sum_x += f64::from(((min_x + max_x) as f32) / 2.0_f32);
    collected.sum_y += f64::from(((min_y + max_y) as f32) / 2.0_f32);
    collected.count += 1;
    // `collect_object_slices_data` (:166–183): the current
    // object never uses the taller-object expansion.
    let higher = spec.by_object
        && spec.z_target.is_some_and(|z_target| {
            spec.current_object != Some(object_index) && bounds.max_z > f64::from(z_target)
        });
    let polygon = bounding_box_polygon(rectangle, scale);
    if let Some(expanded) =
        expand_object_projection(&polygon, spec.by_object, higher, spec.clearance, scale)?
    {
        collected.projections.push(InstanceProjection {
            min_z: bounds.min_z as i32,
            max_z: bounds.max_z as i32,
            polygon: expanded,
        });
    }
    Ok(())
}

impl ObjectExclusions {
    pub(super) fn new(spec: ExclusionSpec<'_>) -> Result<Self, ClipperError> {
        // init (GCode.cpp:3412) takes the writer's float offset as coord_t.
        let scale = spec.traversal.scale;
        let offset = plate_offset(spec.xy_offset);
        let mut collected = Collected::default();
        for &object_index in spec.object_list {
            collect_object(&spec, offset, object_index, &mut collected)?;
        }
        let center = if collected.count == 0 {
            Point::new(0, 0)
        } else {
            let factor = scale.factor();
            Point::new(
                ((collected.sum_x / collected.count as f64) / factor) as i64,
                ((collected.sum_y / collected.count as f64) / factor) as i64,
            )
        };
        Ok(Self {
            projections: collected.projections,
            camera: geometry::union_ex_at(&collected.cameras, FillRule::NonZero, scale)?,
            center,
            scale,
        })
    }

    pub(super) fn center(&self) -> Point {
        self.center
    }

    pub(super) fn layer_slices(
        &self,
        (low, high): (i32, i32),
    ) -> Result<Vec<ExPolygon>, ClipperError> {
        let projections = self
            .projections
            .iter()
            .filter(|instance| instance.min_z <= high && low <= instance.max_z)
            .map(|instance| instance.polygon.clone())
            .collect::<Vec<_>>();
        geometry::union_ex_at(&projections, FillRule::NonZero, self.scale)
    }

    pub(super) fn unplaceable(&self, range: (i32, i32)) -> Result<Vec<ExPolygon>, ClipperError> {
        let slices = self.layer_slices(range)?;
        if self.camera.is_empty() {
            Ok(slices)
        } else {
            geometry::union_expolygons_at(&slices, &self.camera, self.scale)
        }
    }

    pub(super) fn all_slices(&self) -> Result<Vec<ExPolygon>, ClipperError> {
        let projections = self
            .projections
            .iter()
            .map(|instance| instance.polygon.clone())
            .collect::<Vec<_>>();
        geometry::union_ex_at(&projections, FillRule::NonZero, self.scale)
    }

    pub(super) fn all_unplaceable(&self) -> Result<Vec<ExPolygon>, ClipperError> {
        let slices = self.all_slices()?;
        if self.camera.is_empty() {
            Ok(slices)
        } else {
            geometry::union_expolygons_at(&slices, &self.camera, self.scale)
        }
    }
}

pub(super) fn plate_offset((x, y): (f64, f64)) -> (f64, f64) {
    (f64::from((x as f32).trunc()), f64::from((y as f32).trunc()))
}

fn raft_height(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    resolved: &crate::project::effective_config::types::ResolvedProjectObject,
) -> f64 {
    if resolved.object.raft_layers.0 <= 0 {
        return 0.0;
    }
    let slicing = traversal.objects[object_index].slicing_parameters();
    let mut height = traversal
        .resolved
        .views
        .full
        .process
        .print
        .initial_layer_print_height
        .0;
    if slicing.base_raft_layers > 1 {
        height += (slicing.base_raft_layers - 1) as f64 * slicing.base_raft_layer_height;
    }
    if slicing.interface_raft_layers > 1 {
        height += (slicing.interface_raft_layers - 1) as f64 * slicing.interface_raft_layer_height;
    }
    if resolved.object.raft_layers.0 > 1 {
        height += slicing.contact_raft_layer_height;
    }
    height + slicing.gap_raft_object
}

pub(super) fn real_instance_bbox(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    instance_pos: usize,
    (offset_x, offset_y): (f64, f64),
) -> RealBBox {
    let (resolved, group) = traversal.print_object_config(object_index);
    let object = &traversal.project.objects()[resolved.source_object_index];
    let member = group.instance_indices[instance_pos];
    let instance = &object.instances()[member];
    let (min, max) = footprint::instance_model_bounds(object, instance)
        .expect("print instance has model-part bounds");
    RealBBox {
        min_x: min.x - offset_x,
        min_y: min.y - offset_y,
        max_x: max.x - offset_x,
        max_y: max.y - offset_y,
        min_z: min.z,
        max_z: max.z + raft_height(traversal, object_index, resolved),
    }
}

/// `TimelapsePosPicker.cpp:160` compares against `layer->object()`, which
/// for a shared print object is its sourcing object (`Print.cpp:3155-3180`).
pub(super) fn layer_object_index(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> usize {
    let (resolved, group) = traversal.print_object_config(object_index);
    let representative = group.representative;
    let transform = resolved
        .print_objects
        .iter()
        .position(|candidate| std::ptr::eq(candidate, group))
        .unwrap_or(0);
    if (resolved.source_object_index, transform) == representative {
        return object_index;
    }
    (0..traversal.objects.len())
        .find(|&index| {
            let (source, candidate) = traversal.print_object_config(index);
            source.source_object_index == representative.0
                && source
                    .print_objects
                    .iter()
                    .position(|item| std::ptr::eq(item, candidate))
                    == Some(representative.1)
        })
        .unwrap_or(object_index)
}

pub(super) fn object_center(
    traversal: &PreparedPostClassicTraversal,
    xy_offset: (f64, f64),
    object_index: usize,
) -> Point {
    let scale = traversal.scale;
    let bounds = real_instance_bbox(traversal, object_index, 0, plate_offset(xy_offset));
    let min_x = bounds.min_x.round() as i64;
    let max_x = bounds.max_x.round() as i64;
    let min_y = bounds.min_y.round() as i64;
    let max_y = bounds.max_y.round() as i64;
    Point::new(
        scale_round(((min_x + max_x) / 2) as f64, scale),
        scale_round(((min_y + max_y) / 2) as f64, scale),
    )
}

pub(super) struct RodInput<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) xy_offset: (f64, f64),
    pub(super) clearance: f64,
    pub(super) object_list: &'a [usize],
    pub(super) current_object: Option<usize>,
    pub(super) layer_z: f64,
    pub(super) writer_position: (f64, f64),
    pub(super) plate_height: i32,
    pub(super) plate_width: i32,
    pub(super) bed: &'a Polygon,
}

pub(super) fn rod_limit_areas(input: &RodInput<'_>) -> Result<Vec<ExPolygon>, ClipperError> {
    let scale = input.traversal.scale;
    let offset = plate_offset(input.xy_offset);
    let height_to_rod = input
        .traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .extruder_clearance_height_to_rod
        .0 as i32;
    let rod_limit_height = f64::from(height_to_rod) + input.layer_z;
    let radius = input.clearance as f32;
    let mut candidates = Vec::new();
    for &object_index in input.object_list {
        if input.current_object == Some(object_index) {
            continue;
        }
        let (_, group) = input.traversal.print_object_config(object_index);
        if group.instance_indices.is_empty() {
            continue;
        }
        let bounds = real_instance_bbox(input.traversal, object_index, 0, offset);
        if bounds.max_z >= rod_limit_height {
            candidates.push((
                bounds.min_y - f64::from(radius),
                bounds.max_y + f64::from(radius),
            ));
        }
    }
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    candidates.sort_by(|left, right| {
        left.0
            .total_cmp(&right.0)
            .then_with(|| left.1.total_cmp(&right.1))
    });
    let mut ranges = vec![(0i32, 0i32)];
    for (min_y, max_y) in candidates {
        if f64::from(ranges.last().expect("nonempty ranges").1) >= min_y {
            ranges.last_mut().expect("nonempty ranges").1 = max_y as i32;
        } else {
            ranges.push((min_y as i32, max_y as i32));
        }
    }
    if ranges.last().expect("nonempty ranges").1 < input.plate_height {
        ranges.push((input.plate_height, input.plate_height));
    }
    let curr_scaled_y = scale_trunc(input.writer_position.1, scale);
    let current_y = (scale.unscale(curr_scaled_y) - offset.1).round() as i64;
    let mut gap = None;
    for index in 1..ranges.len() {
        if current_y >= i64::from(ranges[index - 1].1) && current_y <= i64::from(ranges[index].0) {
            gap = Some((ranges[index - 1].1, ranges[index].0));
            break;
        }
    }
    let Some((lower_y, upper_y)) = gap else {
        return Ok(vec![ExPolygon::new(input.bed.clone(), Vec::new())]);
    };
    let width = scale_round(f64::from(input.plate_width), scale);
    let height = scale_round(f64::from(input.plate_height), scale);
    let lower = scale_round(f64::from(lower_y), scale);
    let upper = scale_round(f64::from(upper_y), scale);
    Ok(vec![
        ExPolygon::new(
            Polygon::new(vec![
                Point::new(0, 0),
                Point::new(width, 0),
                Point::new(width, lower),
                Point::new(0, lower),
            ]),
            Vec::new(),
        ),
        ExPolygon::new(
            Polygon::new(vec![
                Point::new(0, upper),
                Point::new(width, upper),
                Point::new(width, height),
                Point::new(0, height),
            ]),
            Vec::new(),
        ),
    ])
}
