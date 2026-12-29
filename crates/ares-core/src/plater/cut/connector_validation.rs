//! Connector checks (`GLGizmoCut3D::is_outside_of_cut_contour`,
//! `is_conflict_for_connector`, `check_and_update_connectors_state`,
//! `GLGizmoCut.cpp:3240-3360`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::{CutConnector, CutConnectorShape, Point3d, Transform3d};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutConnectorValidation {
    pub invalid: Vec<usize>,
    pub outside_contour: u32,
    pub outside_object: u32,
    pub overlap: bool,
    pub valid_contour: bool,
}

fn cut_point(
    transform: Transform3d,
    inverse: Transform3d,
    center: [f64; 3],
    vertex: Point3d,
) -> [f64; 3] {
    let world = transform.transform_point(vertex);
    let local = inverse.transform_point(Point3d::new(
        world.x - center[0],
        world.y - center[1],
        world.z - center[2],
    ));
    [local.x, local.y, local.z]
}

fn push_unique(points: &mut Vec<[f64; 2]>, point: [f64; 2]) {
    if points
        .iter()
        .all(|existing| (existing[0] - point[0]).hypot(existing[1] - point[1]) > 1e-9)
    {
        points.push(point);
    }
}

type Segment = ([f64; 2], [f64; 2]);

fn edge_hits(a: [f64; 3], b: [f64; 3], hits: &mut Vec<[f64; 2]>) {
    if a[2].abs() <= 1e-9 {
        push_unique(hits, [a[0], a[1]]);
    }
    if (a[2] > 1e-9 && b[2] < -1e-9) || (a[2] < -1e-9 && b[2] > 1e-9) {
        let t = a[2] / (a[2] - b[2]);
        push_unique(hits, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
}

fn slice_segments(
    session: &PlaterSession,
    object: usize,
    instance: usize,
) -> Result<Vec<Vec<Segment>>, SliceError> {
    let edit = session
        .cut_plane
        .as_ref()
        .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
    let item = session
        .project
        .objects()
        .get(object)
        .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
    let selected = item
        .instances()
        .get(instance)
        .ok_or_else(|| SliceError::InvalidInput(format!("no instance {instance}")))?;
    let inverse = edit
        .rotation
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("cut plane rotation is singular".into()))?;
    let mut contours = Vec::new();
    for volume in item.volumes() {
        let transform = selected.transform().then(volume.transform());
        let vertices = volume.mesh().vertices();
        let mut segments = Vec::new();
        for triangle in volume.mesh().triangles() {
            let points = triangle
                .map(|index| cut_point(transform, inverse, edit.center, vertices[index as usize]));
            let mut hits = Vec::new();
            for index in 0..3 {
                edge_hits(points[index], points[(index + 1) % 3], &mut hits);
            }
            if hits.len() >= 2 {
                segments.push((hits[0], hits[1]));
            }
        }
        contours.push(segments);
    }
    Ok(contours)
}

pub(super) fn inside_contour(segments: &[Segment], point: [f64; 2]) -> bool {
    if segments.is_empty() {
        return false;
    }
    let mut inside = false;
    for &(a, b) in segments {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length_sq = dx * dx + dy * dy;
        if length_sq > 0.0 {
            let t = (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length_sq).clamp(0.0, 1.0);
            let nearest = [a[0] + dx * t, a[1] + dy * t];
            if (nearest[0] - point[0]).hypot(nearest[1] - point[1]) <= 1e-6 {
                return true;
            }
        }
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if x > point[0] {
                inside = !inside;
            }
        }
    }
    inside
}

pub(super) fn inside_any(contours: &[Vec<Segment>], point: [f64; 2]) -> bool {
    contours
        .iter()
        .any(|segments| inside_contour(segments, point))
}

fn ring_sectors(shape: CutConnectorShape) -> usize {
    match shape {
        CutConnectorShape::Triangle => 3,
        CutConnectorShape::Square => 4,
        CutConnectorShape::Circle => 60,
        CutConnectorShape::Hexagon => 6,
    }
}

