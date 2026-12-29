//! Cut plane frame (`GLGizmoCut3D::update_bb`, `set_center_pos`,
//! `get_cut_matrix`; `GLGizmoCut.cpp:1900-2030,3537-3578`).

use super::super::{PlaterSession, eigen, transformation};
use crate::SliceError;
use crate::project::{Point3d, ProjectVolumeType, Transform3d};

/// A plane center in bed millimetres and its column-major 3×3 rotation.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutFrame {
    pub center: [f64; 3],
    pub rotation: [f64; 9],
}

/// The cut-plane editor state exposed to the web (`CutPlaneState` JSON).
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutPlaneState {
    pub object: usize,
    pub instance: usize,
    pub center: [f64; 3],
    pub rotation: [f64; 9],
    pub rotation_degrees: [f64; 3],
    pub initial_center: [f64; 3],
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub radius: f64,
    pub plane_radius: f64,
    pub connection_length: f64,
    pub grabber_radius: f64,
    pub snap_coarse_in: f64,
    pub snap_coarse_out: f64,
    pub snap_fine_in: f64,
    pub snap_fine_out: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct CutPlaneEdit {
    pub(super) object: usize,
    pub(super) instance: usize,
    pub(super) center: [f64; 3],
    pub(super) rotation: Transform3d,
    pub(super) initial_center: [f64; 3],
    pub(super) bounds_min: [f64; 3],
    pub(super) bounds_max: [f64; 3],
    radius: f64,
}

fn column_major(transform: Transform3d) -> [f64; 9] {
    let m = transform.as_matrix();
    [
        m[0][0], m[1][0], m[2][0], m[0][1], m[1][1], m[2][1], m[0][2], m[1][2], m[2][2],
    ]
}

impl CutPlaneEdit {
    pub(super) fn state(&self) -> CutPlaneState {
        let radians = transformation::rotation(self.rotation);
        let connection_length = 0.5 * self.radius;
        let grabber_radius = connection_length * 0.85;
        let snap_coarse_in = grabber_radius / 3.0;
        CutPlaneState {
            object: self.object,
            instance: self.instance,
            center: self.center,
            rotation: column_major(self.rotation),
            rotation_degrees: radians.map(f64::to_degrees),
            initial_center: self.initial_center,
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
            radius: self.radius,
            plane_radius: 1.5 * self.radius,
            connection_length,
            grabber_radius,
            snap_coarse_in,
            snap_coarse_out: snap_coarse_in * 2.0,
            snap_fine_in: connection_length * 0.85,
            snap_fine_out: connection_length * 1.15,
        }
    }

    pub(super) fn normal(&self) -> [f64; 3] {
        let m = self.rotation.as_matrix();
        [m[0][2], m[1][2], m[2][2]]
    }

    pub(super) fn transformed_box(
        &self,
        center: [f64; 3],
        rotation: Transform3d,
    ) -> Result<([f64; 3], [f64; 3]), SliceError> {
        let inverse = rotation
            .try_inverse_affine()
            .ok_or_else(|| SliceError::InvalidInput("cut plane rotation is singular".into()))?;
        let mut minimum = [f64::INFINITY; 3];
        let mut maximum = [f64::NEG_INFINITY; 3];
        for index in 0..8 {
            let corner = Point3d::new(
                if index & 1 == 0 {
                    self.bounds_min[0]
                } else {
                    self.bounds_max[0]
                } - center[0],
                if index & 2 == 0 {
                    self.bounds_min[1]
                } else {
                    self.bounds_max[1]
                } - center[1],
                if index & 4 == 0 {
                    self.bounds_min[2]
                } else {
                    self.bounds_max[2]
                } - center[2],
            );
            let point = inverse.transform_point(corner);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                minimum[axis] = minimum[axis].min(value);
                maximum[axis] = maximum[axis].max(value);
            }
        }
        Ok((minimum, maximum))
    }

    pub(super) fn set_center(&mut self, center: [f64; 3]) -> Result<(), SliceError> {
        if !center.iter().all(|value| value.is_finite()) {
            return Err(SliceError::InvalidInput(
                "cut plane center must be finite".into(),
            ));
        }
        let (minimum, maximum) = self.transformed_box(center, self.rotation)?;
        let intersects = maximum[2] > -0.5 && minimum[2] < 0.5;
        let distance = |point: [f64; 3]| {
            (self.initial_center[0] - point[0]).powi(2)
                + (self.initial_center[1] - point[1]).powi(2)
                + (self.initial_center[2] - point[2]).powi(2)
        };
        if intersects || distance(center) < distance(self.center) {
            self.center = center;
        }
        Ok(())
    }

    fn frame_rotation(degrees: [f64; 3]) -> Result<Transform3d, SliceError> {
        if !degrees.iter().all(|value| value.is_finite()) {
            return Err(SliceError::InvalidInput(
                "cut plane rotation must be finite".into(),
            ));
        }
        Ok(eigen::rotation_transform(degrees.map(f64::to_radians)))
    }
}

