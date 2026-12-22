//! Winding reorientation for the sliced repair route
//! (`MeshRepair.cpp:499-601` `orient_soup`).
//!
//! Twin parity fixes relative winding. An area vote per part then
//! chooses its global sign. Fan splitting duplicates pinched vertices.
//! Invalid cuts refuse instead of the CGAL polygon-soup fallback (MeshRepair.cpp:255-263).
//! Flips preserve face provenance. Shell removal and reordering move
//! the provenance groups with the corresponding faces.

use super::{Face, OPEN_SHELL, Vertex, closed_shell, cross, dot, find, minus, union, unsupported};

/// Reorient an initially closed soup and fill boundaries opened by fan cuts.
pub(super) fn orient_faces(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    soup: &mut super::weld_border::Soup,
    order: &mut super::points::Remainder<'_>,
) -> Result<(), crate::SliceError> {
    let vertex_count = vertices.len();
    let Some(mut oriented) = orient_cleaned(vertices, &soup.faces, false) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let keep = super::degenerate::remove(vertices, &mut oriented, &mut soup.provenance);
    if super::degenerate::remapped(&keep, soup.faces.len()) {
        soup.faces = keep.iter().map(|&index| soup.faces[index]).collect();
    }
    if oriented.is_empty() {
        *faces = Vec::new();
        order.split(vertices.len(), &oriented, &[], &[]);
        return Ok(());
    }
    // MeshRepair.cpp:1059–1066 tests closure after the fan cuts.
    let split = vertices.len() > vertex_count;
    if split && !super::front::edge_closed(&oriented) {
        let rings =
            super::merge_vertices::prepare_split(vertices, &mut oriented, &mut soup.provenance)
                .ok_or_else(|| unsupported(OPEN_SHELL))?;
        soup.provenance = super::planar::fill_rings(
            vertices,
            faces,
            (oriented, &mut soup.provenance),
            rings,
            order,
        )?;
        return Ok(());
    }
    let (components, unit_sizes) = closed_components(vertices.len(), &soup.faces, &oriented, split);
    let reversed;
    // A weld may leave a single inward shell. Resolve it by winding
    // like every shell in resolve_shells (MeshRepair.cpp:952-971).
    if components.len() > 1 || soup.welded_vertices > 0 {
        let shells: Vec<Vec<Face>> = components
            .iter()
            .map(|component| component.iter().map(|&index| oriented[index]).collect())
            .collect();
        let classification = super::multi::classify_shells(vertices, &shells)?;
        if soup.welded_vertices == 0 && unmodified(vertices, faces, &oriented, &classification) {
            return Ok(());
        }
        let (classified, kept_provenance) =
            classified_faces(&oriented, &soup.provenance, &components, &classification);
        if classified.is_empty() {
            return Err(unsupported(OPEN_SHELL));
        }
        if classified != *faces {
            if closed_shell(faces).is_some() {
                return Err(unsupported(
                    "STL repair cannot weld an already closed indexed shell",
                ));
            }
            order.split(vertices.len(), &oriented, &components, &unit_sizes);
            *faces = classified;
            soup.provenance = kept_provenance;
        }
        return Ok(());
    } else {
        // A single shell takes the same classification as every
        // multi-component shell (`MeshRepair.cpp:946-971`).
        let classification =
            super::multi::classify_shells(vertices, std::slice::from_ref(&oriented))?;
        if classification.remove[0] {
            return Err(unsupported(OPEN_SHELL));
        }
        reversed = classification.reverse[0];
        if reversed {
            for face in &mut oriented {
                face.swap(1, 2);
            }
        }
    }
    if oriented != *faces {
        if closed_shell(faces).is_some() {
            return Err(unsupported(
                "STL repair cannot weld an already closed indexed shell",
            ));
        }
        // CGAL's add_face records the closing halfedge; mirror the
        // existing weld path's rotation so exported order matches.
        if !reversed {
            for face in &mut oriented {
                face.rotate_right(1);
            }
        }
        *faces = oriented;
    }
    Ok(())
}

/// The unmodified-volume case (spec): orientation flipped nothing,
/// the classification removes and reverses nothing, and every
/// component is already closed and consistent over the original
/// indices, so the input faces stand exactly as loaded.
fn unmodified(
    vertices: &[Vertex],
    faces: &[Face],
    oriented: &[Face],
    classification: &super::multi::Classification,
) -> bool {
    oriented == faces
        && !classification.remove.iter().any(|&remove| remove)
        && !classification.reverse.iter().any(|&reverse| reverse)
        && all_taken_closed(vertices.len(), faces)
}

/// Every vertex-connected part of the original indexed faces is
/// closed, consistently wound, and unpinched (the
/// `take_closed_shells` part criteria, `MeshRepair.cpp:340-366`).
fn all_taken_closed(vertex_count: usize, faces: &[Face]) -> bool {
    !faces.is_empty()
        && super::multi::partition(vertex_count, faces)
            .iter()
            .all(|component| {
                let shell: Vec<Face> = component.iter().map(|&index| faces[index]).collect();
                closed_shell(&shell).is_some()
            })
}

