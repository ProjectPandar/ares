//! Cut plane frame (`GLGizmoCut3D::update_bb`, `set_center_pos`,
//! `get_cut_matrix`; `GLGizmoCut.cpp:1900-2030,3537-3578`).

use super::super::{PlaterSession, eigen, transformation};
use super::CutPlane;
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
    pub instance_offset: [f64; 3],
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
    pub parts: Option<Vec<bool>>,
    pub parts_one_object: Option<bool>,
}

#[derive(Clone, Debug)]
pub(crate) struct CutPlaneEdit {
    pub(super) object: usize,
    pub(super) instance: usize,
    pub(super) instance_offset: [f64; 3],
    pub(super) center: [f64; 3],
    pub(super) rotation: Transform3d,
    pub(super) initial_center: [f64; 3],
    pub(super) bounds_min: [f64; 3],
    pub(super) bounds_max: [f64; 3],
    vertices: Vec<[f64; 3]>,
    radius: f64,
    pub(super) selection: Option<crate::project::PartSelection>,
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
            instance_offset: self.instance_offset,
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
            parts: self.selection.as_ref().map(|selection| {
                selection
                    .get_cut_parts()
                    .iter()
                    .map(|part| part.selected)
                    .collect()
            }),
            parts_one_object: self
                .selection
                .as_ref()
                .map(|selection| selection.is_one_object()),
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
        for vertex in &self.vertices {
            let corner = Point3d::new(
                vertex[0] - center[0],
                vertex[1] - center[1],
                vertex[2] - center[2],
            );
            let point = inverse.transform_point(corner);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                minimum[axis] = minimum[axis].min(value);
                maximum[axis] = maximum[axis].max(value);
            }
        }
        Ok((minimum, maximum))
    }

    pub(super) fn clear_selection(&mut self) {
        self.selection = None;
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

type PlaneBounds = ([f64; 3], [f64; 3], Vec<[f64; 3]>);

impl PlaterSession {
    fn bounds(&self, object: usize, instance: usize) -> Result<PlaneBounds, SliceError> {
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
        let mut vertices = Vec::new();
        for volume in item.volumes() {
            if volume.volume_type() == ProjectVolumeType::ParameterModifier {
                continue;
            }
            let transform = selected.transform().then(volume.transform());
            for vertex in volume.mesh().vertices() {
                let point = transform.transform_point(*vertex);
                include_point(&mut minimum, &mut maximum, point);
                vertices.push([point.x, point.y, point.z]);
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
        Ok((minimum, maximum, vertices))
    }

    /// Opens the cut-plane frame at the selected instance bounding-box center.
    pub fn cut_plane_open(
        &mut self,
        object: usize,
        instance: usize,
    ) -> Result<CutPlaneState, SliceError> {
        let (minimum, maximum, vertices) = self.bounds(object, instance)?;
        let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
        let size: [f64; 3] = std::array::from_fn(|axis| maximum[axis] - minimum[axis]);
        let radius = 0.5 * (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();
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
            .ok_or_else(|| SliceError::InvalidInput("there is no cut plane instance".into()))?;
        let edit = CutPlaneEdit {
            object,
            instance,
            instance_offset: [offset.x, offset.y, offset.z],
            center,
            rotation: Transform3d::IDENTITY,
            initial_center: center,
            bounds_min: minimum,
            bounds_max: maximum,
            vertices,
            radius,
            selection: None,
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
        edit.clear_selection();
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
        edit.clear_selection();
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
        edit.clear_selection();
        let state = edit.state();
        self.sync_connectors_to_plane();
        Ok(state)
    }

    pub fn cut_plane_close(&mut self) {
        self.cut_plane = None;
    }

    pub fn cut_plane_toggle_part(
        &mut self,
        origin: [f64; 3],
        direction: [f64; 3],
    ) -> Result<CutPlaneState, SliceError> {
        let (object, instance, center, rotation) = {
            let edit = self
                .cut_plane
                .as_ref()
                .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
            (
                edit.object,
                edit.instance,
                edit.center,
                edit.state().rotation,
            )
        };
        let plane = CutPlane::from_frame(CutFrame { center, rotation })?;
        let source = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .clone();
        let edit = self.cut_plane.as_mut().unwrap();
        let had = edit.selection.is_some();
        let mut selection = match edit.selection.take() {
            Some(selection) => selection,
            None => source.part_selection(instance, &plane)?,
        };
        let hit = selection.toggle_ray(origin, direction);
        if hit || had {
            edit.selection = Some(selection);
        }
        Ok(edit.state())
    }
}
