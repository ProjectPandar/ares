//! Editable cut connectors stored on a `ModelObject` before a cut
//! (`Model.hpp:262-351`, `GLGizmoCut.cpp:3908-3938`).

use crate::project::Transform3d;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CutConnectorType {
    #[default]
    Plug,
    Dowel,
    Snap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CutConnectorStyle {
    #[default]
    Prism,
    Frustum,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CutConnectorShape {
    Triangle,
    Square,
    Hexagon,
    #[default]
    Circle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutConnectorAttributes {
    #[serde(rename = "type")]
    pub kind: CutConnectorType,
    pub style: CutConnectorStyle,
    pub shape: CutConnectorShape,
}

/// One connector in object-local coordinates with the cut plane rotation used when it was added.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutConnector {
    pub position: [f64; 3],
    pub rotation: [f64; 9],
    pub radius: f32,
    pub height: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
    /// Rotation around the connector axis in radians (`GLGizmoCut3D::render_angle_input`).
    pub z_angle: f32,
    pub attributes: CutConnectorAttributes,
    #[serde(default = "default_snap_space")]
    pub space_proportion: f32,
    #[serde(default = "default_snap_bulge")]
    pub bulge_proportion: f32,
}

fn default_snap_space() -> f32 {
    0.3
}

fn default_snap_bulge() -> f32 {
    0.15
}

pub(crate) fn column_major(transform: Transform3d) -> [f64; 9] {
    let m = transform.as_matrix();
    [
        m[0][0], m[1][0], m[2][0], m[0][1], m[1][1], m[2][1], m[0][2], m[1][2], m[2][2],
    ]
}

pub(crate) fn rotation_transform(rotation: [f64; 9]) -> Transform3d {
    Transform3d::from_rows([
        [rotation[0], rotation[3], rotation[6], 0.0],
        [rotation[1], rotation[4], rotation[7], 0.0],
        [rotation[2], rotation[5], rotation[8], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}
