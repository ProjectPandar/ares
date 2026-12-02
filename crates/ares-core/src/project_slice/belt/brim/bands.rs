//! `BeltBrim.cpp`: cross-belt lines and per-line bead dimensions.

use super::{Band, BandPath, BeltFloorContext, CoordinateScale, Frame, cutoff_band, geometry};
use crate::{
    geometry::{
        BoundingBox, ClipperError, ExPolygon, JoinType, Point, Polygon, Polyline,
        difference_open_polylines, intersection_open_polylines, offset_open_paths,
        union_polygons_paths,
    },
    project_slice::{
        belt::EPSILON,
        chain_polylines,
        extrusion_coverage::support_by_spacing,
        perimeters::{classic::traversal::PostClassicTraversalPrintObject, flow::ordinary_volume},
        support_material::InstalledSupportLayer,
    },
};

pub(super) struct Context<'a> {
    pub(super) floor: BeltFloorContext,
    pub(super) frame: Frame,
    pub(super) bounds: BoundingBox,
    pub(super) scale: CoordinateScale,
    pub(super) pitch: i64,
    pub(super) anchor: i64,
    pub(super) region: Vec<Polygon>,
    pub(super) objects: &'a [PostClassicTraversalPrintObject],
    pub(super) shifts: &'a [Point],
    pub(super) owner: usize,
    pub(super) support: &'a [InstalledSupportLayer],
}

impl Context<'_> {
    pub(super) fn band(
        &self,
        (print_z, height): (f64, f64),
        inset: f64,
    ) -> Result<Band, ClipperError> {
        let mut band = Band {
            print_z,
            height,
            paths: Vec::new(),
            areas: Vec::new(),
        };
        let scale = self.scale;
        let scaled = |u| scale.scaled_delta(u) as i64;
        let (lo, hi) = cutoff_band(self.floor, (print_z, height));
        let stretch = self.frame.stretch();
        let nominal_pitch = scale.unscale(self.pitch) * stretch;
        let band_pitch = (hi - lo) * stretch;
        let wall_clearance = (0.5 * height + inset * self.frame.shear.abs()).max(0.1 * height);
        let steep = band_pitch <= 1.5 * nominal_pitch + EPSILON;
        let line_pitch = if steep { band_pitch } else { nominal_pitch };
        let wall_u = scaled(self.floor.cutoff_u(print_z - wall_clearance));
        let first_u = if steep {
            wall_u
        } else {
            let lo = scaled(lo);
            lo + (self.anchor - lo).rem_euclid(self.pitch)
        };
        let end_u = if steep { wall_u + 1 } else { scaled(hi) };
        let obstacles = self.obstacles((print_z, 0.5 * height))?;
        let margin = scaled(EPSILON) + 1;
        let v0 = self.frame.v(self.bounds.min()) - margin;
        let v1 = self.frame.v(self.bounds.max()) + margin;
        let mut previous = None::<i64>;
        let mut lattice = first_u;
        while lattice < end_u {
            let u = lattice;
            lattice += self.pitch;
            let clearance = if steep {
                wall_clearance
            } else {
                (print_z - self.floor.floor_print_z(scale.unscale(u))).min(height)
            };
            let (u, clearance) = if clearance < wall_clearance {
                (wall_u, wall_clearance)
            } else {
                (u, clearance)
            };
            if previous.is_some_and(|prev| u.abs_diff(prev) < (self.pitch / 2) as u64) {
                continue;
            }
            previous = Some(u);
            let line = Polyline::new(vec![self.frame.uv(u, v0), self.frame.uv(u, v1)]);
            let mut pieces = intersection_open_polylines(&[line], &self.region)?;
            if !obstacles.is_empty() {
                pieces = difference_open_polylines(&pieces, &obstacles)?;
            }
            let height = clearance as f32;
            let width = (f64::from(line_pitch as f32)
                + f64::from(height) * (1.0 - 0.25 * std::f64::consts::PI))
                as f32;
            let bead_lines = pieces
                .iter()
                .map(|p| Polygon::new(p.points().to_vec()))
                .collect::<Vec<_>>();
            let radius = 0.5 * scaled(f64::from(width)) as f32;
            band.areas.extend(
                offset_open_paths(&bead_lines, radius, JoinType::Square, 0.0)?
                    .into_iter()
                    .map(|p| ExPolygon::new(p, Vec::new())),
            );
            chain_polylines(&mut pieces, scale);
            band.paths
                .extend(pieces.into_iter().map(|polyline| BandPath {
                    polyline,
                    mm3_per_mm: ordinary_volume(width, height),
                    width,
                    height,
                }));
        }
        Ok(band)
    }

    fn obstacles(&self, (print_z, tolerance): (f64, f64)) -> Result<Vec<Polygon>, ClipperError> {
        let mut paths = Vec::new();
        let bounds = (print_z - tolerance, print_z + tolerance);
        for (index, (object, &shift)) in self.objects.iter().zip(self.shifts).enumerate() {
            self.append_model_obstacles(&mut paths, object, shift, bounds);
            if index != self.owner {
                continue;
            }
            // BeltBrim.cpp adds the owner's support even on a support-only layer.
            let index = self
                .support
                .partition_point(|layer| layer.print_z < bounds.0);
            if let Some(layer) = self
                .support
                .get(index)
                .filter(|layer| layer.print_z <= bounds.1)
            {
                paths.extend(support_by_spacing(&layer.support_fills, 0.0, self.scale)?);
            }
        }
        if paths.len() < 2 {
            Ok(paths)
        } else {
            union_polygons_paths(&paths)
        }
    }

    fn append_model_obstacles(
        &self,
        paths: &mut Vec<Polygon>,
        object: &PostClassicTraversalPrintObject,
        shift: Point,
        (lower, upper): (f64, f64),
    ) {
        let layers = object.physical_layers();
        let index = layers.partition_point(|layer| layer.print_z < lower);
        if layers.get(index).is_none_or(|layer| layer.print_z > upper) {
            return;
        }
        let slices = object.slices(index).unwrap_or_default();
        let owner_shift = self.shifts[self.owner];
        let dx = shift.x() - owner_shift.x();
        let dy = shift.y() - owner_shift.y();
        let translate = |p: Point| Point::new(p.x() + dx, p.y() + dy);
        let Some(bounds) = BoundingBox::from_expolygons(slices) else {
            return;
        };
        if !BoundingBox::new(translate(bounds.min()), translate(bounds.max())).overlap(self.bounds)
        {
            return;
        }
        paths.extend(geometry::rings(slices).map(|polygon| {
            Polygon::new(polygon.points().iter().copied().map(translate).collect())
        }));
    }
}