/// Closed parts form separate repair units (MeshRepair.cpp:974–1017).
/// Take intact parts first, then split each repaired unit in its own slots.
fn closed_components(
    vertex_count: usize,
    cleaned: &[Face],
    oriented: &[Face],
    split: bool,
) -> (Vec<Vec<usize>>, Vec<usize>) {
    let mut units = super::multi::partition(vertex_count, cleaned);
    if units.len() > 1 {
        units.sort_by_cached_key(|unit| {
            let shell: Vec<_> = unit.iter().map(|&i| cleaned[i]).collect();
            closed_shell(&shell).is_none()
        });
    }
    if !split {
        let sizes = vec![1; units.len()];
        return (units, sizes);
    }
    let shells = super::multi::partition(vertex_count, oriented);
    super::planar::compact_units(units, shells)
}

/// Keep source groups aligned with the classified faces through reversal and removal.
fn classified_faces(
    oriented: &[Face],
    provenance: &[Vec<usize>],
    components: &[Vec<usize>],
    classification: &super::multi::Classification,
) -> (Vec<Face>, Vec<Vec<usize>>) {
    let mut faces = Vec::with_capacity(oriented.len());
    let mut kept = Vec::with_capacity(provenance.len());
    for (index, component) in components.iter().enumerate() {
        if classification.remove[index] {
            continue;
        }
        for &face_index in component {
            let mut face = oriented[face_index];
            if classification.reverse[index] {
                face.swap(1, 2);
            } else {
                face.rotate_right(1);
            }
            faces.push(face);
            kept.push(provenance[face_index].clone());
        }
    }
    (faces, kept)
}

/// Orient each twin-connected part by its own vote. The open flag selects
/// the input topology, before splitting any fans.
pub(super) fn orient_cleaned(
    vertices: &mut Vec<Vertex>,
    faces: &[Face],
    open: bool,
) -> Option<Vec<Face>> {
    if faces.is_empty() {
        return None;
    }
    let (twin, groups) = twin_corners(faces);
    if groups.iter().any(|group| group.len() == 1) != open {
        return None;
    }
    let (flip, part_of, vote, conflict) = assign_parity(vertices, faces, &twin);
    let mut oriented = faces.to_vec();
    for (index, face) in oriented.iter_mut().enumerate() {
        if flip[index] != (vote[part_of[index]] < 0.0) {
            face.swap(1, 2);
        }
    }
    fan_split(vertices, &oriented, &twin, &groups, &conflict)
}

/// Fan splitting (`MeshRepair.cpp:560-600`): corners keep their
/// post-flip vertex; fans joined across non-conflict twins share one
/// vertex index, and later fans touching an already-used vertex
/// receive an appended copy. Cut groups (edges used more than twice,
/// plus conflicted twin pairs) are validated on the copied endpoints;
/// a wrongly still-shared cut edge refuses.
fn fan_split(
    vertices: &mut Vec<Vertex>,
    oriented: &[Face],
    twin: &[Option<usize>],
    groups: &EdgeGroups,
    conflict: &[bool],
) -> Option<Vec<Face>> {
    let corner_of = |f: usize, v: usize| {
        3 * f
            + if oriented[f][0] == v {
                0
            } else if oriented[f][1] == v {
                1
            } else {
                2
            }
    };
    let mut fans: Vec<usize> = (0..3 * oriented.len()).collect();
    for group in groups {
        for &(a, b, corner) in group {
            let Some(n) = twin[corner] else { continue };
            if corner < n && !conflict[corner] {
                let (f, g) = (corner / 3, n / 3);
                union(&mut fans, corner_of(f, a), corner_of(g, a));
                union(&mut fans, corner_of(f, b), corner_of(g, b));
            }
        }
    }
    let mut used = vec![false; vertices.len()];
    let mut fan_vertex: Vec<Option<usize>> = vec![None; 3 * oriented.len()];
    let mut split = oriented.to_vec();
    for c in 0..3 * oriented.len() {
        let root = find(&mut fans, c);
        if fan_vertex[root].is_none() {
            let v = oriented[c / 3][c % 3];
            let copy = if used[v] {
                vertices.push(vertices[v]);
                vertices.len() - 1
            } else {
                used[v] = true;
                v
            };
            fan_vertex[root] = Some(copy);
        }
        split[c / 3][c % 3] = fan_vertex[root].expect("fan vertex just assigned");
    }
    let mut cuts: Vec<&Vec<EdgeUse>> = groups.iter().filter(|group| group.len() > 2).collect();
    for group in groups {
        if group.len() == 2 && conflict[group[0].2] {
            cuts.push(group);
        }
    }
    for group in cuts {
        let mut copies: Vec<(usize, usize, bool)> = Vec::with_capacity(group.len());
        for &(a, b, corner) in group {
            let f = corner / 3;
            let ka = corner_of(f, a) % 3;
            let kb = corner_of(f, b) % 3;
            let (x, y) = (split[f][ka], split[f][kb]);
            copies.push((x.min(y), x.max(y), (ka + 1) % 3 == kb));
        }
        copies.sort_unstable();
        for k in 0..copies.len().saturating_sub(1) {
            if copies[k].0 == copies[k + 1].0
                && copies[k].1 == copies[k + 1].1
                && (copies[k].2 == copies[k + 1].2
                    || (k + 2 < copies.len()
                        && copies[k + 2].0 == copies[k].0
                        && copies[k + 2].1 == copies[k].1))
            {
                return None;
            }
        }
    }
    Some(split)
}

