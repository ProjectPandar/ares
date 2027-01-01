//! Connector and dowel plane cuts on multi-volume / multi-instance objects
//! (`CutUtils.cpp:100-166,192-214,302-400`).

use super::{
    CutConnectors, CutPart, CutPlane, Point3d, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d, cut_mesh, cut_vertex,
    dowel::DowelProfile,
    multi::{CutResultRequest, modifier_volume},
};
use crate::{
    CutConnectorEntry, CutDowel, CutDowelShape, CutOrientedConnector, CutPlacement,
    CutPlacementChoice, SliceError,
};

fn modifier_sides(to_cut: Transform3d, volume: &ProjectVolume) -> (bool, bool) {
    let (min_z, max_z) = volume.mesh.vertices().iter().fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(min, max), &point| {
            let z = to_cut.transform_point(point).z;
            (min.min(z), max.max(z))
        },
    );
    let crossed = min_z <= 0.0 && max_z >= 0.0;
    (min_z >= 0.0 || crossed, max_z <= 0.0 || crossed)
}

struct ConnectorResult {
    upper: Vec<ProjectVolume>,
    lower: Vec<ProjectVolume>,
    pins: Vec<ProjectObject>,
    next_id: u32,
}

#[derive(Clone, Copy)]
struct ConnectorCut<'a> {
    selected_index: usize,
    plane: &'a CutPlane,
    object_id: u32,
    label: u32,
}

struct DowelRequest<'a, C> {
    dowel: &'a CutDowel<C>,
    profile: DowelProfile,
    center: Point3d,
    from_cut: Transform3d,
    to_cut: Option<Transform3d>,
    name: &'a str,
}

impl ConnectorResult {
    fn push_tools(&mut self, [upper, lower]: [ProjectVolume; 2]) {
        self.upper.push(upper);
        self.lower.push(lower);
    }

    fn push_modifier(&mut self, volume: &ProjectVolume, transform: Transform3d, upper: bool) {
        let copy = modifier_volume(volume, self.next_id, transform);
        self.next_id += 1;
        if upper {
            self.upper.push(copy);
        } else {
            self.lower.push(copy);
        }
    }
}

fn cut_solid(
    volume: &ProjectVolume,
    to_cut: Transform3d,
    from_cut: Transform3d,
    result: &mut ConnectorResult,
) -> Result<(), SliceError> {
    let mut triangles = volume.mesh.triangles().to_vec();
    if to_cut.linear_determinant() < 0.0 {
        for triangle in &mut triangles {
            triangle.swap(1, 2);
        }
    }
    let vertices = volume
        .mesh
        .vertices()
        .iter()
        .map(|&point| cut_vertex(to_cut, point))
        .collect();
    let parts = cut_mesh(vertices, &triangles, 0.0)?;
    for (part, side) in parts
        .into_iter()
        .zip([&mut result.upper, &mut result.lower])
    {
        if part.triangles.is_empty() {
            continue;
        }
        let id = result.next_id;
        result.next_id += 1;
        let part = CutPart::new(part, from_cut, volume, id);
        side.push(part.volume);
    }
    Ok(())
}

fn distribute_modifier(
    volume: &ProjectVolume,
    to_cut: Transform3d,
    transform: Transform3d,
    result: &mut ConnectorResult,
) {
    let (up, low) = modifier_sides(to_cut, volume);
    if up {
        result.push_modifier(volume, transform, true);
    }
    if low {
        result.push_modifier(volume, transform, false);
    }
}

