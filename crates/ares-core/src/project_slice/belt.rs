//! BeltTransformPipeline and belt print admission.

pub(crate) mod back_transform;
pub(super) mod kinematics;

use crate::{
    BeltRotationAxis, Point3d, ProjectObject, ProjectVolume, ProjectVolumeType, RemapAxis,
    SliceError, geometry::CoordinateScale, options::PrinterRemainingOptions, project::Transform3d,
};

pub(super) const EPSILON: f64 = 1e-4;

mod active_purge;
mod admission;
pub(crate) mod brim;
pub(super) use active_purge::{align_active_purge_plans, planner_active};
pub(super) use admission::admit;
pub(super) mod floor_context;

fn model_parts(source: &ProjectObject) -> impl Iterator<Item = &ProjectVolume> {
    source.volumes().iter().filter(|volume| {
        volume.volume_type() == ProjectVolumeType::ModelPart
            && !volume.mesh().triangles().is_empty()
    })
}

#[derive(Clone, Copy)]
pub(super) struct BeltRotation {
    axis: BeltRotationAxis,
    sin: f64,
    cos: f64,
}

impl BeltRotation {
    pub(super) fn from_printer(printer: &PrinterRemainingOptions) -> Option<Self> {
        let axis = printer.belt_slice_rotation;
        let angle = printer.belt_slice_rotation_angle.0;
        // BeltTransform.hpp:56–60 includes in-plane rotation.
        (printer.belt_printer.0 && axis != BeltRotationAxis::None && angle.abs() > EPSILON).then(
            || {
                let (sin, cos) = back_transform::deg2rad(angle).sin_cos();
                Self { axis, sin, cos }
            },
        )
    }

    pub(super) fn forward(self) -> Transform3d {
        back_transform::rotation_transform(self.axis, self.sin, self.cos)
    }
}

pub(super) fn remap_axes(printer: &PrinterRemainingOptions) -> [(usize, RemapAxis); 3] {
    [
        printer.gcode_remap_x,
        printer.gcode_remap_y,
        printer.gcode_remap_z,
    ]
    .map(|axis| {
        let index = match axis {
            RemapAxis::PosX | RemapAxis::NegX | RemapAxis::RevX => 0,
            RemapAxis::PosY | RemapAxis::NegY | RemapAxis::RevY => 1,
            RemapAxis::PosZ | RemapAxis::NegZ | RemapAxis::RevZ => 2,
        };
        (index, axis)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BeltSlice {
    pub(super) height: f64,
    pub(super) centered_transform: Transform3d,
    pub(super) print_z_offset: f64,
    pub(super) floor: Option<BeltFloor>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BeltFloor {
    axis: usize,
    shear: f64,
    shift: f64,
}

impl BeltFloor {
    pub(super) fn height(self, xy: [f64; 2], z: f64, width: f64) -> f64 {
        z - (self.shear * xy[self.axis] + self.shift) - 0.5 * width * self.shear.abs()
    }
}

impl BeltSlice {
    pub(super) fn new(
        rotation: BeltRotation,
        source: &ProjectObject,
        group: &crate::project::effective_config::types::ResolvedPrintObjectConfig,
        scale: CoordinateScale,
        plate_origin: (f64, f64),
    ) -> Result<Self, SliceError> {
        let center = super::centering::center(source, group, scale)?;
        let center = Point3d::new(scale.unscale(center.x()), scale.unscale(center.y()), 0.);
        let centered = group
            .transform
            .pretranslated(Point3d::new(-center.x, -center.y, 0.));
        let forward = rotation.forward();
        let rotated = forward.then(centered);
        let mut lower = [f64::INFINITY; 3];
        let mut upper = [f64::NEG_INFINITY; 3];
        let floor = match rotation.axis {
            BeltRotationAxis::X => Some((1, rotation.sin / rotation.cos)),
            BeltRotationAxis::Y => Some((0, -rotation.sin / rotation.cos)),
            BeltRotationAxis::None | BeltRotationAxis::Z => None,
        }
        .filter(|(_, shear)| rotation.cos.abs() > EPSILON && shear.abs() >= EPSILON)
        .map(|(axis, shear)| BeltFloor {
            axis,
            shear,
            shift: 0.,
        });
        let floor_z = |p: Point3d| floor.map_or(0., |floor| floor.shear * [p.x, p.y][floor.axis]);
        let margin = floor.map_or(0., |floor| 10. * floor.shear.abs());
        let mut min_z = f64::INFINITY;
        for volume in model_parts(source) {
            let local = centered.then(volume.transform());
            let rotated_volume = rotated.then(volume.transform());
            for &vertex in volume.mesh().vertices() {
                let point = local.transform_point(vertex);
                let xyz = [point.x, point.y, point.z];
                lower = std::array::from_fn(|i| lower[i].min(xyz[i]));
                upper = std::array::from_fn(|i| upper[i].max(xyz[i]));
                let rotated_point = rotated_volume.transform_point(vertex);
                min_z = min_z.min(rotated_point.z).min(floor_z(rotated_point));
            }
        }
        let belt_min_z = min_z - margin;
        let lift = (-belt_min_z).max(0.);
        // BeltTransform.cpp:151–168 estimates the below-footprint floor from
        // the eight bbox corners, while BeltSliceStrategy.cpp scans the mesh.
        let (mut bottom, mut top) = (f64::INFINITY, f64::NEG_INFINITY);
        let bounds = [lower, upper];
        for corner in 0..8 {
            let [x, y, z] = std::array::from_fn(|i| bounds[(corner >> i) & 1][i]);
            let point = forward.transform_point(Point3d::new(x, y, z));
            bottom = bottom.min(point.z).min(floor_z(point));
            top = top.max(point.z);
        }
        // PrintObjectSlice.cpp:995–1025 accumulates the three terms separately.
        let mut correction = belt_min_z.min(0.);
        correction += forward.transform_point(center).z;

        let placed = source.instances()[group.instance_indices[0]]
            .transform()
            .transform_point(Point3d::new(0., 0., 0.));
        // PrintObjectSlice.cpp:979-980: print_z uses the instance shift on its plate;
        // GCodeWriter subtracts the plate origin from XY only.
        let placed = Point3d::new(placed.x - plate_origin.0, placed.y - plate_origin.1, 0.);
        // The scaled bed shift is the instance shift with its integer center removed.
        let shift = |mm| {
            scale
                .checked_scale(mm)
                .map(|coord| scale.unscale(coord))
                .ok_or_else(super::raw_intersections::coordinate_error)
        };
        let d = Point3d::new(shift(placed.x)?, shift(placed.y)?, 0.);
        let rotated_d = forward.transform_point(d);
        let delta = Point3d::new(rotated_d.x - d.x, rotated_d.y - d.y, rotated_d.z - d.z);
        correction += delta.z;
        let print_z_offset = if correction.abs() > EPSILON {
            correction
        } else {
            0.
        };
        // PrintObjectSlice.cpp:910–921,1035–1041: lift the plane, then
        // shift it by the same correction as Layer::print_z.
        Ok(Self {
            height: top - (bottom - margin),
            centered_transform: rotated.pretranslated(Point3d::new(0., 0., lift)),
            print_z_offset,
            floor: floor.map(|floor| BeltFloor {
                shift: lift + print_z_offset,
                ..floor
            }),
        })
    }
}
