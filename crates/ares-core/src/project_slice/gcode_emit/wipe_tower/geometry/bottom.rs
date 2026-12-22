//! `Print.cpp:7213–7249::WipeTowerData::construct_mesh` bottom only;
//! rendering meshes are outside the byte-output boundary.
use super::super::{data::Data, plate_position, route::shared_printable_polygons};
use super::{cone_base, rounding, scaled};
use crate::{
    ProcessWipeTowerWallType, ProjectSettings, SliceError,
    geometry::{
        BoundingBox, ClipperError, CoordinateScale, JoinType, Point, Polygon,
        difference_polygons_paths, intersection_polygons_paths, offset_paths, union_polygons_paths,
    },
    options::format_number,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

const EPSILON: f32 = 1e-4;

impl Data {
    /// `Print.cpp:5628–5644`: validate the generated bottom for every tower/wall type.
    pub(in crate::project_slice::gcode_emit) fn validate_printable_bottom(
        &self,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<(), SliceError> {
        let settings = &traversal.resolved.views.full;
        let print = &settings.process.print;
        let scale = traversal.scale;
        let geometry_error =
            |error| SliceError::InvalidInput(format!("wipe tower mesh bottom: {error:?}"));
        let mut bottom = self
            .bottom_polygon(settings, scale)
            .map_err(geometry_error)?;
        if bottom.points().is_empty() {
            return Ok(());
        }
        let angle = std::f64::consts::PI * print.wipe_tower_rotation_angle.0 / 180.0;
        let (sin, cos) = angle.sin_cos();
        bottom.rotate(cos, sin);
        let [tower_x, tower_y] = plate_position(traversal);
        let (origin_x, origin_y) = traversal.project.plate_origin();
        let [x, y] = [tower_x + origin_x, tower_y + origin_y]
            .map(|axis| (axis / scale.factor()).round() as i64);
        for point in bottom.points_mut() {
            *point = Point::new(point.x() + x, point.y() + y);
        }
        let footprint_bounds = BoundingBox::from_polygon(&bottom);
        let bottom = std::slice::from_ref(&bottom);
        let slicing_error = |message: &str| SliceError::Slicing {
            message: message.to_owned(),
            plate_index: traversal.project.first_plate_id(),
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
        };
        let printable = shared_printable_polygons(settings, scale).map_err(geometry_error)?;
        if !printable.is_empty()
            && !difference_polygons_paths(bottom, &printable)
                .map_err(geometry_error)?
                .is_empty()
        {
            let footprint_bounds =
                footprint_bounds.expect("placed wipe tower footprint is non-empty");
            let printable_bounds = BoundingBox::from_polygons(&printable)
                .expect("shared printable polygons are non-empty");
            let footprint_record = format!(
                "wipe tower footprint [{},{}]-[{},{}] leaves printable [{},{}]-[{},{}]",
                format_number(scale.unscale(footprint_bounds.min().x())),
                format_number(scale.unscale(footprint_bounds.min().y())),
                format_number(scale.unscale(footprint_bounds.max().x())),
                format_number(scale.unscale(footprint_bounds.max().y())),
                format_number(scale.unscale(printable_bounds.min().x())),
                format_number(scale.unscale(printable_bounds.min().y())),
                format_number(scale.unscale(printable_bounds.max().x())),
                format_number(scale.unscale(printable_bounds.max().y())),
            );
            return Err(SliceError::WipeTowerOutsidePrintableArea {
                message: "Prime tower is partially outside the printable area, and it cannot be printed.\n"
                    .to_owned(),
                footprint_record,
                plate_index: traversal.project.first_plate_id(),
                layer_height: f64::from(settings.process.object.layer_height.0 as f32),
                wall_loops: settings.process.region.wall_loops.0,
                sparse_infill_density: f64::from(
                    settings.process.region.sparse_infill_density.0 as f32,
                ),
            });
        }
        let excluded = &settings.printer.remaining.bed_exclude_area.0;
        if excluded.len() < 3 {
            return Ok(());
        }
        let exclusion = Polygon::new(
            excluded
                .iter()
                .map(|p| Point::new((p.x / scale.factor()) as i64, (p.y / scale.factor()) as i64))
                .collect(),
        );
        if !intersection_polygons_paths(&[exclusion], bottom)
            .map_err(geometry_error)?
            .is_empty()
        {
            return Err(slicing_error(
                "Prime tower is too close to an exclusion area, and collisions will be caused.\n",
            ));
        }
        Ok(())
    }

    pub(in crate::project_slice::gcode_emit) fn bottom_polygon(
        &self,
        settings: &ProjectSettings,
        scale: CoordinateScale,
    ) -> Result<Polygon, ClipperError> {
        if self.width < EPSILON || self.depth < EPSILON || self.height < EPSILON {
            return Ok(Polygon::new(Vec::new()));
        }
        let print = &settings.process.print;
        let is_rib = print.wipe_tower_wall_type == ProcessWipeTowerWallType::Rib;
        let rib_short = self.rib_length < EPSILON;
        let cone_angle =
            if !self.type1 && print.wipe_tower_wall_type == ProcessWipeTowerWallType::Cone {
                f64::from(print.wipe_tower_cone_angle.0 as f32)
            } else {
                0.0
            };
        if cone_angle > f64::from(EPSILON) && (!is_rib || rib_short) {
            let mut bottom =
                cone_base_polygon(self.width, self.depth, self.height, cone_angle, scale)?;
            bottom = miter_offset(&bottom, self.brim_width, scale)?;
            Ok(bottom)
        } else if !is_rib || rib_short {
            Ok(Polygon::new(
                [
                    [-self.brim_width, -self.brim_width],
                    [self.width + self.brim_width, -self.brim_width],
                    [self.width + self.brim_width, self.depth + self.brim_width],
                    [-self.brim_width, self.depth + self.brim_width],
                ]
                .map(|point| scaled(point, scale))
                .to_vec(),
            ))
        } else {
            let mut bottom = self.rib_section(scale);
            if print.wipe_tower_fillet_wall.0 {
                bottom = rounding::round_polygon(&bottom, scale);
            }
            bottom = miter_offset(&bottom, self.brim_width, scale)?;
            let rib_offset = scaled(self.rib_offset, scale);
            for point in bottom.points_mut() {
                *point = Point::new(point.x() + rib_offset.x(), point.y() + rib_offset.y());
            }
            Ok(bottom)
        }
    }

    /// `WipeTower.cpp:1364–1403::rib_section`, distinct from Type2's wall union.
    fn rib_section(&self, scale: CoordinateScale) -> Polygon {
        let width = self.width;
        let depth = self.depth;
        let theta = (width / depth).atan();
        let w = self.rib_width / 2.0;
        let diagonal = (width * width + depth * depth).sqrt();
        let length = (self.rib_length - diagonal) / 2.0;
        let d1 = [width / diagonal, depth / diagonal];
        let d2 = [-width / diagonal, depth / diagonal];
        let corner = |p: [f32; 2], d: [f32; 2], l: f32, side: f32| {
            [p[0] + d[0] * l - d[1] * side, p[1] + d[1] * l + d[0] * side]
        };
        let mut points = [
            [0.0, w / theta.sin()],
            corner([0.0, 0.0], d1, -length, w),
            corner([0.0, 0.0], d1, -length, -w),
            [w / theta.cos(), 0.0],
            [width - w / theta.cos(), 0.0],
            corner([width, 0.0], d2, -length, w),
            corner([width, 0.0], d2, -length, -w),
            [width, w / theta.sin()],
            [width, depth - w / theta.sin()],
            corner([width, depth], d1, length, -w),
            corner([width, depth], d1, length, w),
            [width - w / theta.cos(), depth],
            [w / theta.cos(), depth],
            corner([0.0, depth], d2, length, -w),
            corner([0.0, depth], d2, length, w),
            [0.0, depth - w / theta.sin()],
        ]
        .map(|point| scaled(point, scale))
        .to_vec();
        points.dedup();
        if points.first() == points.last() {
            points.pop();
        }
        Polygon::new(points)
    }
}

fn miter_offset(
    polygon: &Polygon,
    width: f32,
    scale: CoordinateScale,
) -> Result<Polygon, ClipperError> {
    let offset = offset_paths(
        std::slice::from_ref(polygon),
        (f64::from(width) / scale.factor()) as f32,
        JoinType::Miter,
        3.0,
    )?;
    Ok(offset.into_iter().next().unwrap_or_else(|| polygon.clone()))
}

/// `WipeTower2.cpp:2157–2188::cone_base_polygon`.
fn cone_base_polygon(
    width: f32,
    depth: f32,
    height: f32,
    angle: f64,
    scale: CoordinateScale,
) -> Result<Polygon, ClipperError> {
    let width = f64::from(width);
    let depth = f64::from(depth);
    let height = f64::from(height);
    let new_scale =
        |x: f64, y: f64| Point::new((x / scale.factor()) as i64, (y / scale.factor()) as i64);
    let box_polygon = Polygon::new(vec![
        new_scale(0.0, 0.0),
        new_scale(width, 0.0),
        new_scale(width, depth),
        new_scale(0.0, depth),
    ]);
    if angle <= f64::from(EPSILON)
        || height <= f64::from(EPSILON)
        || width <= f64::from(EPSILON)
        || depth <= f64::from(EPSILON)
    {
        return Ok(box_polygon);
    }
    let (radius, x_scale) = cone_base(width, height, depth, angle);
    if radius <= f64::from(EPSILON) {
        return Ok(box_polygon);
    }
    let center = (width / 2.0, depth / 2.0);
    let mut points = Vec::new();
    let mut alpha = 0.0_f64;
    while alpha < 2.0 * std::f64::consts::PI {
        points.push(new_scale(
            center.0 + radius * (alpha.cos() / x_scale),
            center.1 + radius * alpha.sin(),
        ));
        alpha += std::f64::consts::PI / 20.0;
    }
    let union = union_polygons_paths(&[box_polygon.clone(), Polygon::new(points)])?;
    Ok(union.into_iter().next().unwrap_or(box_polygon))
}