/// Sorted edge uses (`MeshRepair.cpp:172-184`) grouped by undirected
/// edge, with twins paired only for edges used exactly twice
/// (`MeshRepair.cpp:505-514`); other edges keep `None` twins and are
/// recorded in the groups (boundary or cut edges).
type EdgeUse = (usize, usize, usize);

type EdgeGroups = Vec<Vec<EdgeUse>>;

fn twin_corners(faces: &[Face]) -> (Vec<Option<usize>>, EdgeGroups) {
    let mut uses: Vec<(usize, usize, usize)> = Vec::with_capacity(3 * faces.len());
    for (index, face) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (face[k], face[(k + 1) % 3]);
            uses.push((a.min(b), a.max(b), 3 * index + k));
        }
    }
    uses.sort_unstable();
    let mut twin = vec![None; 3 * faces.len()];
    let mut groups = Vec::new();
    let mut start = 0;
    while start < uses.len() {
        let mut end = start + 1;
        while end < uses.len() && uses[end].0 == uses[start].0 && uses[end].1 == uses[start].1 {
            end += 1;
        }
        if end - start == 2 {
            twin[uses[start].2] = Some(uses[start + 1].2);
            twin[uses[start + 1].2] = Some(uses[start].2);
        }
        groups.push(uses[start..end].to_vec());
        start = end;
    }
    (twin, groups)
}

/// (flip parity, part index, signed area vote, conflicted corner) per face.
type ParityAssignment = (Vec<bool>, Vec<usize>, Vec<f64>, Vec<bool>);

/// Seed-ordered stack assignment of flip parities with per-part area
/// votes (`MeshRepair.cpp:521-550`). A tie keeps the seed sign. Parity
/// conflicts are recorded per corner (`MeshRepair.cpp:545-546`)
/// instead of failing: the caller decides by shape whether they are
/// cut edges (fan splitting) or a refusal.
fn assign_parity(vertices: &[Vertex], faces: &[Face], twin: &[Option<usize>]) -> ParityAssignment {
    let mut conflict = vec![false; 3 * faces.len()];
    let mut flip: Vec<Option<bool>> = vec![None; faces.len()];
    let mut part_of = vec![0; faces.len()];
    let mut vote: Vec<f64> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for seed in 0..faces.len() {
        if flip[seed].is_some() {
            continue;
        }
        let part = vote.len();
        vote.push(0.0);
        flip[seed] = Some(false);
        stack.push(seed);
        while let Some(f) = stack.pop() {
            part_of[f] = part;
            let area = face_area(vertices, faces[f]);
            vote[part] += if flip[f] == Some(true) { -area } else { area };
            for k in 0..3 {
                visit_neighbour(faces, twin, (&mut flip, &mut stack, &mut conflict), f, k);
            }
        }
    }
    (
        flip.into_iter().map(|value| value == Some(true)).collect(),
        part_of,
        vote,
        conflict,
    )
}

/// One DFS step across corner `k` of face `f` (`MeshRepair.cpp:534-549`):
/// assigns the required parity to the twin face, or marks both corners
/// a conflict when the assigned parities disagree.
fn visit_neighbour(
    faces: &[Face],
    twin: &[Option<usize>],
    flip_stack: (&mut [Option<bool>], &mut Vec<usize>, &mut [bool]),
    f: usize,
    k: usize,
) {
    let (flip, stack, conflict) = flip_stack;
    let Some(n) = twin[3 * f + k] else { return };
    let g = n / 3;
    let want = (flip[f] == Some(true)) ^ (faces[f][k] == faces[g][n % 3]);
    match flip[g] {
        None => {
            flip[g] = Some(want);
            stack.push(g);
        }
        Some(assigned) if assigned == want => {}
        Some(_) => {
            conflict[3 * f + k] = true;
            conflict[n] = true;
        }
    }
}

fn face_area(vertices: &[Vertex], face: Face) -> f64 {
    let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
    let normal = cross(minus(b, a), minus(c, a));
    dot(normal, normal).sqrt() * 0.5
}
