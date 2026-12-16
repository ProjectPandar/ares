//! `Print.cpp:5225–5254::WipeTowerData::construct_mesh` bottom only;
//! rendering meshes are outside the byte-output boundary.
use super::super::{data::Data, plate_position, route::shared_printable_polygons};
use super::{rounding, scaled};
use crate::{
    ProcessWipeTowerWallType, ProjectSettings, SliceError,
    geometry::{
        BoundingBox, ClipperError, CoordinateScale, JoinType, Point, Polygon,
        difference_polygons_paths, intersection_polygons_paths, offset_paths,
    },
    options::format_number,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

impl Data {
    /// `Print.cpp:5488–5489,5628–5644,7234–7243`: validate the generated Type1 rib bottom.
    pub(in crate::project_slice::gcode_emit) fn validate_printable_bottom(
        &self,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<(), SliceError> {
        let settings = &traversal.resolved.views.full;
        let print = &settings.process.print;
        if !self.type1
            || print.wipe_tower_wall_type != ProcessWipeTowerWallType::Rib
            || self.rib_length < 1e-4
        {
            return Ok(());
        }
        let scale = traversal.scale;
        let geometry_error =
            |error| SliceError::InvalidInput(format!("wipe tower mesh bottom: {error:?}"));
        let mut bottom = self
            .bottom_polygon(settings, scale)
            .map_err(geometry_error)?;
        if bottom.points().is_empty() {
            return Ok(());
        }
        let rib_offset = scaled(self.rib_offset, scale);
        for point in bottom.points_mut() {
            *point = Point::new(point.x() + rib_offset.x(), point.y() + rib_offset.y());
        }
        let angle = std::f64::consts::PI * print.wipe_tower_rotation_angle.0 / 180.0;
        let (sin, cos) = angle.sin_cos();
        bottom.rotate(cos, sin);
        let [x, y] = plate_position(traversal).map(|axis| (axis / scale.factor()).round() as i64);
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
        if self.width < 1e-4 || self.depth < 1e-4 || self.height < 1e-4 {
            return Ok(Polygon::new(Vec::new()));
        }
        let print = &settings.process.print;
        if print.wipe_tower_wall_type != ProcessWipeTowerWallType::Rib || self.rib_length < 1e-4 {
            // Preserve the source's asymmetric four corners, not a brim rectangle.
            return Ok(Polygon::new(
                [
                    [-self.brim_width, -self.brim_width],
                    [self.width + self.brim_width, 0.0],
                    [self.width + self.brim_width, self.depth + self.brim_width],
                    [0.0, self.depth],
                ]
                .map(|point| scaled(point, scale))
                .to_vec(),
            ));
        }
        let mut bottom = self.rib_section(scale);
        if print.wipe_tower_fillet_wall.0 {
            bottom = rounding::round_polygon(&bottom, scale);
        }
        let brim = offset_paths(
            std::slice::from_ref(&bottom),
            (f64::from(self.brim_width) / scale.factor()) as f32,
            JoinType::Miter,
            3.0,
        )?;
        if let Some(first) = brim.into_iter().next() {
            bottom = first;
        }
        // Callers place this polygon in their own coordinate frame.
        Ok(bottom)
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
