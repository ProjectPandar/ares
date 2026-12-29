//! `Plater::apply_cut_object_to_model` (`Plater.cpp:19480–19508`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::{Point3d, Transform3d};

mod dowel;
mod groove;
mod one_sided;
pub use dowel::{CutDowel, CutDowelShape};
pub use groove::CutGroove;
pub use one_sided::CutConnectorEntry as CutOneSidedConnector;
pub use one_sided::{CutConnectorEntry, CutPlug, CutPlugShape, CutPlugStyle, CutSnap};

#[derive(Clone, Copy, Debug)]
pub enum CutOrientedConnector {
    Plug(CutPlug<[f64; 3]>),
    Dowel(CutDowel<[f64; 3]>),
    RoundDowel(CutDowel<[f64; 3]>),
    HexagonalDowel(CutDowel<[f64; 3]>),
    TriangularDowel(CutDowel<[f64; 3]>),
    Snap(CutSnap<[f64; 3]>),
}

impl CutOrientedConnector {
    fn center(self) -> [f64; 3] {
        match self {
            Self::Plug(plug) => plug.center,
            Self::Dowel(dowel)
            | Self::RoundDowel(dowel)
            | Self::HexagonalDowel(dowel)
            | Self::TriangularDowel(dowel) => dowel.center,
            Self::Snap(snap) => snap.center,
        }
    }
}

/// A plane center in bed millimetres and its column-major 3×3 rotation.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutFrame {
    pub center: [f64; 3],
    pub rotation: [f64; 9],
}

#[derive(Clone, Copy)]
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

    fn with_connector_centers(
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

fn horizontal_center(project: &crate::Project, object: usize, instance: usize) -> Option<[f64; 2]> {
    let source = &project.objects()[object];
    let instance_matrix = source.instances().get(instance)?.transform();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut any = false;
    for volume in source
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
    {
        let matrix = instance_matrix.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            min[0] = min[0].min(point.x);
            min[1] = min[1].min(point.y);
            max[0] = max[0].max(point.x);
            max[1] = max[1].max(point.y);
            any = true;
        }
    }
    any.then(|| [0.5 * (min[0] + max[0]), 0.5 * (min[1] + max[1])])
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

pub(crate) enum CutOutput<'a> {
    Separate([Option<CutPlacementChoice>; 2]),
    Parts,
    Groove(CutGroove),
    Connectors(CutConnectors<'a>),
}

pub(crate) enum CutConnectors<'a> {
    Horizontal(&'a [CutConnectorEntry], &'static str),
    Oriented(&'a [CutOrientedConnector]),
}

impl CutOutput<'_> {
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

    /// Keeps both halves, placing the plug hole on the upper half and the peg on the lower.
    pub fn cut_with_plug(
        &mut self,
        target: (usize, usize),
        z: f64,
        plug: CutPlug,
    ) -> Result<(), SliceError> {
        self.cut_with_plugs(target, z, &[plug])
    }

    /// Keeps both halves, with the holes and pegs appended in the order of the supplied plugs.
    /// The list must contain at least one plug, and all plugs must share a shape and style.
    pub fn cut_with_plugs(
        &mut self,
        target: (usize, usize),
        z: f64,
        plugs: &[CutPlug],
    ) -> Result<(), SliceError> {
        let Some(first) = plugs.first() else {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one plug".into(),
            ));
        };
        if plugs
            .iter()
            .any(|plug| (plug.shape, plug.style) != (first.shape, first.style))
        {
            return Err(SliceError::InvalidInput(
                "all plugs must have the same shape and style".into(),
            ));
        }
        let entries: Vec<_> = plugs.iter().copied().map(CutConnectorEntry::Plug).collect();
        self.cut_connector_list(target, z, &entries, "plug")
    }

    fn cut_plane(
        &mut self,
        (object, instance): (usize, usize),
        plane: &CutPlane,
        output: CutOutput<'_>,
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
        let removed = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .id();
        self.check(object, instance)?;
        let plane = if plane.center.is_none() {
            horizontal_center(&self.project, object, instance).map_or(*plane, |center| CutPlane {
                center: Some(center),
                ..*plane
            })
        } else {
            *plane
        };
        let plane = &plane;
        let object_id = self.project.allocate_object_id();
        let volume_id = self.project.next_volume_id();
        let objects = self.project.objects();
        let source = objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let is_groove = matches!(output, CutOutput::Groove(_));
        let first = objects.len() - 1;
        let replacements = source.cut(
            instance,
            plane,
            output,
            (object_id, volume_id, self.next_identify_id()),
        )?;
        self.project.reserve_ids_above(&replacements);

        for plate in self
            .plates
            .plates
            .iter_mut()
            .chain([&mut self.plates.unprintable])
        {
            let members = plate
                .instances
                .iter()
                .filter_map(|&(item, instance)| (item == object).then_some(instance))
                .collect::<Vec<_>>();
            if members.is_empty() {
                continue;
            }
            for offset in 1..=replacements.len() {
                plate
                    .instances
                    .extend(members.iter().map(|&instance| (first + offset, instance)));
            }
        }
        self.plates.notify_object_removed(object);
        self.project.install_cut(object, replacements, is_groove);
        self.arrange_orders.retain(|&(id, _), _| id != removed);
        Ok(())
    }
}
