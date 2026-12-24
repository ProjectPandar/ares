//! `PMP::experimental::remove_self_intersections`
//! (`repair_self_intersections.h:2310-2540`).

mod fill;
mod geom;
mod intersect;
mod manifold;
pub(super) mod mesh;
mod patch;
mod project;
mod projector;
mod refine;
mod replace;
pub(super) mod selection;
mod validate;

use std::collections::BTreeSet;

use super::{Failure, shells::measure, soup::Shell};
use mesh::{Mesh, NULL};
use projector::Projector;
use selection::{
    euler_characteristic_of_selection, expand_face_selection, expand_face_selection_for_removal,
};

const MAX_STEPS: i32 = 7;
const STRONG_DIHEDRAL_ANGLE: f64 = 60.0;

fn remove_self_intersections(faces: &BTreeSet<usize>, mesh: &mut Mesh) -> Result<(), Failure> {
    let projector = Projector::new(mesh);
    manifold::duplicate_non_manifold_vertices(mesh);
    let mut working: BTreeSet<usize> = faces.iter().copied().collect();
    let mut faces_to_treat: BTreeSet<usize> = BTreeSet::new();
    for step in 0..MAX_STEPS {
        if faces_to_treat.is_empty() {
            let range: Vec<usize> = working.iter().copied().collect();
            let pairs = intersect::self_intersection_pairs(mesh, &range);
            for (a, b) in pairs {
                faces_to_treat.insert(a);
                faces_to_treat.insert(b);
            }
        }
        if faces_to_treat.is_empty() {
            break;
        }
        one_step(&mut faces_to_treat, &mut working, mesh, step, &projector)?;
    }
    Ok(())
}

fn one_step(
    faces_to_treat: &mut BTreeSet<usize>,
    working: &mut BTreeSet<usize>,
    mesh: &mut Mesh,
    step: i32,
    projector: &Projector,
) -> Result<(bool, bool), Failure> {
    let faces_to_treat_copy = faces_to_treat.clone();
    let mut something_was_done = false;
    let mut all_fixed = true;
    let mut topology_issue = false;
    while let Some(&seed) = faces_to_treat.iter().next() {
        let mut cc_faces = grow_component(faces_to_treat, mesh, seed);
        if step > 0 {
            let initial = cc_faces.clone();
            expand_face_selection(&initial, mesh, step as u32, &mut cc_faces);
        }
        compact_component(&mut cc_faces, mesh);
        let selected = cc_faces.clone();
        expand_face_selection_for_removal(&selected, mesh, &mut cc_faces);
        for &f in &cc_faces {
            faces_to_treat.remove(&f);
        }
        if cc_faces.len() == 1 {
            continue;
        }
        let mut cc_border_hedges = collect_border(&cc_faces, mesh);
        if cc_border_hedges.is_empty() {
            all_fixed = false;
            continue;
        }
        let chi = euler_characteristic_of_selection(&cc_faces, mesh);
        let mut ctx = fill::RemeshContext {
            working,
            mesh,
            dihedral_angle: STRONG_DIHEDRAL_ANGLE,
            projector,
        };
        if chi != 1 {
            if !ctx.handle_cc_with_complex_topology(&mut cc_border_hedges, &cc_faces)? {
                topology_issue = true;
                all_fixed = false;
            } else {
                something_was_done = true;
            }
            continue;
        }
        if !ctx.remove_self_intersections_with_hole_filling(&mut cc_border_hedges, &cc_faces)? {
            all_fixed = false;
        } else {
            something_was_done = true;
        }
    }
    if !something_was_done {
        *faces_to_treat = faces_to_treat_copy;
    }
    Ok((all_fixed, topology_issue))
}

fn grow_component(faces_to_treat: &BTreeSet<usize>, mesh: &Mesh, seed: usize) -> BTreeSet<usize> {
    let mut cc_faces = BTreeSet::new();
    cc_faces.insert(seed);
    let mut queue = vec![seed];
    while let Some(top) = queue.pop() {
        let mut h = mesh.halfedge(top);
        for _ in 0..3 {
            let adjacent = mesh.face(h ^ 1);
            if adjacent != NULL && faces_to_treat.contains(&adjacent) && cc_faces.insert(adjacent) {
                queue.push(adjacent);
            }
            h = mesh.next(h);
        }
    }
    cc_faces
}

