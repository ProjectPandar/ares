use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, Error, MeshGL64, OpType};

use super::types::{BooleanError, BooleanOp, IndexedTriangleSet};

pub(super) fn to_manifold(
    mesh: &IndexedTriangleSet,
    transform: crate::Transform3d,
) -> Result<Manifold, BooleanError> {
    if mesh.triangles.is_empty() {
        return Err(BooleanError::Empty);
    }
    let flip = transform.linear_determinant() < 0.0;
    let mut vertices = Vec::with_capacity(mesh.vertices.len() * 3);
    for &[x, y, z] in &mesh.vertices {
        let point = transform.transform_point(crate::Point3d::new(x, y, z));
        vertices.extend([point.x, point.y, point.z]);
    }
    let mut triangles = Vec::with_capacity(mesh.triangles.len() * 3);
    for &[a, b, c] in &mesh.triangles {
        if flip {
            triangles.extend([u64::from(a), u64::from(c), u64::from(b)]);
        } else {
            triangles.extend([u64::from(a), u64::from(b), u64::from(c)]);
        }
    }
    let gl = MeshGL64 {
        num_prop: 3,
        vert_properties: vertices,
        tri_verts: triangles,
        ..Default::default()
    };
    let manifold = Manifold::from_mesh_gl64_robust(&gl);
    status(manifold.status())?;
    Ok(manifold)
}

pub(super) fn operate(a: &Manifold, b: &Manifold, op: BooleanOp) -> Result<Manifold, BooleanError> {
    let result = match op {
        BooleanOp::Union => a.union_with_engine(b, BooleanEngine::Auto),
        BooleanOp::Difference => a.difference_with_engine(b, BooleanEngine::Auto),
        BooleanOp::Intersection => a.intersection_with_engine(b, BooleanEngine::Auto),
    };
    status(result.status())?;
    Ok(result)
}

pub(super) fn op_type(op: BooleanOp) -> OpType {
    match op {
        BooleanOp::Union => OpType::Add,
        BooleanOp::Difference => OpType::Subtract,
        BooleanOp::Intersection => OpType::Intersect,
    }
}

pub(super) fn from_manifold(manifold: &Manifold) -> Result<IndexedTriangleSet, BooleanError> {
    status(manifold.status())?;
    if manifold.is_empty() {
        return Ok(IndexedTriangleSet::default());
    }
    let gl = manifold.get_mesh_gl64(0);
    let num_prop = usize::try_from(gl.num_prop).map_err(|_| BooleanError::Engine)?;
    if num_prop < 3 || !gl.vert_properties.len().is_multiple_of(num_prop) {
        return Err(BooleanError::Engine);
    }
    let vertices = gl
        .vert_properties
        .chunks_exact(num_prop)
        .map(|chunk| [chunk[0], chunk[1], chunk[2]])
        .collect();
    if !gl.tri_verts.len().is_multiple_of(3) {
        return Err(BooleanError::Engine);
    }
    let mut triangles = Vec::with_capacity(gl.tri_verts.len() / 3);
    for tri in gl.tri_verts.as_chunks::<3>().0 {
        let index = |value: u64| u32::try_from(value).map_err(|_| BooleanError::Engine);
        triangles.push([index(tri[0])?, index(tri[1])?, index(tri[2])?]);
    }
    Ok(IndexedTriangleSet {
        vertices,
        triangles,
    })
}

fn status(error: Error) -> Result<(), BooleanError> {
    match error {
        Error::NoError => Ok(()),
        Error::NotClosed => Err(BooleanError::NotClosed),
        Error::NotManifold => Err(BooleanError::NotManifold),
        _ => Err(BooleanError::Engine),
    }
}
