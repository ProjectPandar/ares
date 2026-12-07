use super::{
    CutConnectors, CutDowel, CutFrame, CutOrientedConnector, CutOutput, CutPlane, PlaterSession,
};
use crate::SliceError;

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
pub struct CutSnap<Center = [f64; 2]> {
    pub center: Center,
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

    /// Keeps both halves with an ordered list of connectors aligned to the cut frame.
    pub fn cut_with_oriented_connectors(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        connectors: &[CutOrientedConnector],
    ) -> Result<(), SliceError> {
        if connectors.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one connector".into(),
            ));
        }
        let [.., normal_x, normal_y, _] = frame.rotation;
        let horizontal = normal_x == 0.0 && normal_y == 0.0;
        if horizontal
            && connectors.len() > 1
            && connectors
                .iter()
                .any(|entry| matches!(entry, CutOrientedConnector::Snap(_)))
        {
            return Err(SliceError::InvalidInput(
                "a framed Snap must be the only connector".into(),
            ));
        }
        let identity = frame.rotation == [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        for connector in connectors {
            match *connector {
                CutOrientedConnector::Plug(plug) => {
                    validate_oriented_plug(plug, horizontal, identity)?
                }
                CutOrientedConnector::Dowel(dowel) => dowel.validate()?,
                CutOrientedConnector::Snap(snap) => validate_one_sided("snap", snap.dimensions())?,
            }
        }
        let plane = CutPlane::with_connector_centers(
            frame,
            connectors.iter().map(|connector| connector.center()),
            "connector",
        )?;
        self.cut_plane(
            target,
            &plane,
            CutOutput::Connectors(CutConnectors::Oriented(connectors)),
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
pub enum CutConnectorEntry<Center = [f64; 2]> {
    Plug(CutPlug<Center>),
    Dowel(CutDowel<Center>),
    Snap(CutSnap<Center>),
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

impl<Center> CutSnap<Center> {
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

fn validate_oriented_plug(
    plug: CutPlug<[f64; 3]>,
    horizontal: bool,
    identity: bool,
) -> Result<(), SliceError> {
    let supported = match (plug.shape, plug.style) {
        (CutPlugShape::Circle, CutPlugStyle::Prism) => true,
        (CutPlugShape::Square, CutPlugStyle::Prism) => !horizontal || identity,
        (CutPlugShape::Square, CutPlugStyle::Frustum) => !horizontal,
        (CutPlugShape::Circle, CutPlugStyle::Frustum) => false,
    };
    if !supported {
        return Err(SliceError::InvalidInput(
            "an oriented cut needs round prismatic plugs".into(),
        ));
    }
    validate_one_sided("plug", plug.dimensions())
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
