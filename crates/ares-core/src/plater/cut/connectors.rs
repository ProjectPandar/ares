//! Editable connectors on a `ModelObject` (`GLGizmoCut.cpp:3908-3960`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::{
    CutConnector, CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType,
    Point3d, column_major,
};

fn point(point: Point3d) -> [f64; 3] {
    [point.x, point.y, point.z]
}

fn instance_offset(
    session: &PlaterSession,
    object: usize,
    instance: usize,
) -> Result<[f64; 3], SliceError> {
    let item = session
        .project
        .objects()
        .get(object)
        .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
    let selected = item
        .instances()
        .get(instance)
        .ok_or_else(|| SliceError::InvalidInput(format!("no instance {instance}")))?;
    Ok(point(
        selected
            .transform()
            .transform_point(Point3d::new(0.0, 0.0, 0.0)),
    ))
}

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
    let offset = instance_offset(session, edit.object, edit.instance)?;
    Ok((edit.object, projected, offset))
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
        };
        self.project.objects_mut()[object]
            .cut_connectors_mut()
            .push(connector.clone());
        Ok(connector)
    }

    /// `dragging_connector`: moves one connector on the cut plane.
    pub fn cut_connector_move(
        &mut self,
        index: usize,
        world: [f64; 3],
    ) -> Result<CutConnector, SliceError> {
        let (object, projected, offset) = plane_point(self, world)?;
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
