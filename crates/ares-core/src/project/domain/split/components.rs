use super::super::{Point3d, ProjectMesh};
use crate::{SliceError, mesh_slicer::index_mesh_edges};

#[derive(Clone)]
pub(super) struct Component {
    pub(super) mesh: ProjectMesh,
    pub(super) center: Point3d,
}

pub(super) fn split_mesh(mesh: &ProjectMesh) -> Result<Vec<Component>, SliceError> {
    if mesh.triangles().is_empty() {
        return Ok(Vec::new());
    }
    let topology = index_mesh_edges(mesh.triangles())?;
    let neighbors = topology.build_face_neighbors();
    let mut visited = vec![false; mesh.triangles().len()];
    let mut components = Vec::new();
    // `NeighborVisitor::visit` (`MeshSplitImpl.hpp:55-82`): a stack, so faces are
    // recorded in DFS discovery order, neighbors in local-edge order.
    for first in 0..visited.len() {
        if visited[first] {
            continue;
        }
        let faces = collect_component_faces(first, &neighbors, &mut visited);
        components.push(component(mesh, &faces));
    }
    Ok(components)
}

fn collect_component_faces(
    first: usize,
    neighbors: &[[Option<usize>; 3]],
    visited: &mut [bool],
) -> Vec<usize> {
    let mut faces = vec![first];
    visited[first] = true;
    let mut stack = vec![first];
    while let Some(face) = stack.pop() {
        for neighbor in neighbors[face].into_iter().flatten() {
            if std::mem::replace(&mut visited[neighbor], true) {
                continue;
            }
            faces.push(neighbor);
            stack.push(neighbor);
        }
    }
    faces
}

pub(super) fn whole_component(mesh: &ProjectMesh) -> Component {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices() {
        for axis in 0..3 {
            min[axis] = min[axis].min([vertex.x, vertex.y, vertex.z][axis]);
            max[axis] = max[axis].max([vertex.x, vertex.y, vertex.z][axis]);
        }
    }
    let center = Point3d::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    let vertices = mesh
        .vertices()
        .iter()
        .map(|vertex| {
            Point3d::new(
                vertex.x - center.x,
                vertex.y - center.y,
                vertex.z - center.z,
            )
        })
        .collect();
    let mut centered = ProjectMesh::new_with_repair_statistics(
        vertices,
        mesh.triangles().to_vec(),
        mesh.face_properties().to_vec(),
        mesh.repair_statistics().clone(),
    );
    centered.supported_facets = mesh.supported_facets.clone();
    centered.mmu_segmentation_facets = mesh.mmu_segmentation_facets.clone();
    centered.fuzzy_skin_facets = mesh.fuzzy_skin_facets.clone();
    centered.seam_facets = mesh.seam_facets.clone();
    Component {
        mesh: centered,
        center,
    }
}

fn component(mesh: &ProjectMesh, faces: &[usize]) -> Component {
    let mut vertices = Vec::new();
    let mut remap = std::collections::BTreeMap::new();
    let mut triangles = Vec::with_capacity(faces.len());
    let mut face_properties = Vec::with_capacity(faces.len());
    for &face in faces {
        let triangle = mesh.triangles()[face].map(|index| {
            *remap.entry(index).or_insert_with(|| {
                let mapped = vertices.len() as u32;
                vertices.push(mesh.vertices()[index as usize]);
                mapped
            })
        });
        triangles.push(triangle);
        if let Some(property) = mesh.face_properties().get(face) {
            face_properties.push(property.clone());
        }
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in &vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min([vertex.x, vertex.y, vertex.z][axis]);
            max[axis] = max[axis].max([vertex.x, vertex.y, vertex.z][axis]);
        }
    }
    let center = Point3d::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    for vertex in &mut vertices {
        vertex.x -= center.x;
        vertex.y -= center.y;
        vertex.z -= center.z;
    }
    // `TriangleMesh::split` (`TriangleMesh.cpp:406-421`) flips a part whose signed
    // volume is negative.
    let signed_volume: f64 = triangles
        .iter()
        .map(|&[a, b, c]| {
            let p = |i: u32| vertices[i as usize];
            let (p0, p1, p2) = (p(a), p(b), p(c));
            (p0.x * (p1.y * p2.z - p1.z * p2.y) - p0.y * (p1.x * p2.z - p1.z * p2.x)
                + p0.z * (p1.x * p2.y - p1.y * p2.x))
                / 6.0
        })
        .sum();
    if signed_volume < 0.0 {
        for triangle in &mut triangles {
            triangle.swap(1, 2);
        }
    }
    Component {
        mesh: ProjectMesh::new(vertices, triangles, face_properties),
        center,
    }
}

/// `its_split` (`MeshSplitImpl.hpp:122-190`) without `TriangleMesh::split`'s
/// centering or volume flip: vertices are compacted in facet discovery order
/// and face vertex order is kept verbatim for CSG export transforms.
pub(crate) fn raw_split_mesh(mesh: &ProjectMesh) -> Result<Vec<ProjectMesh>, SliceError> {
    if mesh.triangles().is_empty() {
        return Ok(Vec::new());
    }
    let topology = index_mesh_edges(mesh.triangles())?;
    let neighbors = topology.build_face_neighbors();
    let mut visited = vec![false; mesh.triangles().len()];
    let mut parts = Vec::new();
    for first in 0..visited.len() {
        if visited[first] {
            continue;
        }
        let faces = collect_component_faces(first, &neighbors, &mut visited);
        let mut vertices = Vec::new();
        let mut remap = std::collections::BTreeMap::new();
        let mut triangles = Vec::with_capacity(faces.len());
        for &face in &faces {
            let triangle = mesh.triangles()[face]
                .map(|index| compact_vertex(mesh, index, &mut vertices, &mut remap));
            triangles.push(triangle);
        }
        parts.push(ProjectMesh::new(vertices, triangles, Vec::new()));
    }
    Ok(parts)
}

fn compact_vertex(
    mesh: &ProjectMesh,
    index: u32,
    vertices: &mut Vec<Point3d>,
    remap: &mut std::collections::BTreeMap<u32, u32>,
) -> u32 {
    if let Some(&mapped) = remap.get(&index) {
        return mapped;
    }
    let mapped = vertices.len() as u32;
    vertices.push(mesh.vertices()[index as usize]);
    remap.insert(index, mapped);
    mapped
}
