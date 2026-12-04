//! The one-sided connectors of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d, centered_mesh,
    connector::{HOLE_OVERLAP, connector_transform, point, radial_mesh, square_mesh},
    snap::snap_mesh,
};
use crate::{
    CutPlugShape, CutPlugStyle,
    plater::OneSidedConnector,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn cut_one_sided(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (connectors, from_cut): (impl Iterator<Item = OneSidedConnector>, Transform3d),
        (object_id, label): (u32, u32),
    ) -> Vec<Self> {
        let origin = Point3d::new(0.0, 0.0, 0.0);
        let offset = selected.transform().transform_point(origin);
        let frame = (offset, from_cut.transform_point(origin).z);
        let mut halves = halves.map(|part| (part.uncentered_min_z, vec![part.volume]));
        for (index, connector) in connectors.enumerate() {
            let ordinal = index as u32 + 1;
            let ids = halves
                .each_ref()
                .map(|(_, volumes)| volumes[0].id() + ordinal);
            for ((_, volumes), tool) in
                halves
                    .iter_mut()
                    .zip(self.connector_pair(connector, frame, (ordinal, ids)))
            {
                volumes.push(tool);
            }
        }
        halves
            .into_iter()
            .enumerate()
            .map(|(side, (min_z, volumes))| {
                let side = side as u32;
                self.cut_object(
                    selected,
                    volumes,
                    (object_id + side, label + side),
                    (Transform3d::IDENTITY, min_z),
                )
            })
            .collect()
    }

    fn connector_pair(
        &self,
        connector: OneSidedConnector,
        (offset, z): (Point3d, f64),
        (ordinal, [upper_id, lower_id]): (u32, [u32; 2]),
    ) -> [ProjectVolume; 2] {
        let (center, [radius, depth, radial, axial]) = connector.dimensions();
        let [radius, depth] = [radius, depth].map(f64::from);
        let height_tolerance = f64::from(axial);
        let peg_center = Point3d::new(center[0] - offset.x, center[1] - offset.y, z + 0.5 * depth);
        let hole_center = Point3d::new(
            peg_center.x,
            peg_center.y,
            peg_center.z + 0.5 * (height_tolerance - HOLE_OVERLAP),
        );
        let hole = connector_transform(
            radius + f64::from(radial),
            depth + height_tolerance + HOLE_OVERLAP,
            hole_center,
        );
        let peg = connector_transform(radius, depth, peg_center);
        let ([hole_mesh, peg_mesh], cut_connector) = match connector {
            OneSidedConnector::Plug(plug) => {
                let top_radius = match plug.style {
                    CutPlugStyle::Prism => 1.0,
                    CutPlugStyle::Frustum => 0.5,
                };
                let mesh = profile(match plug.shape {
                    CutPlugShape::Circle => radial_mesh(top_radius, 360),
                    CutPlugShape::Square => square_mesh(top_radius),
                });
                let metadata = CutConnector {
                    kind: CutConnectorKind::Plug,
                    radius_tolerance: radial,
                    height_tolerance: axial,
                };
                ([mesh.clone(), mesh], Some(metadata))
            }
            OneSidedConnector::Snap(_) => (
                [profile(radial_mesh(1.0, 360)), centered_mesh(snap_mesh()).0],
                None,
            ),
        };

        [
            (upper_id, hole_mesh, hole, ProjectVolumeType::NegativeVolume),
            (lower_id, peg_mesh, peg, ProjectVolumeType::ModelPart),
        ]
        .map(|(id, mesh, transform, kind)| {
            let mut volume = ProjectVolume::new(
                self.source_model_path.clone(),
                id,
                mesh,
                transform,
                (
                    format!("Connector-{ordinal}"),
                    kind,
                    Default::default(),
                    Transform3d::IDENTITY,
                ),
            );
            volume.cut_connector = cut_connector;
            volume
        })
    }
}

fn profile(mesh: CutMesh) -> ProjectMesh {
    ProjectMesh::new(
        mesh.vertices.into_iter().map(point).collect(),
        mesh.triangles,
        Vec::new(),
    )
}
