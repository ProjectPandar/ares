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
    Hexagon,
    Triangle,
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
    #[serde(default)]
    pub z_angle: f32,
}

/// One round Snap with dimensions in bed millimetres and fractional jaw proportions.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutSnap<Center = [f64; 2]> {
    pub center: Center,
    pub radius: f32,
    pub depth: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
    #[serde(default)]
    pub z_angle: f32,
    #[serde(default = "default_space_proportion")]
    pub space_proportion: f32,
    #[serde(default = "default_bulge_proportion")]
    pub bulge_proportion: f32,
}

fn default_space_proportion() -> f32 {
    0.3
}

fn default_bulge_proportion() -> f32 {
    0.15
}

impl PlaterSession {
    /// Keeps both halves with connector tools in input order, then any Dowel pins.
    pub fn cut_with_connectors(
        &mut self,
        target: (usize, usize),
        z: f64,
        connectors: &[CutConnectorEntry],
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        self.cut_connector_list(target, z, (connectors, "connector"), keep_paint)
    }

    pub(super) fn cut_connector_list(
        &mut self,
        target: (usize, usize),
        z: f64,
        (connectors, name): (&[CutConnectorEntry], &'static str),
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        if connectors.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one connector".into(),
            ));
        }
        for connector in connectors {
            match *connector {
                CutConnectorEntry::Plug(plug) => plug.validate()?,
                CutConnectorEntry::Dowel(dowel) => dowel.validate()?,
                CutConnectorEntry::Snap(snap) => snap.validate()?,
            }
        }
        self.cut_plane(
            target,
            &CutPlane::horizontal(z),
            CutOutput::Connectors(CutConnectors::Horizontal(connectors, name)),
            keep_paint,
        )
    }

    /// Keeps both halves with an ordered list of connectors aligned to the cut frame.
    pub fn cut_with_oriented_connectors(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        connectors: &[CutOrientedConnector],
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        if connectors.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one connector".into(),
            ));
        }
        for connector in connectors {
            match *connector {
                CutOrientedConnector::Plug(plug) => plug.validate()?,
                CutOrientedConnector::Dowel(dowel)
                | CutOrientedConnector::RoundDowel(dowel)
                | CutOrientedConnector::HexagonalDowel(dowel)
                | CutOrientedConnector::TriangularDowel(dowel) => dowel.validate()?,
                CutOrientedConnector::Snap(snap) => snap.validate()?,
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
            keep_paint,
        )
    }

    /// Keeps both halves, with a round hole above and the two Snap jaws below.
    pub fn cut_with_snap(
        &mut self,
        target: (usize, usize),
        z: f64,
        snap: CutSnap,
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        self.cut_connector_list(
            target,
            z,
            (&[CutConnectorEntry::Snap(snap)], "snap"),
            keep_paint,
        )
    }

    /// Keeps both halves with two round Snap holes and pegs in input order.
    pub fn cut_with_snaps(
        &mut self,
        target: (usize, usize),
        z: f64,
        snaps: &[CutSnap],
        keep_paint: bool,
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
        self.cut_connector_list(target, z, (&entries, "snap"), keep_paint)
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

impl<const N: usize> CutPlug<[f64; N]> {
    pub(crate) fn validate(self) -> Result<(), SliceError> {
        validate_one_sided("plug", self.dimensions())?;
        if !(0.0..=180.0).contains(&f64::from(self.z_angle)) {
            return Err(SliceError::InvalidInput(
                "the plug zAngle must be in [0, 180] degrees".into(),
            ));
        }
        Ok(())
    }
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

impl<const N: usize> CutSnap<[f64; N]> {
    pub(super) fn validate(self) -> Result<(), SliceError> {
        validate_one_sided("snap", self.dimensions())?;
        if !(0.10..=0.50).contains(&self.space_proportion) {
            return Err(SliceError::InvalidInput(
                "snap space proportion must be in [0.10, 0.50]".into(),
            ));
        }
        if !(0.05..=self.space_proportion).contains(&self.bulge_proportion) {
            return Err(SliceError::InvalidInput(
                "snap bulge proportion must be in [0.05, space]".into(),
            ));
        }
        if !(0.0..=180.0).contains(&f64::from(self.z_angle)) {
            return Err(SliceError::InvalidInput(
                "the snap zAngle must be in [0, 180] degrees".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn dimensions(self) -> ([f64; N], [f32; 4]) {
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