fn compact_component(cc_faces: &mut BTreeSet<usize>, mesh: &Mesh) {
    let snapshot: Vec<usize> = cc_faces.iter().copied().collect();
    let mut bb = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut stack = Vec::new();
    for &fd in &snapshot {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            let p = mesh.points[mesh.target(h)];
            for (k, &v) in p.iter().enumerate() {
                bb.0[k] = bb.0[k].min(v);
                bb.1[k] = bb.1[k].max(v);
            }
            let nf = mesh.face(h ^ 1);
            if nf != NULL && !cc_faces.contains(&nf) {
                stack.push(h ^ 1);
            }
        }
    }
    while let Some(h) = stack.pop() {
        let f = mesh.face(h);
        if cc_faces.contains(&f) {
            continue;
        }
        let p = mesh.points[mesh.target(mesh.next(h))];
        if (0..3).all(|k| p[k] >= bb.0[k] && p[k] <= bb.1[k]) {
            cc_faces.insert(f);
            let candidate = mesh.next(h) ^ 1;
            if mesh.face(candidate) != NULL {
                stack.push(candidate);
            }
            let candidate = mesh.prev(h) ^ 1;
            if mesh.face(candidate) != NULL {
                stack.push(candidate);
            }
        }
    }
}

fn collect_border(cc_faces: &BTreeSet<usize>, mesh: &Mesh) -> Vec<usize> {
    let mut border = Vec::new();
    for &fd in cc_faces {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            if mesh.is_border(h ^ 1) || !cc_faces.contains(&mesh.face(h ^ 1)) {
                border.push(h);
            }
        }
    }
    border
}

/// The `remove_local_self_intersections` attempt (`MeshRepair.cpp:850-874`)
/// followed by `split_shells` and the flat-piece filter (`:1119-1143`).
/// `None` restores the unchanged shell (failed remesh or guard).
pub(in super::super) fn remesh_shell(
    shell: &Shell,
    faces: &BTreeSet<usize>,
    tolerance: f64,
) -> Result<Option<Vec<Shell>>, Failure> {
    let mut mesh = Mesh::from_shell(&shell.vertices, &shell.faces);
    let volume = mesh_measure(&mesh).0;
    remove_self_intersections(faces, &mut mesh)?;
    mesh.collect_garbage();
    let new_volume = mesh_measure(&mesh).0;
    if !mesh.is_valid() || !mesh.is_closed() || (new_volume - volume).abs() > 1e-3 * volume.abs() {
        return Ok(None);
    }
    let pieces = split_shells(mesh);
    let mut kept = Vec::new();
    for piece in pieces {
        let (volume, area) = mesh_measure(&piece);
        let flat = piece.num_faces() < 4 || volume.abs() <= 0.1 * tolerance * area;
        if !flat {
            let shell = mesh_to_shell(&piece);
            kept.push(shell);
        }
    }
    Ok(Some(kept))
}

fn mesh_measure(mesh: &Mesh) -> (f64, f64) {
    let faces = mesh.live_faces().into_iter();
    measure(&mesh.points, faces.map(|f| mesh.face_vertices(f)))
}

fn mesh_to_shell(mesh: &Mesh) -> Shell {
    let live_vertices = mesh.live_vertices();
    let mut local = vec![0usize; mesh.num_vertices()];
    for (index, &v) in live_vertices.iter().enumerate() {
        local[v] = index;
    }
    let mut faces = Vec::new();
    for f in mesh.live_faces() {
        let [a, b, c] = mesh.face_vertices(f);
        faces.push([local[a], local[b], local[c]]);
    }
    let sources = vec![Vec::new(); faces.len()];
    Shell {
        vertices: live_vertices.iter().map(|&v| mesh.points[v]).collect(),
        faces,
        sources,
    }
}

