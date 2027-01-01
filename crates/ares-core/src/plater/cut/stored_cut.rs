//! Applying edited `ModelObject::cut_connectors` to a plane cut
//! (`GLGizmoCut3D::apply_connectors_in_model`, `GLGizmoCut.cpp:3505-3535`).

use super::{
    CutConnectors, CutDowel, CutDowelShape, CutFrame, CutOrientedConnector, CutOutput,
    CutPlacement, CutPlane, CutPlug, CutPlugShape, CutPlugStyle, CutSnap, PlaterSession,
};
use crate::SliceError;
use crate::project::{CutConnector, CutConnectorShape, CutConnectorStyle, CutConnectorType};

fn plug_style(style: CutConnectorStyle) -> CutPlugStyle {
    match style {
        CutConnectorStyle::Prism => CutPlugStyle::Prism,
        CutConnectorStyle::Frustum => CutPlugStyle::Frustum,
    }
}

fn plug_shape(shape: CutConnectorShape) -> CutPlugShape {
    match shape {
        CutConnectorShape::Circle => CutPlugShape::Circle,
        CutConnectorShape::Square => CutPlugShape::Square,
        CutConnectorShape::Hexagon => CutPlugShape::Hexagon,
        CutConnectorShape::Triangle => CutPlugShape::Triangle,
    }
}

fn dowel_shape(shape: CutConnectorShape) -> CutDowelShape {
    match shape {
        CutConnectorShape::Circle => CutDowelShape::Circle,
        CutConnectorShape::Square => CutDowelShape::Square,
        CutConnectorShape::Hexagon => CutDowelShape::Hexagon,
        CutConnectorShape::Triangle => CutDowelShape::Triangle,
    }
}

pub(super) fn oriented(connector: &CutConnector, offset: [f64; 3]) -> CutOrientedConnector {
    let center = [
        connector.position[0] + offset[0],
        connector.position[1] + offset[1],
        connector.position[2] + offset[2],
    ];
    let z_angle = connector.z_angle.to_degrees();
    match connector.attributes.kind {
        CutConnectorType::Plug => CutOrientedConnector::Plug(CutPlug {
            style: plug_style(connector.attributes.style),
            shape: plug_shape(connector.attributes.shape),
            center,
            radius: connector.radius,
            depth: connector.height,
            radius_tolerance: connector.radius_tolerance,
            height_tolerance: connector.height_tolerance,
            z_angle,
        }),
        CutConnectorType::Dowel => {
            let dowel = CutDowel {
                center,
                radius: connector.radius,
                depth_per_side: connector.height,
                radius_tolerance: connector.radius_tolerance,
                height_tolerance: connector.height_tolerance,
                shape: dowel_shape(connector.attributes.shape),
                z_angle,
            };
            match connector.attributes.shape {
                CutConnectorShape::Circle => CutOrientedConnector::RoundDowel(dowel),
                CutConnectorShape::Hexagon => CutOrientedConnector::HexagonalDowel(dowel),
                CutConnectorShape::Triangle => CutOrientedConnector::TriangularDowel(dowel),
                CutConnectorShape::Square => CutOrientedConnector::Dowel(dowel),
            }
        }
        CutConnectorType::Snap => CutOrientedConnector::Snap(CutSnap {
            center,
            radius: connector.radius,
            depth: connector.height,
            radius_tolerance: connector.radius_tolerance,
            height_tolerance: connector.height_tolerance,
            z_angle,
            space_proportion: connector.space_proportion,
            bulge_proportion: connector.bulge_proportion,
        }),
    }
}

impl PlaterSession {
    /// `perform_cut` with stored connectors: forces keeping both halves and creates
    /// connector tools/pins through `Cut::perform_with_plane`.
    pub fn cut_with_stored_connectors(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        placement: CutPlacement,
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        let validation = self.cut_connector_validation()?;
        if !validation.valid_contour || !validation.invalid.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut connectors are invalid".into(),
            ));
        }
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let offset = edit.instance_offset;
        let item = self
            .project
            .objects()
            .get(edit.object)
            .ok_or_else(|| SliceError::InvalidInput("there is no cut plane object".into()))?;
        let oriented = item
            .cut_connectors()
            .iter()
            .map(|connector| oriented(connector, offset))
            .collect::<Vec<_>>();
        if oriented.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one connector".into(),
            ));
        }
        for connector in &oriented {
            match connector {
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
            oriented.iter().map(|connector| connector.center()),
            "connector",
        )?;
        self.cut_plane(
            target,
            &plane,
            CutOutput::Connectors(CutConnectors::OrientedPlaced(&oriented, placement)),
            keep_paint,
        )
    }
}
