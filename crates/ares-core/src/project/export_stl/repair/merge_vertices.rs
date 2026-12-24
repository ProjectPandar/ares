//! Boundary reconstruction between `orient_soup` and `fill_holes`
//! (`MeshRepair.cpp:1046–1065`, CGAL `merge_border_vertices.h`).

use super::remesh::mesh::Mesh;

/// Rejoin vertices the orientation split, so each gap is one loop (`:1064`).
pub(super) fn rejoin(mesh: &mut Mesh) {
    for cycle in mesh.boundary_cycles() {
        let targets: Vec<_> = cycle.iter().map(|&h| mesh.target(h)).collect();
        for group in candidates(&mesh.points, &targets) {
            merge(mesh, group.into_iter().map(|i| cycle[i]).collect());
        }
    }
}

/// `merge_vertices_in_range` (`:219-259`): skip one vertex, a null edge or a
/// pair with a common neighbour.
fn merge(mesh: &mut Mesh, group: Vec<usize>) {
    let first = group[0];
    let kept = mesh.target(first);
    let mut removed = Vec::new();
    for h in group {
        let vertex = mesh.target(h);
        if vertex == kept
            || mesh.has_edge(vertex, kept)
            || mesh
                .around_target(first)
                .into_iter()
                .any(|h| mesh.has_edge(vertex, mesh.source(h)))
        {
            continue;
        }
        for h in mesh.around_target(h) {
            mesh.set_target(h, kept);
        }
        let (left, right) = (mesh.next(first), mesh.next(h));
        mesh.set_next(first, right);
        mesh.set_next(h, left);
        removed.push(vertex);
    }
    for vertex in removed {
        mesh.remove_vertex(vertex);
    }
}

/// Group by point in lexicographic order, keeping the positions within
/// each group in boundary order (`Less_on_point_of_target`).
fn candidates(vertices: &[[f64; 3]], ring: &[usize]) -> Vec<Vec<usize>> {
    let point = |i: usize| vertices[ring[i]];
    let mut order: Vec<_> = (0..ring.len()).collect();
    order.sort_by(|&a, &b| {
        point(a)
            .partial_cmp(&point(b))
            .expect("finite mesh coordinates")
    });
    let mut groups: Vec<_> = order
        .chunk_by(|&a, &b| point(a) == point(b))
        .filter(|group| group.len() > 1)
        .map(<[usize]>::to_vec)
        .collect();
    while let Some(drop) = conflicting_group(&groups) {
        groups.remove(drop);
    }
    groups
}

/// `sanitize_candidates` restarts after dropping the larger span. Its
/// second-group scan starts at the interval index plus one (CGAL 6.2).
fn conflicting_group(groups: &[Vec<usize>]) -> Option<usize> {
    let span = |group: &[usize]| group[group.len() - 1] - group[0];
    for (first, group) in groups
        .iter()
        .enumerate()
        .take(groups.len().saturating_sub(1))
    {
        for (i, interval) in group.windows(2).enumerate() {
            let conflict = groups
                .iter()
                .enumerate()
                .skip(i + 1)
                .find(|(_, other)| other.windows(2).any(|pair| crosses(interval, pair)));
            let Some((second, other)) = conflict else {
                continue;
            };
            return Some(if span(group) > span(other) {
                first
            } else {
                second
            });
        }
    }
    None
}

fn crosses(a: &[usize], b: &[usize]) -> bool {
    (a[0] < b[0] && b[0] < a[1] && a[1] < b[1]) || (b[0] < a[0] && a[0] < b[1] && b[1] < a[1])
}
