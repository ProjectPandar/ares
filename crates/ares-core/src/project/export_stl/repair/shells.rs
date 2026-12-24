//! Shell separation and resolution after the repair of each unit
//! (`MeshRepair.cpp:302-337,1117-1183`).

use std::collections::{HashMap, HashSet};

use super::{
    Face, Failure, Vertex, cross, dot, find, minus, multi, oriented_manifold, self_intersection,
    soup::{Shell, extract_group},
    union, unsupported,
};

/// The largest edge-connected shell stays in place and comes first; the
/// others are copied out in face order (`:302-337`).
pub(super) fn split_shells(mut mesh: Shell) -> Result<Vec<Shell>, Failure> {
    compact_vertices(&mut mesh);
    let mut parts = edge_components(&mesh.faces);
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    let largest = (1..parts.len()).fold(0usize, |best, i| {
        if parts[i].len() > parts[best].len() {
            i
        } else {
            best
        }
    });
    let mut retained = parts.remove(largest);
    compact_faces(&mut retained);
    let mut shells = Vec::with_capacity(parts.len() + 1);
    for part in &parts {
        let faces: Vec<Face> = part.iter().map(|&f| mesh.faces[f]).collect();
        if oriented_manifold(&faces).is_none() {
            // soup_to_meshes would call orient_polygon_soup here (`:295-296`).
            return Err(unsupported("STL repair cannot orient a non-manifold shell").into());
        }
        let sources = part.iter().map(|&f| mesh.sources[f].clone()).collect();
        shells.push(extract_group(&mesh.vertices, &faces, sources));
    }
    mesh.faces = retained.iter().map(|&f| mesh.faces[f]).collect();
    let source = |f: usize| std::mem::take(&mut mesh.sources[f]);
    mesh.sources = retained.into_iter().map(source).collect();
    compact_vertices(&mut mesh);
    shells.insert(0, mesh);
    Ok(shells)
}

fn edge_components(faces: &[Face]) -> Vec<Vec<usize>> {
    let mut parents: Vec<_> = (0..faces.len()).collect();
    let mut owner = HashMap::new();
    for (f, &[a, b, c]) in faces.iter().enumerate() {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if let Some(g) = owner.insert((u.min(v), u.max(v)), f) {
                union(&mut parents, f, g);
            }
        }
    }
    let mut parts = vec![Vec::new(); faces.len()];
    for f in 0..faces.len() {
        parts[find(&mut parents, f)].push(f);
    }
    parts.retain(|part| !part.is_empty());
    parts
}

/// Surface_mesh::collect_garbage moves the last live face into each gap.
pub(super) fn compact_faces(retained: &mut Vec<usize>) {
    let count = retained.len();
    let mut live = std::mem::take(retained).into_iter().peekable();
    for slot in 0..count {
        let index = live
            .next_if_eq(&slot)
            .unwrap_or_else(|| live.next_back().expect("one live face per slot"));
        retained.push(index);
    }
}

/// Unused vertices leave gaps too (Surface_mesh.h:2605-2615).
fn compact_vertices(mesh: &mut Shell) {
    let used: HashSet<usize> = mesh.faces.iter().flatten().copied().collect();
    if used.len() == mesh.vertices.len() {
        return;
    }
    let mut slots: Vec<usize> = (0..mesh.vertices.len()).collect();
    let mut i = 0;
    while i < slots.len() {
        if used.contains(&slots[i]) {
            i += 1;
        } else {
            slots.swap_remove(i);
        }
    }
    let mut local = vec![0; mesh.vertices.len()];
    for (index, &v) in slots.iter().enumerate() {
        local[v] = index;
    }
    mesh.vertices = slots.iter().map(|&v| mesh.vertices[v]).collect();
    for v in mesh.faces.iter_mut().flatten() {
        *v = local[*v];
    }
}

