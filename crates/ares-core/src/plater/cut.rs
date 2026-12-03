//! `Plater::apply_cut_object_to_model` (`Plater.cpp:19480–19508`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::{Point3d, Transform3d};

/// A plane center in bed millimetres and its column-major 3×3 rotation.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutFrame {
    pub center: [f64; 3],
    pub rotation: [f64; 9],
}

pub(crate) struct CutPlane {
    center: Option<[f64; 2]>,
    z: f64,
    rotation: Transform3d,
    inverse: Transform3d,
}

impl CutPlane {
    fn horizontal(z: f64) -> Self {
        Self {
            center: None,
            z,
            rotation: Transform3d::IDENTITY,
            inverse: Transform3d::IDENTITY,
        }
    }

    fn from_frame(frame: CutFrame) -> Result<Self, SliceError> {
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

/// One square prismatic dowel on a horizontal plane, in bed millimetres.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutDowel {
    pub center: [f64; 2],
    pub radius: f32,
    pub depth_per_side: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
}

impl CutDowel {
    fn validate(self) -> Result<(), SliceError> {
        let sizes = [
            self.radius,
            self.depth_per_side,
            self.radius_tolerance,
            self.height_tolerance,
            self.radius + self.radius_tolerance,
            2.0 * self.depth_per_side + self.height_tolerance,
        ];
        if !self.center.iter().all(|&value| (value as f32).is_finite())
            || !sizes
                .into_iter()
                .all(|value| value.is_finite() && value >= 0.0)
            || self.radius == 0.0
            || self.depth_per_side == 0.0
        {
            return Err(SliceError::InvalidInput(
                "the dowel needs a finite center, positive radius and depth, and nonnegative tolerances"
                    .into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutPlugStyle {
    Prism,
    Frustum,
}

/// One square plug on a horizontal plane, in bed millimetres.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlug {
    pub style: CutPlugStyle,
    pub center: [f64; 2],
    pub radius: f32,
    pub depth: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
}

impl CutPlug {
    fn validate(self) -> Result<(), SliceError> {
        let sizes = [
            self.radius_tolerance,
            self.height_tolerance,
            self.radius + self.radius_tolerance,
            self.depth + self.height_tolerance,
        ];
        if !self.center.iter().all(|&value| (value as f32).is_finite())
            || !sizes
                .into_iter()
                .all(|value| value.is_finite() && value >= 0.0)
            || self.radius <= 0.0
            || self.depth <= 0.0
        {
            return Err(SliceError::InvalidInput(
                "the plug needs a finite center, positive radius and depth, and nonnegative tolerances"
                    .into(),
            ));
        }
        Ok(())
    }
}

pub(crate) enum CutOutput {
    Separate([Option<CutPlacementChoice>; 2]),
    Parts,
    Dowel(CutDowel),
    Plug(CutPlug),
}

impl CutOutput {
    fn separate([upper, lower]: [bool; 2], placement: CutPlacement) -> Self {
        Self::Separate([
            upper.then_some(placement.upper),
            lower.then_some(placement.lower),
        ])
    }
}

impl PlaterSession {
    /// Replaces a single-instance solid with the selected halves of a horizontal cut.
    /// The plane is in bed millimetres. The retained halves drop to the bed.
    pub fn cut(
        &mut self,
        target: (usize, usize),
        z: f64,
        keep: [bool; 2],
    ) -> Result<(), SliceError> {
        self.cut_with_placement(target, z, keep, CutPlacement::default())
    }

    /// Cuts with the After Cut placement choice for each retained half.
    pub fn cut_with_placement(
        &mut self,
        target: (usize, usize),
        z: f64,
        keep: [bool; 2],
        placement: CutPlacement,
    ) -> Result<(), SliceError> {
        self.cut_plane(
            target,
            &CutPlane::horizontal(z),
            CutOutput::separate(keep, placement),
        )
    }

    /// Cuts a single solid at the given bed-space frame and drops the retained halves.
    pub fn cut_with_frame(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        keep: [bool; 2],
        placement: CutPlacement,
    ) -> Result<(), SliceError> {
        self.cut_plane(
            target,
            &CutPlane::from_frame(frame)?,
            CutOutput::separate(keep, placement),
        )
    }

    /// Cuts at a bed height and keeps both halves as volumes in one object.
    pub fn cut_to_parts(&mut self, target: (usize, usize), z: f64) -> Result<(), SliceError> {
        self.cut_plane(target, &CutPlane::horizontal(z), CutOutput::Parts)
    }

    /// Cuts in the given bed-space frame without placing the parts independently.
    pub fn cut_to_parts_with_frame(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
    ) -> Result<(), SliceError> {
        self.cut_plane(target, &CutPlane::from_frame(frame)?, CutOutput::Parts)
    }

    /// Keeps both halves and makes a separate pin with one negative tool on each half.
    pub fn cut_with_dowel(
        &mut self,
        target: (usize, usize),
        z: f64,
        dowel: CutDowel,
    ) -> Result<(), SliceError> {
        dowel.validate()?;
        self.cut_plane(target, &CutPlane::horizontal(z), CutOutput::Dowel(dowel))
    }

    /// Keeps both halves, placing the plug hole on the upper half and the peg on the lower.
    pub fn cut_with_plug(
        &mut self,
        target: (usize, usize),
        z: f64,
        plug: CutPlug,
    ) -> Result<(), SliceError> {
        plug.validate()?;
        self.cut_plane(target, &CutPlane::horizontal(z), CutOutput::Plug(plug))
    }

    fn cut_plane(
        &mut self,
        (object, instance): (usize, usize),
        plane: &CutPlane,
        output: CutOutput,
    ) -> Result<(), SliceError> {
        let [x, y] = plane.center.unwrap_or_default();
        if ![x, y, plane.z]
            .into_iter()
            .all(|value| (value as f32).is_finite())
        {
            return Err(SliceError::InvalidInput(
                "the cut plane must be finite".into(),
            ));
        }
        if matches!(output, CutOutput::Separate([None, None])) {
            return Err(SliceError::InvalidInput(
                "the cut must keep a result".into(),
            ));
        }
        let objects = self.project.objects();
        let source = objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        self.check(object, instance)?;
        let object_id = objects
            .iter()
            .map(crate::ProjectObject::id)
            .chain(self.loaded_instances.keys().copied())
            .max()
            .unwrap()
            + 1;
        let volume_id = objects
            .iter()
            .flat_map(crate::ProjectObject::volumes)
            .map(crate::ProjectVolume::id)
            .max()
            .unwrap_or_default()
            + 1;
        let dowel_family = matches!(&output, CutOutput::Dowel(_));
        let replacements = source.cut(
            instance,
            plane,
            output,
            (object_id, volume_id, self.next_identify_id()),
        )?;
        let removed = source.id();
        let first = objects.len() - 1;
        let last = first + replacements.len();

        let source_key = (object, instance);
        for plate in self
            .plates
            .plates
            .iter_mut()
            .chain([&mut self.plates.unprintable])
        {
            if plate.instances.contains(&source_key) {
                // `notify_object_removed` shifts the appended keys down with the model.
                plate
                    .instances
                    .extend((first + 1..=last).map(|index| (index, 0)));
            }
        }
        self.plates.notify_object_removed(object);
        self.project.install_cut(object, replacements, dowel_family);
        self.arrange_orders.retain(|&(id, _), _| id != removed);
        Ok(())
    }
}
