//! Editable connectors on a `ModelObject` (`GLGizmoCut.cpp:3908-3960`).

use super::PlaterSession;
use super::connector_validation::inside_contour;
use crate::SliceError;
use crate::project::{
    CutConnector, CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType,
    column_major,
};

fn plane_point(
    session: &PlaterSession,
    world: [f64; 3],
) -> Result<(usize, [f64; 3], [f64; 3]), SliceError> {
    let edit = session
        .cut_plane
        .as_ref()
        .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
    if !world.iter().all(|value| value.is_finite()) {
        return Err(SliceError::InvalidInput(
            "the connector position must be finite".into(),
        ));
    }
    let normal = edit.normal();
    let center = edit.center;
    let distance = (world[0] - center[0]) * normal[0]
        + (world[1] - center[1]) * normal[1]
        + (world[2] - center[2]) * normal[2];
    let projected = [
        world[0] - normal[0] * distance,
        world[1] - normal[1] * distance,
        world[2] - normal[2] * distance,
    ];
    Ok((edit.object, projected, edit.instance_offset))
}

fn validate_connector(connector: &CutConnector) -> Result<(), SliceError> {
    let values = [
        connector.position[0],
        connector.position[1],
        connector.position[2],
        f64::from(connector.radius),
        f64::from(connector.height),
        f64::from(connector.radius_tolerance),
        f64::from(connector.height_tolerance),
        f64::from(connector.z_angle),
        f64::from(connector.space_proportion),
        f64::from(connector.bulge_proportion),
    ];
    if !values.iter().all(|value| value.is_finite())
        || connector.radius <= 0.0
        || connector.height <= 0.0
        || connector.radius_tolerance < 0.0
        || connector.height_tolerance < 0.0
        || !(0.0..=std::f32::consts::PI + 1e-6).contains(&connector.z_angle)
    {
        return Err(SliceError::InvalidInput(
            "the connector needs a finite position, positive size and depth, nonnegative tolerances, and rotation in [0, 180] degrees"
                .into(),
        ));
    }
    if connector.attributes.kind == CutConnectorType::Snap
        && (!(0.10..=0.50).contains(&connector.space_proportion)
            || !(0.05..=connector.space_proportion).contains(&connector.bulge_proportion))
    {
        return Err(SliceError::InvalidInput(
            "the snap proportions must be in [10, 50] and [5, space] percent".into(),
        ));
    }
    Ok(())
}

fn require_inside_contour(session: &PlaterSession, point: [f64; 3]) -> Result<(), SliceError> {
    let edit = session
        .cut_plane
        .as_ref()
        .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
    let inverse = edit
        .rotation
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("cut plane rotation is singular".into()))?;
    let local = inverse.transform_point(crate::project::Point3d::new(
        point[0] - edit.center[0],
        point[1] - edit.center[1],
        point[2] - edit.center[2],
    ));
    let segments = session.cut_contour_segments()?;
    if !inside_contour(&segments, [local.x, local.y]) {
        return Err(SliceError::InvalidInput(
            "the connector must be inside the cut contour".into(),
        ));
    }
    Ok(())
}

impl PlaterSession {
    /// The active cut plane's editable connectors (`ModelObject::cut_connectors`).
    pub fn cut_plane_connectors(&self) -> Result<Vec<CutConnector>, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        Ok(self
            .project
            .objects()
            .get(edit.object)
            .map(|object| object.cut_connectors().to_vec())
            .unwrap_or_default())
    }

    /// `GLGizmoCut3D::add_connector`: a default Plug centered at the projected plane point.
    pub fn cut_connector_add(&mut self, world: [f64; 3]) -> Result<CutConnector, SliceError> {
        let (object, projected, offset) = plane_point(self, world)?;
        require_inside_contour(self, projected)?;
        let edit = self
            .cut_plane
            .as_ref()
            .expect("plane point found the frame");
        let connector = CutConnector {
            position: [
                projected[0] - offset[0],
                projected[1] - offset[1],
                projected[2] - offset[2],
            ],
            rotation: column_major(edit.rotation),
            radius: 1.25,
            height: 3.0,
            radius_tolerance: 0.0,
            height_tolerance: 0.1,
            z_angle: 0.0,
            attributes: CutConnectorAttributes {
                kind: CutConnectorType::Plug,
                style: CutConnectorStyle::Prism,
                shape: CutConnectorShape::Circle,
            },
            space_proportion: 0.3,
            bulge_proportion: 0.15,
        };
        self.project.objects_mut()[object]
            .cut_connectors_mut()
            .push(connector.clone());
        Ok(connector)
    }

    /// `GLGizmoCut3D::add_connector` with the current panel settings.
    pub fn cut_connector_add_with(
        &mut self,
        world: [f64; 3],
        mut template: CutConnector,
    ) -> Result<CutConnector, SliceError> {
        let (object, projected, offset) = plane_point(self, world)?;
        require_inside_contour(self, projected)?;
        let edit = self
            .cut_plane
            .as_ref()
            .expect("plane point found the frame");
        template.position = [
            projected[0] - offset[0],
            projected[1] - offset[1],
            projected[2] - offset[2],
        ];
        template.rotation = column_major(edit.rotation);
        validate_connector(&template)?;
        self.project.objects_mut()[object]
            .cut_connectors_mut()
            .push(template.clone());
        Ok(template)
    }

    /// Replaces the active object's connector list (panel multi-selection edits).
    pub fn cut_connectors_replace(
        &mut self,
        connectors: Vec<CutConnector>,
    ) -> Result<Vec<CutConnector>, SliceError> {
        let object = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?
            .object;
        for connector in &connectors {
            validate_connector(connector)?;
        }
        *self.project.objects_mut()[object].cut_connectors_mut() = connectors;
        self.cut_plane_connectors()
    }

    /// `dragging_connector`: moves one connector on the cut plane.
    pub fn cut_connector_move(
        &mut self,
        index: usize,
        world: [f64; 3],
    ) -> Result<CutConnector, SliceError> {
        let (object, projected, offset) = plane_point(self, world)?;
        require_inside_contour(self, projected)?;
        let connectors = self.project.objects_mut()[object].cut_connectors_mut();
        let connector = connectors
            .get_mut(index)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no connector {index}")))?;
        connector.position = [
            projected[0] - offset[0],
            projected[1] - offset[1],
            projected[2] - offset[2],
        ];
        Ok(connector.clone())
    }

    /// Removes one connector from the active object.
    pub fn cut_connector_remove(&mut self, index: usize) -> Result<CutConnector, SliceError> {
        let object = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?
            .object;
        let connectors = self.project.objects_mut()[object].cut_connectors_mut();
        if index >= connectors.len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no connector {index}"
            )));
        }
        Ok(connectors.remove(index))
    }

    /// Removes every connector from the active object.
    pub fn cut_connector_clear(&mut self) -> Result<(), SliceError> {
        let object = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?
            .object;
        self.project.objects_mut()[object]
            .cut_connectors_mut()
            .clear();
        Ok(())
    }
}