/// Drop flat shells, refuse local self-intersections, then remove or
/// reverse shells by winding. The kept shells follow each other in the
/// result (`:1117-1146,1167-1180`).
pub(super) fn resolve(
    mut shells: Vec<Shell>,
    mut modified: bool,
    tolerance: f64,
) -> Result<Option<Shell>, Failure> {
    let count = shells.len();
    let volumes = shells.iter().map(shell_measure).collect::<Vec<_>>();
    let mut volumes = volumes.into_iter();
    let mut kept_volumes = Vec::with_capacity(count);
    shells.retain(|shell| {
        let (volume, area) = volumes.next().expect("one measure per shell");
        let flat = shell.faces.len() < 4 || volume.abs() <= 0.1 * tolerance * area;
        if !flat {
            kept_volumes.push(volume);
        }
        !flat
    });
    modified |= shells.len() < count;
    let mut resolved_shells = Vec::new();
    let mut resolved_volumes = Vec::new();
    for (shell, volume) in shells.into_iter().zip(kept_volumes) {
        let face_set =
            self_intersection::count::intersecting_face_set(&shell.vertices, &shell.faces);
        if !face_set.is_empty()
            && 20 * face_set.len() <= shell.faces.len()
            && let Some(pieces) =
                super::remesh::remesh_shell(&shell, &face_set.into_iter().collect(), tolerance)?
        {
            modified = true;
            for piece in pieces {
                resolved_volumes.push(shell_measure(&piece).0);
                resolved_shells.push(piece);
            }
            continue;
        }
        resolved_volumes.push(volume);
        resolved_shells.push(shell);
    }
    let shells = resolved_shells;
    let kept_volumes = resolved_volumes;

    let mut vertices = Vec::new();
    let components: Vec<multi::Component> = shells
        .iter()
        .zip(kept_volumes)
        .map(|(shell, volume)| {
            let offset = vertices.len();
            vertices.extend_from_slice(&shell.vertices);
            multi::Component::new(&shell.vertices, &shell.faces, offset, volume)
        })
        .collect();
    let classes = multi::classify_shells(&vertices, &components);
    modified |= classes.remove.contains(&true) || classes.reverse.contains(&true);

    let mut result = Shell {
        vertices: Vec::new(),
        faces: Vec::new(),
        sources: Vec::new(),
    };
    for (index, shell) in shells.into_iter().enumerate() {
        if classes.remove[index] {
            continue;
        }
        let offset = result.vertices.len();
        result.vertices.extend(shell.vertices);
        result.sources.extend(shell.sources);
        result.faces.extend(shell.faces.into_iter().map(|mut face| {
            // A face is written from its stored halfedge, the closing one
            // of the input triangle; reversing the shell moves it.
            if classes.reverse[index] {
                face.swap(1, 2);
            } else {
                face.rotate_right(1);
            }
            face.map(|v| v + offset)
        }));
    }
    if result.faces.is_empty() {
        return Err(Failure::NoVolume);
    }
    Ok(modified.then_some(result))
}

fn shell_measure(shell: &Shell) -> (f64, f64) {
    measure(&shell.vertices, shell.faces.iter().copied())
}

/// Signed volume (`:838-847`) and `PMP::area`. A face starts at the target of
/// its halfedge, and both sums start at the source.
pub(super) fn measure(vertices: &[Vertex], faces: impl IntoIterator<Item = Face>) -> (f64, f64) {
    let (mut volume, mut area) = (0.0, 0.0);
    for face in faces {
        let [q, r, p] = face.map(|v| vertices[v]);
        let (m01, m02, m12) = (
            p[0] * q[1] - q[0] * p[1],
            p[0] * r[1] - r[0] * p[1],
            q[0] * r[1] - r[0] * q[1],
        );
        volume += m01 * r[2] - m02 * q[2] + m12 * p[2];
        let normal = cross(minus(q, p), minus(r, p));
        area += (dot(normal, normal) / 4.0).sqrt();
    }
    (volume / 6.0, area)
}
