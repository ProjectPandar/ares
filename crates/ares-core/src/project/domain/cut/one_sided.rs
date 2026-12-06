//! The one-sided connectors of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, Point3d, ProjectMesh, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
    centered_mesh,
    connector::{HOLE_OVERLAP, connector_transform, point, radial_mesh, square_mesh},
    snap::snap_mesh,
};
use crate::{
    CutPlug, CutPlugShape, CutPlugStyle, CutSnap,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn plug_volumes(
        &self,
        plug: CutPlug,
        frame: (Point3d, f64),
        name: &str,
        ids: [u32; 2],
    ) -> [ProjectVolume; 2] {
        let top_radius = match plug.style {
            CutPlugStyle::Prism => 1.0,
            CutPlugStyle::Frustum => 0.5,
        };
        let mesh = profile(match plug.shape {
            CutPlugShape::Circle => radial_mesh(top_radius, 360),
            CutPlugShape::Square => square_mesh(top_radius),
        });
        self.one_sided_volumes(
            plug.dimensions(),
            (CutConnectorKind::Plug, [mesh.clone(), mesh]),
            frame,
            (name, ids),
        )
    }

    pub(super) fn snap_volumes(
        &self,
        snap: CutSnap,
        frame: (Point3d, f64),
        name: &str,
        ids: [u32; 2],
    ) -> [ProjectVolume; 2] {
        self.one_sided_volumes(
            snap.dimensions(),
            (
                CutConnectorKind::Snap,
                [profile(radial_mesh(1.0, 360)), centered_mesh(snap_mesh()).0],
            ),
            frame,
            (name, ids),
        )
    }

    fn one_sided_volumes(
        &self,
        (center, [radius, depth, radial, axial]): ([f64; 2], [f32; 4]),
        (connector_kind, [hole_mesh, peg_mesh]): (CutConnectorKind, [ProjectMesh; 2]),
        (offset, z): (Point3d, f64),
        (name, [upper_id, lower_id]): (&str, [u32; 2]),
    ) -> [ProjectVolume; 2] {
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
        let cut_connector = CutConnector {
            kind: connector_kind,
            radius_tolerance: radial,
            height_tolerance: axial,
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
                    name.to_owned(),
                    kind,
                    Default::default(),
                    Transform3d::IDENTITY,
                ),
            );
            volume.cut_connector = Some(cut_connector);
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