/// `split_shells` (`MeshRepair.cpp:302-337`) on a compacted remesh result.
fn split_shells(mesh: Mesh) -> Vec<Mesh> {
    let parts = edge_face_components(&mesh);
    if parts.len() <= 1 {
        return vec![mesh];
    }
    let largest = parts
        .iter()
        .enumerate()
        .fold(0usize, |best, (index, part)| {
            if part.len() > parts[best].len() {
                index
            } else {
                best
            }
        });
    let mut points: Vec<[f64; 3]> = Vec::new();
    for v in 0..mesh.num_vertices() {
        points.push(mesh.points[v]);
    }
    let faces: Vec<usize> = mesh.live_faces();
    let mut triangles: Vec<[usize; 3]> = Vec::new();
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    let mut face_part = vec![0usize; mesh.num_faces()];
    for (part_id, part) in parts.iter().enumerate() {
        for &f in part {
            face_part[f] = part_id;
        }
    }
    for f in faces {
        if face_part[f] != largest {
            let t = mesh.face_vertices(f);
            triangles.push(t);
            groups[face_part[f]].push(triangles.len() - 1);
        }
    }
    let mut group_meshes = Vec::new();
    for (part_id, group) in groups.iter().enumerate() {
        if part_id == largest {
            continue;
        }
        let (group_points, group_triangles) = extract_group(&points, &triangles, group);
        group_meshes.push(Mesh::from_points_faces(&group_points, &group_triangles));
    }
    let keep: BTreeSet<usize> = parts[largest].iter().copied().collect();
    let mut largest_mesh = mesh;
    let keep_vertices: BTreeSet<usize> = keep
        .iter()
        .flat_map(|&f| largest_mesh.face_vertices(f))
        .collect();
    let keep_edges: BTreeSet<usize> = keep
        .iter()
        .flat_map(|&f| {
            largest_mesh
                .face_halfedges(f)
                .into_iter()
                .map(|h| h >> 1)
                .collect::<Vec<_>>()
        })
        .collect();
    for f in largest_mesh.live_faces() {
        if !keep.contains(&f) {
            largest_mesh.remove_face_slot(f);
        }
    }
    for h in 0..largest_mesh.num_edges() * 2 {
        if !largest_mesh.is_removed_edge(h) && !keep_edges.contains(&(h >> 1)) {
            largest_mesh.remove_edge(h);
        }
    }
    for v in 0..largest_mesh.num_vertices() {
        if !largest_mesh.is_removed_vertex(v) && !keep_vertices.contains(&v) {
            largest_mesh.remove_vertex(v);
        }
    }
    largest_mesh.collect_garbage();
    let mut out = vec![largest_mesh];
    out.extend(group_meshes);
    out
}

fn edge_face_components(mesh: &Mesh) -> Vec<Vec<usize>> {
    let live = mesh.live_faces();
    let mut parents: Vec<usize> = (0..mesh.num_faces()).collect();
    let mut owner = std::collections::HashMap::new();
    for &f in &live {
        for h in mesh.face_halfedges(f) {
            let slot = h >> 1;
            if let Some(&g) = owner.get(&slot) {
                union(&mut parents, f, g);
            } else {
                owner.insert(slot, f);
            }
        }
    }
    let mut parts = vec![Vec::new(); mesh.num_faces()];
    for f in live {
        parts[find(&mut parents, f)].push(f);
    }
    parts.retain(|p| !p.is_empty());
    parts
}

fn extract_group(
    points: &[[f64; 3]],
    triangles: &[[usize; 3]],
    group: &[usize],
) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
    let mut vertices: Vec<usize> = group
        .iter()
        .flat_map(|&f| triangles[f].iter().copied())
        .collect();
    vertices.sort_unstable();
    vertices.dedup();
    let group_points = vertices.iter().map(|&v| points[v]).collect();
    let group_triangles = group
        .iter()
        .map(|&f| triangles[f].map(|v| vertices.binary_search(&v).expect("used vertex")))
        .collect();
    (group_points, group_triangles)
}

fn find(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

fn union(parents: &mut [usize], a: usize, b: usize) {
    let a = find(parents, a);
    let b = find(parents, b);
    parents[a.max(b)] = a.min(b);
}
