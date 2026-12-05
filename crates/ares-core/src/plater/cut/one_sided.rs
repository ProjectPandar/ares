use super::{CutConnectors, CutDowel, CutFrame, CutOutput, CutPlane, PlaterSession};
use crate::{SliceError, project::Point3d};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutPlugStyle {
    Prism,
    Frustum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutPlugShape {
    Circle,
    Square,
}

/// A Plug centered at bed XY on a horizontal cut, or at a bed-space point on a cut frame.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlug<Center = [f64; 2]> {
    pub style: CutPlugStyle,
    pub shape: CutPlugShape,
    pub center: Center,
    pub radius: f32,
    pub depth: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
}

/// One round Snap at the default space and bulge proportions, in bed millimetres.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutSnap {
    pub center: [f64; 2],
    pub radius: f32,
    pub depth: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
}

impl PlaterSession {
    /// Keeps both halves with connector tools in input order, then any Dowel pins.
    pub fn cut_with_connectors(
        &mut self,
        target: (usize, usize),
        z: f64,
        connectors: &[CutConnectorEntry],
    ) -> Result<(), SliceError> {
        self.cut_connector_list(target, z, connectors, "connector")
    }

    pub(super) fn cut_connector_list(
        &mut self,
        target: (usize, usize),
        z: f64,
        connectors: &[CutConnectorEntry],
        name: &'static str,
    ) -> Result<(), SliceError> {
        if connectors.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one connector".into(),
            ));
        }
        for connector in connectors {
            match *connector {
                CutConnectorEntry::Plug(plug) => validate_one_sided("plug", plug.dimensions())?,
                CutConnectorEntry::Dowel(dowel) => dowel.validate()?,
                CutConnectorEntry::Snap(snap) => validate_one_sided("snap", snap.dimensions())?,
            }
        }
        self.cut_plane(
            target,
            &CutPlane::horizontal(z),
            CutOutput::Connectors(CutConnectors::Horizontal(connectors, name)),
        )
    }

    /// Keeps both halves with a round prismatic Plug aligned to the cut frame.
    pub fn cut_with_oriented_plug(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        plug: CutPlug<[f64; 3]>,
    ) -> Result<(), SliceError> {
        if plug.style != CutPlugStyle::Prism || plug.shape != CutPlugShape::Circle {
            return Err(SliceError::InvalidInput(
                "an oriented cut needs a single round prismatic plug".into(),
            ));
        }
        validate_one_sided("plug", plug.dimensions())?;
        let plane = CutPlane::from_frame(frame)?;
        let normal = plane.rotation.transform_point(Point3d::new(0.0, 0.0, 1.0));
        let [x, y, z] = plug.center;
        let [cx, cy, cz] = frame.center;
        let distance = normal.x * (x - cx) + normal.y * (y - cy) + normal.z * (z - cz);
        if !distance.is_finite() || distance.abs() > 1e-9 {
            return Err(SliceError::InvalidInput(
                "the plug center must lie on the cut plane".into(),
            ));
        }
        self.cut_plane(
            target,
            &plane,
            CutOutput::Connectors(CutConnectors::OrientedPlug(plug)),
        )
    }

    /// Keeps both halves, with a round hole above and the two Snap jaws below.
    pub fn cut_with_snap(
        &mut self,
        target: (usize, usize),
        z: f64,
        snap: CutSnap,
    ) -> Result<(), SliceError> {
        self.cut_connector_list(target, z, &[CutConnectorEntry::Snap(snap)], "snap")
    }

    /// Keeps both halves with two round Snap holes and pegs in input order.
    pub fn cut_with_snaps(
        &mut self,
        target: (usize, usize),
        z: f64,
        snaps: &[CutSnap],
    ) -> Result<(), SliceError> {
        let &[first, second] = snaps else {
            return Err(SliceError::InvalidInput(
                "the cut needs exactly two snaps".into(),
            ));
        };
        let entries = [
            CutConnectorEntry::Snap(first),
            CutConnectorEntry::Snap(second),
        ];
        self.cut_connector_list(target, z, &entries, "snap")
    }
}

/// One entry in an ordered connector cut.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum CutConnectorEntry<PlugCenter = [f64; 2]> {
    Plug(CutPlug<PlugCenter>),
    Dowel(CutDowel),
    Snap(CutSnap),
}

impl<Center> CutPlug<Center> {
    pub(crate) fn dimensions(self) -> (Center, [f32; 4]) {
        (
            self.center,
            [
                self.radius,
                self.depth,
                self.radius_tolerance,
                self.height_tolerance,
            ],
        )
    }
}

impl CutSnap {
    pub(crate) fn dimensions(self) -> ([f64; 2], [f32; 4]) {
        (
            self.center,
            [
                self.radius,
                self.depth,
                self.radius_tolerance,
                self.height_tolerance,
            ],
        )
    }
}

fn validate_one_sided<const N: usize>(
    name: &str,
    (center, [radius, depth, radial, axial]): ([f64; N], [f32; 4]),
) -> Result<(), SliceError> {
    if !center.iter().all(|&value| (value as f32).is_finite())
        || ![radial, axial, radius + radial, depth + axial]
            .into_iter()
            .all(|value| value.is_finite() && value >= 0.0)
        || radius <= 0.0
        || depth <= 0.0
    {
        return Err(SliceError::InvalidInput(format!(
            "the {name} needs a finite center, positive radius and depth, and nonnegative tolerances",
        )));
    }
    Ok(())
}