fn outside_of_contour(
    edit: &super::plane::CutPlaneEdit,
    segments: &[Vec<Segment>],
    connector: &CutConnector,
    world: [f64; 3],
) -> bool {
    let inverse = edit.rotation.try_inverse_affine();
    let Some(inverse) = inverse else {
        return true;
    };
    let center = inverse.transform_point(Point3d::new(
        world[0] - edit.center[0],
        world[1] - edit.center[1],
        world[2] - edit.center[2],
    ));
    if !inside_any(segments, [center.x, center.y]) {
        return true;
    }
    let sectors = ring_sectors(connector.attributes.shape);
    let step = std::f64::consts::TAU / sectors as f64;
    let radius = f64::from(connector.radius);
    for index in 0..sectors {
        let angle = step * index as f64;
        let point = [
            center.x + radius * angle.sin(),
            center.y + radius * angle.cos(),
        ];
        if !inside_any(segments, point) {
            return true;
        }
    }
    false
}

fn outside_object(
    edit: &super::plane::CutPlaneEdit,
    connector: &CutConnector,
    world: [f64; 3],
) -> bool {
    let (minimum, maximum) = crate::project::connector_unit_bounds(
        &connector.attributes,
        connector.space_proportion,
        connector.bulge_proportion,
    );
    let rotation = edit.rotation.as_matrix();
    let radius = f64::from(connector.radius);
    let height = f64::from(connector.height);
    let scale = [radius, radius, height];
    let mut box_min = [f64::INFINITY; 3];
    let mut box_max = [f64::NEG_INFINITY; 3];
    for index in 0..8 {
        let corner = [
            if index & 1 == 0 {
                minimum[0]
            } else {
                maximum[0]
            } * scale[0],
            if index & 2 == 0 {
                minimum[1]
            } else {
                maximum[1]
            } * scale[1],
            if index & 4 == 0 {
                minimum[2]
            } else {
                maximum[2]
            } * scale[2],
        ];
        for axis in 0..3 {
            let value = world[axis]
                + rotation[axis][0] * corner[0]
                + rotation[axis][1] * corner[1]
                + rotation[axis][2] * corner[2];
            box_min[axis] = box_min[axis].min(value);
            box_max[axis] = box_max[axis].max(value);
        }
    }
    (0..3)
        .any(|axis| box_min[axis] < edit.bounds_min[axis] || box_max[axis] > edit.bounds_max[axis])
}

impl PlaterSession {
    pub(crate) fn cut_contour_segments(&self) -> Result<Vec<Vec<Segment>>, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        slice_segments(self, edit.object, edit.instance)
    }

    pub fn cut_connector_validation(&self) -> Result<CutConnectorValidation, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let segments = self.cut_contour_segments()?;
        let valid_contour = segments.iter().any(|contour| !contour.is_empty());
        let item = self
            .project
            .objects()
            .get(edit.object)
            .ok_or_else(|| SliceError::InvalidInput("there is no cut plane object".into()))?;
        let connectors = item.cut_connectors();
        let mut validation = CutConnectorValidation {
            invalid: Vec::new(),
            outside_contour: 0,
            outside_object: 0,
            overlap: false,
            valid_contour,
        };
        for (index, connector) in connectors.iter().enumerate() {
            let world = [
                connector.position[0] + edit.instance_offset[0],
                connector.position[1] + edit.instance_offset[1],
                connector.position[2] + edit.instance_offset[2],
            ];
            if outside_of_contour(edit, &segments, connector, world) {
                validation.outside_contour += 1;
                validation.invalid.push(index);
                continue;
            }
            if outside_object(edit, connector, world) {
                validation.outside_object += 1;
                validation.invalid.push(index);
                continue;
            }
            let overlapping = connectors.iter().enumerate().any(|(other_index, other)| {
                other_index != index
                    && (other.position[0] - connector.position[0])
                        .hypot(other.position[1] - connector.position[1])
                        .hypot(other.position[2] - connector.position[2])
                        < f64::from(other.radius + connector.radius)
            });
            if overlapping {
                validation.overlap = true;
                validation.invalid.push(index);
            }
        }
        Ok(validation)
    }
}