impl ProjectObject {
    pub(super) fn cut_connectors_multi(
        &self,
        selected_index: usize,
        plane: &CutPlane,
        connectors: CutConnectors<'_>,
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let selected = &self.instances[selected_index];
        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, instance_to_cut) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        let mut result = ConnectorResult {
            upper: Vec::new(),
            lower: Vec::new(),
            pins: Vec::new(),
            next_id: volume_id,
        };
        let cut = ConnectorCut {
            selected_index,
            plane,
            object_id,
            label,
        };
        for volume in &self.volumes {
            match volume.volume_type {
                ProjectVolumeType::ModelPart if !volume.mesh.triangles().is_empty() => {
                    let to_cut = instance_to_cut.then(instance_linear).then(volume.transform);
                    cut_solid(volume, to_cut, from_cut, &mut result)?;
                }
                ProjectVolumeType::ModelPart => {}
                _ => {
                    let to_cut = instance_to_cut.then(instance_linear).then(volume.transform);
                    let transform = instance_linear.then(volume.transform);
                    distribute_modifier(volume, to_cut, transform, &mut result);
                }
            }
        }
        let plane_z = from_cut.transform_point(Point3d::new(0.0, 0.0, 0.0)).z;
        let placement = match connectors {
            CutConnectors::Horizontal(entries, _) => {
                self.horizontal_connectors(cut, (offset, from_cut, plane_z), entries, &mut result)?;
                CutPlacement {
                    upper: CutPlacementChoice::KeepOrientation,
                    lower: CutPlacementChoice::KeepOrientation,
                }
            }
            CutConnectors::Oriented(entries) => {
                let placed = CutPlacement::default();
                self.oriented_connectors(
                    cut,
                    (offset, from_cut, instance_to_cut),
                    entries,
                    &mut result,
                )?;
                placed
            }
            CutConnectors::OrientedPlaced(entries, placed) => {
                self.oriented_connectors(
                    cut,
                    (offset, from_cut, instance_to_cut),
                    entries,
                    &mut result,
                )?;
                placed
            }
        };
        let mut results = Vec::new();
        for (side, volumes) in [(0usize, result.upper), (1usize, result.lower)] {
            let choice = if side == 0 {
                placement.upper
            } else {
                placement.lower
            };
            let id = object_id + side as u32;
            results.push(self.cut_result_with(
                id,
                volumes,
                CutResultRequest {
                    selected_index,
                    plane,
                    placement: Some((side, choice)),
                    prune: true,
                    label: label + side as u32 * self.instances.len() as u32,
                },
            ));
        }
        results.extend(result.pins);
        Ok(results)
    }

    fn horizontal_connectors(
        &self,
        cut: ConnectorCut<'_>,
        (offset, from_cut, plane_z): (Point3d, Transform3d, f64),
        entries: &[CutConnectorEntry],
        result: &mut ConnectorResult,
    ) -> Result<(), SliceError> {
        for (index, &entry) in entries.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = [result.next_id, result.next_id + 1];
            let tools = match entry {
                CutConnectorEntry::Plug(plug) => {
                    result.next_id += 2;
                    self.plug_volumes(plug, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Snap(snap) => {
                    result.next_id += 2;
                    self.snap_volumes(snap, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Dowel(dowel) => {
                    let center =
                        Point3d::new(dowel.center[0] - offset.x, dowel.center[1] - offset.y, 0.0);
                    self.add_dowel(
                        cut,
                        DowelRequest {
                            dowel: &dowel,
                            profile: dowel_profile(dowel.shape),
                            center,
                            from_cut,
                            to_cut: None,
                            name: &name,
                        },
                        result,
                    )?
                }
            };
            result.push_tools(tools);
        }
        Ok(())
    }

    fn oriented_connectors(
        &self,
        cut: ConnectorCut<'_>,
        (offset, from_cut, to_cut): (Point3d, Transform3d, Transform3d),
        entries: &[CutOrientedConnector],
        result: &mut ConnectorResult,
    ) -> Result<(), SliceError> {
        for (index, &connector) in entries.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = [result.next_id, result.next_id + 1];
            let tools = match connector {
                CutOrientedConnector::Plug(plug) => {
                    result.next_id += 2;
                    self.oriented_plug_volumes(plug, (offset, from_cut, &name, ids))
                }
                CutOrientedConnector::Snap(snap) => {
                    result.next_id += 2;
                    self.oriented_snap_volumes(snap, (offset, from_cut, &name, ids))
                }
                CutOrientedConnector::Dowel(dowel)
                | CutOrientedConnector::RoundDowel(dowel)
                | CutOrientedConnector::HexagonalDowel(dowel)
                | CutOrientedConnector::TriangularDowel(dowel) => {
                    let center = Point3d::new(
                        dowel.center[0] - offset.x,
                        dowel.center[1] - offset.y,
                        dowel.center[2] - offset.z,
                    );
                    self.add_dowel(
                        cut,
                        DowelRequest {
                            dowel: &dowel,
                            profile: oriented_dowel_profile(connector),
                            center,
                            from_cut,
                            to_cut: Some(to_cut),
                            name: &name,
                        },
                        result,
                    )?
                }
            };
            result.push_tools(tools);
        }
        Ok(())
    }

    fn add_dowel<C: Copy>(
        &self,
        cut: ConnectorCut<'_>,
        request: DowelRequest<'_, C>,
        result: &mut ConnectorResult,
    ) -> Result<[ProjectVolume; 2], SliceError> {
        let pin_index = result.pins.len() as u32;
        let upper_id = result.next_id;
        let lower_id = result.next_id + 1;
        let pin_volume_id = result.next_id + 2;
        result.next_id += 3;
        let (tools, pin) = self.dowel_volumes(
            (*request.dowel, request.profile),
            (request.center, request.from_cut, request.to_cut),
            request.name,
            [upper_id, lower_id, pin_volume_id],
        )?;
        let pin_name = pin.name.clone();
        let mut pin_object = self.cut_result_with(
            cut.object_id + 2 + pin_index,
            vec![pin],
            CutResultRequest {
                selected_index: cut.selected_index,
                plane: cut.plane,
                placement: None,
                prune: false,
                label: cut.label + (2 + pin_index) * self.instances.len() as u32,
            },
        );
        pin_object.name.push_str("-Dowel-");
        pin_object.name.push_str(&pin_name);
        result.pins.push(pin_object);
        Ok(tools)
    }
}

fn dowel_profile(shape: CutDowelShape) -> DowelProfile {
    match shape {
        CutDowelShape::Square => DowelProfile::Square,
        CutDowelShape::Circle => DowelProfile::Round,
        CutDowelShape::Hexagon => DowelProfile::Hexagon,
        CutDowelShape::Triangle => DowelProfile::Triangle,
    }
}

fn oriented_dowel_profile(connector: CutOrientedConnector) -> DowelProfile {
    match connector {
        CutOrientedConnector::RoundDowel(_) => DowelProfile::Round,
        CutOrientedConnector::HexagonalDowel(_) => DowelProfile::Hexagon,
        CutOrientedConnector::TriangularDowel(_) => DowelProfile::Triangle,
        _ => DowelProfile::Square,
    }
}
