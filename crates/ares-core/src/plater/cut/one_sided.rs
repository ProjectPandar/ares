use super::PlaterSession;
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
    /// Keeps both halves with ordered Plug and Snap holes and pegs.
    pub fn cut_with_connectors(
        &mut self,
        target: (usize, usize),
        z: f64,
        connectors: &[CutOneSidedConnector],
    ) -> Result<(), SliceError> {
        let has_plug = connectors
            .iter()
            .any(|entry| matches!(entry, CutOneSidedConnector::Plug(_)));
        let has_snap = connectors
            .iter()
            .any(|entry| matches!(entry, CutOneSidedConnector::Snap(_)));
        if !has_plug || !has_snap {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one Plug and at least one Snap".into(),
            ));
        }
        if connectors.len() != 2 {
            return Err(SliceError::InvalidInput(
                "the cut supports exactly one Plug and one Snap".into(),
            ));
        }
        self.cut_with_one_sided_connectors(target, z, OneSidedCut::Mixed(connectors))
    }

    /// Keeps both halves, with a round hole above and the two Snap jaws below.
    pub fn cut_with_snap(
        &mut self,
        target: (usize, usize),
        z: f64,
        snap: CutSnap,
    ) -> Result<(), SliceError> {
        self.cut_with_one_sided_connectors(target, z, OneSidedCut::Snaps(&[snap]))
    }

    /// Keeps both halves with two round Snap holes and pegs in input order.
    pub fn cut_with_snaps(
        &mut self,
        target: (usize, usize),
        z: f64,
        snaps: &[CutSnap],
    ) -> Result<(), SliceError> {
        if snaps.len() != 2 {
            return Err(SliceError::InvalidInput(
                "the cut needs exactly two snaps".into(),
            ));
        }
        self.cut_with_one_sided_connectors(target, z, OneSidedCut::Snaps(snaps))
    }
}

pub(crate) enum OneSidedCut<'a> {
    Plugs(&'a [CutPlug]),
    Snaps(&'a [CutSnap]),
    Mixed(&'a [CutOneSidedConnector]),
}

impl OneSidedCut<'_> {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Plugs(_) => "plug",
            Self::Snaps(_) => "snap",
            Self::Mixed(_) => "mixed connector",
        }
    }

    pub(crate) fn connectors(&self) -> impl ExactSizeIterator<Item = CutOneSidedConnector> + '_ {
        let count = match self {
            Self::Plugs(plugs) => plugs.len(),
            Self::Snaps(snaps) => snaps.len(),
            Self::Mixed(connectors) => connectors.len(),
        };
        (0..count).map(|index| match self {
            Self::Plugs(plugs) => CutOneSidedConnector::Plug(plugs[index]),
            Self::Snaps(snaps) => CutOneSidedConnector::Snap(snaps[index]),
            Self::Mixed(connectors) => connectors[index],
        })
    }
}

/// One entry in an ordered horizontal Plug and Snap cut.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum CutOneSidedConnector {
    Plug(CutPlug),
    Snap(CutSnap),
}

impl CutOneSidedConnector {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Plug(_) => "plug",
            Self::Snap(_) => "snap",
        }
    }

    pub(crate) fn dimensions(&self) -> ([f64; 2], [f32; 4]) {
        match *self {
            Self::Plug(plug) => (
                plug.center,
                [
                    plug.radius,
                    plug.depth,
                    plug.radius_tolerance,
                    plug.height_tolerance,
                ],
            ),
            Self::Snap(snap) => (
                snap.center,
                [
                    snap.radius,
                    snap.depth,
                    snap.radius_tolerance,
                    snap.height_tolerance,
                ],
            ),
        }
    }

    pub(super) fn validate(&self) -> Result<(), SliceError> {
        let (center, [radius, depth, radial, axial]) = self.dimensions();
        if !center.iter().all(|&value| (value as f32).is_finite())
            || ![radial, axial, radius + radial, depth + axial]
                .into_iter()
                .all(|value| value.is_finite() && value >= 0.0)
            || radius <= 0.0
            || depth <= 0.0
        {
            return Err(SliceError::InvalidInput(format!(
                "the {} needs a finite center, positive radius and depth, and nonnegative tolerances",
                self.name()
            )));
        }
        Ok(())
    }
}
