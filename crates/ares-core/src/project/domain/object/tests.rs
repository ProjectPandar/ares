use super::ProjectObject;
use crate::Transform3d;
use crate::project::cut_information::{CutConnector, CutConnectorKind};
use crate::project::{Point3d, ProjectMesh, ProjectVolume, ProjectVolumeType};

fn mesh(triangles: usize) -> ProjectMesh {
    ProjectMesh::new(
        vec![
            Point3d::new(0.0, 0.0, 0.0),
            Point3d::new(1.0, 0.0, 0.0),
            Point3d::new(0.0, 1.0, 0.0),
        ],
        vec![[0, 1, 2]; triangles],
        Vec::new(),
    )
}

fn volume(mesh: ProjectMesh) -> ProjectVolume {
    ProjectVolume::new(
        "model.stl".to_owned(),
        0,
        mesh,
        Transform3d::IDENTITY,
        (
            "part".to_owned(),
            ProjectVolumeType::ModelPart,
            Default::default(),
            Transform3d::IDENTITY,
        ),
    )
}

fn object(volumes: Vec<ProjectVolume>) -> ProjectObject {
    ProjectObject::new(
        "model.stl".to_owned(),
        1,
        (
            "object".to_owned(),
            String::new(),
            Default::default(),
            Default::default(),
        ),
        volumes,
        Vec::new(),
    )
}

#[test]
fn simplify_suggestion_starts_at_one_million_triangles() {
    assert!(!object(vec![volume(mesh(999_999))]).simplify_suggestion());
    assert!(object(vec![volume(mesh(1_000_000))]).simplify_suggestion());
    let huge = volume(mesh(1_000_000));
    assert!(!object(vec![huge.clone(), huge]).simplify_suggestion());
}

#[test]
fn has_connectors_reports_a_volume_with_a_cut_connector() {
    let mut part = volume(mesh(1));
    assert!(!object(vec![part.clone()]).has_connectors());
    part.cut_connector = Some(CutConnector {
        kind: CutConnectorKind::Plug,
        radius_tolerance: 0.5,
        height_tolerance: 1.5,
    });
    assert!(object(vec![part]).has_connectors());
}
