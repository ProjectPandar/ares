//! Cut-plane grabbers and Shift cut line (`GLGizmoCut.cpp:1754-1900,3840-3906`).

use super::{CutPlaneState, PlaterSession};
use crate::SliceError;
use crate::plater::eigen;
use crate::project::{Point3d, Transform3d, rotation_transform};

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlaneDragMove {
    pub axis: u8,
    pub start: [f64; 3],
    pub ray_origin: [f64; 3],
    pub ray_direction: [f64; 3],
    pub snap: bool,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlaneDragRotate {
    pub axis: u8,
    pub start_rotation: [f64; 9],
    pub ray_origin: [f64; 3],
    pub ray_direction: [f64; 3],
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlaneCutLine {
    pub begin: [f64; 3],
    pub end: [f64; 3],
    pub ray_direction: [f64; 3],
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f64; 3]) -> Result<[f64; 3], SliceError> {
    if !v.iter().all(|value| value.is_finite()) {
        return Err(SliceError::InvalidInput("the ray must be finite".into()));
    }
    let length = dot(v, v).sqrt();
    if length == 0.0 {
        return Err(SliceError::InvalidInput("the ray direction is zero".into()));
    }
    Ok(v.map(|value| value / length))
}

fn column(transform: Transform3d, axis: usize) -> [f64; 3] {
    let m = transform.as_matrix();
    [m[0][axis], m[1][axis], m[2][axis]]
}

fn angle_axis(axis: usize, angle: f64) -> Transform3d {
    let mut angles = [0.0; 3];
    angles[axis] = angle;
    eigen::rotation_transform(angles)
}

fn unit_z_rotation(target: [f64; 3]) -> Transform3d {
    let [tx, ty, tz] = target;
    let w = 1.0 + tz;
    if w < 1e-12 {
        return Transform3d::from_rows([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
    }
    let norm = (tx * tx + ty * ty + w * w).sqrt();
    let (x, y, z, w) = (-ty / norm, tx / norm, 0.0, w / norm);
    let m = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    Transform3d::from_rows([
        [m[0][0], m[0][1], m[0][2], 0.0],
        [m[1][0], m[1][1], m[1][2], 0.0],
        [m[2][0], m[2][1], m[2][2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn project_connector(
    position: [f64; 3],
    offset: [f64; 3],
    normal: [f64; 3],
    plane_offset: f64,
) -> [f64; 3] {
    let world = [
        position[0] + offset[0],
        position[1] + offset[1],
        position[2] + offset[2],
    ];
    let distance = -dot(normal, world) + plane_offset;
    [
        position[0] + normal[0] * distance,
        position[1] + normal[1] * distance,
        position[2] + normal[2] * distance,
    ]
}

impl PlaterSession {
    pub(super) fn sync_connectors_to_plane(&mut self) {
        let Some(edit) = self.cut_plane.as_ref() else {
            return;
        };
        let center = edit.center;
        let normal = edit.normal();
        let object = edit.object;
        let instance = edit.instance;
        let offset = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.instances().get(instance))
            .map(|selected| {
                selected
                    .transform()
                    .transform_point(Point3d::new(0.0, 0.0, 0.0))
            })
            .map(|point| [point.x, point.y, point.z]);
        let Some(offset) = offset else {
            return;
        };
        let plane_offset = dot(normal, center);
        if let Some(item) = self.project.objects_mut().get_mut(object) {
            for connector in item.cut_connectors_mut() {
                connector.position =
                    project_connector(connector.position, offset, normal, plane_offset);
            }
        }
    }

    /// Clicking the cut plane flips its normal (`GLGizmoCut3D::flip_cut_plane`).
    pub fn cut_plane_flip(&mut self) -> Result<CutPlaneState, SliceError> {
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        edit.rotation =
            edit.rotation
                .then(eigen::rotation_transform([std::f64::consts::PI, 0.0, 0.0]));
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    /// `GLGizmoCut3D::shift_cut`: move the plane along its normal.
    pub fn cut_plane_shift(&mut self, delta: f64) -> Result<CutPlaneState, SliceError> {
        if !delta.is_finite() {
            return Err(SliceError::InvalidInput(
                "cut plane shift must be finite".into(),
            ));
        }
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let normal = edit.normal();
        let center = edit.center;
        let target = [
            center[0] + normal[0] * delta,
            center[1] + normal[1] * delta,
            center[2] + normal[2] * delta,
        ];
        edit.set_center(target)?;
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    /// `GLGizmoCut3D::dragging_grabber_move` (`GLGizmoCut.cpp:1754-1790`).
    pub fn cut_plane_drag_move(
        &mut self,
        request: CutPlaneDragMove,
    ) -> Result<CutPlaneState, SliceError> {
        if request.axis > 2 {
            return Err(SliceError::InvalidInput("unknown cut plane axis".into()));
        }
        let direction = normalize(request.ray_direction)?;
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let axis = column(edit.rotation, usize::from(request.axis));
        let axis = normalize(axis)?;
        let delta = sub(request.start, request.ray_origin);
        let along = dot(delta, direction);
        let inters = [
            request.ray_origin[0] + direction[0] * along,
            request.ray_origin[1] + direction[1] * along,
            request.ray_origin[2] + direction[2] * along,
        ];
        let mut projection = dot(sub(inters, request.start), axis);
        if request.snap {
            projection = projection.round();
        }
        let shift = axis.map(|value| value * projection);
        if shift != [0.0; 3] {
            edit.set_center([
                edit.center[0] + shift[0],
                edit.center[1] + shift[1],
                edit.center[2] + shift[2],
            ])?;
        }
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    /// `GLGizmoCut3D::dragging_grabber_rotation` (`GLGizmoCut.cpp:1792-1838`).
    pub fn cut_plane_drag_rotate(
        &mut self,
        request: CutPlaneDragRotate,
    ) -> Result<CutPlaneState, SliceError> {
        if request.axis > 2 {
            return Err(SliceError::InvalidInput("unknown cut plane axis".into()));
        }
        let start = rotation_transform(request.start_rotation);
        let direction = normalize(request.ray_direction)?;
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let half = std::f64::consts::FRAC_PI_2;
        let axis_transform = match request.axis {
            0 => angle_axis(2, half).then(angle_axis(1, -half)),
            1 => angle_axis(1, half).then(angle_axis(2, half)),
            _ => Transform3d::IDENTITY,
        };
        let local_m =
            axis_transform.then(start.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("cut plane rotation is singular".into())
            })?);
        let local_origin = local_m.transform_point(Point3d::new(
            request.ray_origin[0] - edit.center[0],
            request.ray_origin[1] - edit.center[1],
            request.ray_origin[2] - edit.center[2],
        ));
        let local_dir = local_m.without_translation().transform_point(Point3d::new(
            direction[0],
            direction[1],
            direction[2],
        ));
        if local_dir.z.abs() < 1e-12 || !local_dir.z.is_finite() {
            return Err(SliceError::InvalidInput(
                "the rotation ray misses the plane".into(),
            ));
        }
        let t = -local_origin.z / local_dir.z;
        let x = local_origin.x + local_dir.x * t;
        let y = local_origin.y + local_dir.y * t;
        let len = x.hypot(y);
        if len == 0.0 || !len.is_finite() {
            return Err(SliceError::InvalidInput(
                "the rotation ray misses the axis".into(),
            ));
        }
        let mut theta = (x / len).clamp(-1.0, 1.0).acos();
        if -y < 0.0 {
            theta = std::f64::consts::TAU - theta;
        }
        let state = edit.state();
        let two_pi = std::f64::consts::TAU;
        if state.snap_coarse_in <= len && len <= state.snap_coarse_out {
            let step = two_pi / 8.0;
            theta = step * (theta / step).round();
        } else if state.snap_fine_in <= len && len <= state.snap_fine_out {
            let step = two_pi / 72.0;
            theta = step * (theta / step).round();
        }
        if (theta - two_pi).abs() < 1e-12 {
            theta = 0.0;
        }
        if request.axis != 1 {
            theta += half;
        }
        if theta.abs() > 1e-12 {
            edit.rotation = start.then(angle_axis(usize::from(request.axis), theta));
        }
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    /// `GLGizmoCut3D::process_cut_line` (`GLGizmoCut.cpp:3840-3906`).
    pub fn cut_plane_cut_line(&mut self, request: CutPlaneCutLine) -> Result<bool, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let direction = normalize(request.ray_direction)?;
        let line = sub(request.end, request.begin);
        if dot(line, line).sqrt() < 3.0 {
            return Ok(false);
        }
        let cross_dir = cross(line, direction);
        let cross_dir = normalize(cross_dir)?;
        let rotation = unit_z_rotation(cross_dir);
        let target = sub(request.end, edit.initial_center);
        let along = dot(cross_dir, target);
        let new_center = [
            edit.initial_center[0] + cross_dir[0] * along,
            edit.initial_center[1] + cross_dir[1] * along,
            edit.initial_center[2] + cross_dir[2] * along,
        ];
        let (minimum, maximum) = edit.transformed_box(new_center, rotation)?;
        let instance_offset = self
            .project
            .objects()
            .get(edit.object)
            .and_then(|item| item.instances().get(edit.instance))
            .map(|selected| {
                selected
                    .transform()
                    .transform_point(Point3d::new(0.0, 0.0, 0.0))
            })
            .ok_or_else(|| SliceError::InvalidInput("there is no cut plane instance".into()))?;
        let inverse = rotation
            .try_inverse_affine()
            .ok_or_else(|| SliceError::InvalidInput("cut line rotation is singular".into()))?;
        let relative = inverse.transform_point(Point3d::new(
            new_center[0] - instance_offset.x,
            new_center[1] - instance_offset.y,
            new_center[2] - instance_offset.z,
        ));
        let corner = [
            relative.x + 0.5 * (minimum[0] + maximum[0]),
            relative.y + 0.5 * (minimum[1] + maximum[1]),
            relative.z + 0.5 * (minimum[2] + maximum[2]),
        ];
        let inside =
            (0..3).all(|axis| corner[axis] >= minimum[axis] && corner[axis] <= maximum[axis]);
        if !inside {
            return Ok(false);
        }
        let edit = self.cut_plane.as_mut().expect("cut plane was checked");
        edit.center = new_center;
        edit.rotation = rotation;
        self.sync_connectors_to_plane();
        Ok(true)
    }
}
