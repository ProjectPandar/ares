use super::{CutDowel, CutOutput, CutPlane, PlaterSession};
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

/// One plug on a horizontal plane, in bed millimetres.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutPlug {
    pub style: CutPlugStyle,
    pub shape: CutPlugShape,
    pub center: [f64; 2],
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
            CutOutput::Connectors(connectors, name),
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

/// One entry in an ordered horizontal connector cut.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum CutConnectorEntry {
    Plug(CutPlug),
    Dowel(CutDowel),
    Snap(CutSnap),
}

impl CutPlug {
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

fn validate_one_sided(
    name: &str,
    (center, [radius, depth, radial, axial]): ([f64; 2], [f32; 4]),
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