fn include_point(minimum: &mut [f64; 3], maximum: &mut [f64; 3], point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        minimum[axis] = minimum[axis].min(value);
        maximum[axis] = maximum[axis].max(value);
    }
}

impl PlaterSession {
    fn bounds(&self, object: usize, instance: usize) -> Result<([f64; 3], [f64; 3]), SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let selected = item
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {instance}")))?;
        let mut minimum = [f64::INFINITY; 3];
        let mut maximum = [f64::NEG_INFINITY; 3];
        for volume in item.volumes() {
            if volume.volume_type() == ProjectVolumeType::ParameterModifier {
                continue;
            }
            let transform = selected.transform().then(volume.transform());
            for vertex in volume.mesh().vertices() {
                include_point(
                    &mut minimum,
                    &mut maximum,
                    transform.transform_point(*vertex),
                );
            }
        }
        if !minimum
            .iter()
            .chain(&maximum)
            .all(|value| value.is_finite())
        {
            return Err(SliceError::InvalidInput(
                "cut plane object has no printable geometry".into(),
            ));
        }
        Ok((minimum, maximum))
    }

    /// Opens the cut-plane frame at the selected instance bounding-box center.
    pub fn cut_plane_open(
        &mut self,
        object: usize,
        instance: usize,
    ) -> Result<CutPlaneState, SliceError> {
        let (minimum, maximum) = self.bounds(object, instance)?;
        let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
        let size: [f64; 3] = std::array::from_fn(|axis| maximum[axis] - minimum[axis]);
        let radius = 0.5 * (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();
        let edit = CutPlaneEdit {
            object,
            instance,
            center,
            rotation: Transform3d::IDENTITY,
            initial_center: center,
            bounds_min: minimum,
            bounds_max: maximum,
            radius,
        };
        let state = edit.state();
        self.cut_plane = Some(edit);
        self.sync_connectors_to_plane();
        Ok(state)
    }

    pub fn cut_plane_state(&self) -> Option<CutPlaneState> {
        self.cut_plane.as_ref().map(CutPlaneEdit::state)
    }

    pub fn cut_plane_set_center(&mut self, center: [f64; 3]) -> Result<CutPlaneState, SliceError> {
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        edit.set_center(center)?;
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    pub fn cut_plane_set_rotation(
        &mut self,
        degrees: [f64; 3],
    ) -> Result<CutPlaneState, SliceError> {
        let rotation = CutPlaneEdit::frame_rotation(degrees)?;
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        edit.rotation = rotation;
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    pub fn cut_plane_reset(&mut self) -> Result<CutPlaneState, SliceError> {
        let edit = self
            .cut_plane
            .as_mut()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        edit.center = edit.initial_center;
        edit.rotation = Transform3d::IDENTITY;
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    pub fn cut_plane_close(&mut self) {
        self.cut_plane = None;
    }
}

pub(crate) struct CutPlane {
    pub(super) center: Option<[f64; 2]>,
    pub(super) z: f64,
    pub(super) rotation: Transform3d,
    pub(super) inverse: Transform3d,
}

impl CutPlane {
    pub(super) fn horizontal(z: f64) -> Self {
        Self {
            center: None,
            z,
            rotation: Transform3d::IDENTITY,
            inverse: Transform3d::IDENTITY,
        }
    }

    pub(super) fn from_frame(frame: CutFrame) -> Result<Self, SliceError> {
        let [x, y, z] = frame.center;
        let rotation = frame_rotation(frame.rotation, false);
        let inverse = frame_rotation(frame.rotation, true);
        let orthonormal = inverse
            .then(rotation)
            .to_column_major()
            .into_iter()
            .zip(Transform3d::IDENTITY.to_column_major())
            .all(|(actual, expected)| (actual - expected).abs() <= 1e-9);
        if !orthonormal || rotation.linear_determinant() <= 0.0 {
            return Err(SliceError::InvalidInput(
                "the cut plane rotation must be a proper orthonormal frame".into(),
            ));
        }
        Ok(Self {
            center: Some([x, y]),
            z,
            rotation,
            inverse,
        })
    }

    pub(super) fn with_connector_centers(
        frame: CutFrame,
        centers: impl IntoIterator<Item = [f64; 3]>,
        kind: &str,
    ) -> Result<Self, SliceError> {
        let plane = Self::from_frame(frame)?;
        let normal = plane.rotation.transform_point(Point3d::new(0.0, 0.0, 1.0));
        let [cx, cy, cz] = frame.center;
        for [x, y, z] in centers {
            let distance = normal.x * (x - cx) + normal.y * (y - cy) + normal.z * (z - cz);
            if !distance.is_finite() || distance.abs() > 1e-9 {
                return Err(SliceError::InvalidInput(format!(
                    "the {kind} center must lie on the cut plane"
                )));
            }
        }
        Ok(plane)
    }

    pub(crate) fn in_instance_frame(&self, offset: Point3d) -> (Transform3d, Transform3d) {
        let [x, y] = self
            .center
            .map_or([0.0; 2], |[x, y]| [x - offset.x, y - offset.y]);
        let z = self.z - offset.z;
        (
            self.rotation.pretranslated(Point3d::new(x, y, z)),
            self.inverse.translated(Point3d::new(-x, -y, -z)),
        )
    }

    pub(crate) fn has_frame(&self) -> bool {
        self.center.is_some()
    }

    pub(crate) fn placement(&self, side: usize, choice: CutPlacementChoice) -> Transform3d {
        let (sin, cos) = std::f64::consts::PI.sin_cos();
        let flip = Transform3d::from_rows([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, cos, -sin, 0.0],
            [0.0, sin, cos, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        match choice {
            CutPlacementChoice::KeepOrientation => Transform3d::IDENTITY,
            CutPlacementChoice::Flip => flip,
            CutPlacementChoice::PlaceOnCut if side == 0 => self.inverse,
            CutPlacementChoice::PlaceOnCut => flip.then(self.inverse),
        }
    }
}

fn frame_rotation(rotation: [f64; 9], transpose: bool) -> Transform3d {
    let (row_stride, col_stride) = if transpose { (3, 1) } else { (1, 3) };
    let row = |i: usize| {
        let start = i * row_stride;
        [
            rotation[start],
            rotation[start + col_stride],
            rotation[start + 2 * col_stride],
            0.0,
        ]
    };
    Transform3d::from_rows([row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutPlacementChoice {
    KeepOrientation,
    PlaceOnCut,
    Flip,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CutPlacement {
    pub upper: CutPlacementChoice,
    pub lower: CutPlacementChoice,
}

impl Default for CutPlacement {
    fn default() -> Self {
        Self {
            upper: CutPlacementChoice::PlaceOnCut,
            lower: CutPlacementChoice::KeepOrientation,
        }
    }
}
