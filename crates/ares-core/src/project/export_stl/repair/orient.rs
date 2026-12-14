//! Winding reorientation for the sliced repair route
//! (`MeshRepair.cpp:499-601` `orient_soup`).
//!
//! A closed soup whose faces run inconsistently is given the one
//! consistent orientation each connected part's area majority already
//! had: a parity assignment over twin edges decides which faces must
//! flip relative to their neighbours, and a per-part area vote decides
//! the global sign. Pinched fans are separated by duplicating
//! vertices (`fan_split` below); soups whose cut edges still share
//! wrongly after splitting keep the refusal instead of the CGAL
//! `orient_polygon_soup` fallback (`MeshRepair.cpp:255-263`). This
//! path is wired only into the sliced routes (see `exact_cleanup_sliced`);
//! every check failure returns the closed-shell refusal unchanged.
//! Returns the `cleaned_faces` provenance unchanged: a flip swaps two
//! corners of one face and the export rotation is cyclic, so every
//! output face still descends from exactly its cleaned-face sources.

use super::{
    Face, OPEN_SHELL, Vertex, cleaned_faces, closed_shell, cross, dot, find, merged_indices, minus,
    outward_convex, self_intersection, union, unsupported,
};

/// Reorient `faces` in place when the cleaned soup is closed, two-use
/// and inconsistently wound; every other shape refuses.
pub(super) fn orient_faces(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    let merged = merged_indices(vertices);
    let (cleaned, mut provenance) = cleaned_faces(faces, &merged)?;
    let Some(mut oriented) = orient_cleaned(vertices, &cleaned) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let components = super::multi::partition(vertices.len(), &oriented);
    if components.len() > 1 {
        let shells: Vec<Vec<Face>> = components
            .iter()
            .map(|component| component.iter().map(|&index| oriented[index]).collect())
            .collect();
        let classification = super::multi::classify_shells(vertices, &shells)?;
        if unmodified(vertices, faces, &oriented, &classification) {
            return Ok(provenance);
        }
        let (classified, kept_provenance) = classified_faces(
            &cleaned,
            &oriented,
            &provenance,
            &components,
            &classification,
        );
        if classified.is_empty() {
            return Err(unsupported(OPEN_SHELL));
        }
        if classified != *faces {
            if closed_shell(faces).is_some() {
                return Err(unsupported(
                    "STL repair cannot weld an already closed indexed shell",
                ));
            }
            *faces = classified;
            provenance = kept_provenance;
        }
        return Ok(provenance);
    } else {
        let Some(used) = closed_shell(&oriented) else {
            return Err(unsupported(OPEN_SHELL));
        };
        let (convex, flat) = outward_convex(vertices, &oriented, used);
        if flat {
            return Err(unsupported(
                "STL repair requires an outward convex shell enclosing volume",
            ));
        }
        if !convex {
            let distinct = self_intersection::proper_intersecting_faces(vertices, &oriented);
            if distinct > 0 && 20 * distinct <= oriented.len() {
                return Err(unsupported(
                    "STL repair requires a self-intersection-free shell",
                ));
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
        for face in &mut oriented {
            face.rotate_right(1);
        }
        *faces = oriented;
    }
    Ok(provenance)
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

/// Rebuild the oriented faces in export order with provenance:
/// components already closed and consistently wound in the cleaned
/// soup come first (`take_closed_shells`, `MeshRepair.cpp:340-366`),
/// repaired components follow in component order, removed components
/// drop out, and a component the classification reverses exports
/// without the closing-halfedge rotation (reversing faces flips the
/// representative halfedge) while kept components rotate as in the
/// single-shell path.
fn classified_faces(
    cleaned: &[Face],
    oriented: &[Face],
    provenance: &[Vec<usize>],
    components: &[Vec<usize>],
    classification: &super::multi::Classification,
) -> (Vec<Face>, Vec<Vec<usize>>) {
    let mut order: Vec<usize> = Vec::with_capacity(components.len());
    for taken in [true, false] {
        for (index, component) in components.iter().enumerate() {
            let cleaned_shell: Vec<Face> = component
                .iter()
                .map(|&face_index| cleaned[face_index])
                .collect();
            if (closed_shell(&cleaned_shell).is_some()) == taken {
                order.push(index);
            }
        }
    }
    let mut faces = Vec::with_capacity(oriented.len());
    let mut kept = Vec::with_capacity(provenance.len());
    for &index in &order {
        if classification.remove[index] {
            continue;
        }
        for &face_index in &components[index] {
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

/// The `orient_soup` core over already cleaned faces: returns the
/// reoriented, fan-split faces, or `None` when the soup has a
/// boundary edge, names no non-zero area vote per part, or a cut
/// edge still shares wrongly after splitting. Parts are the
/// twin-edge-connected groups the upstream assignment seeds
/// (`MeshRepair.cpp:521-550`), so a multi-component soup orients each
/// component by its own vote. Duplicated fan vertices are appended
/// to `vertices`. A later combined orient-then-fill slice calls this
/// before hole filling.
pub(super) fn orient_cleaned(vertices: &mut Vec<Vertex>, faces: &[Face]) -> Option<Vec<Face>> {
    if faces.is_empty() {
        return None;
    }
    let (twin, groups) = twin_corners(faces);
    if groups.iter().any(|group| group.len() == 1) {
        return None;
    }
    let (flip, part_of, vote, conflict) = assign_parity(vertices, faces, &twin)?;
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
/// votes (`MeshRepair.cpp:521-550`); `None` on zero vote. Parity
/// conflicts are recorded per corner (`MeshRepair.cpp:545-546`)
/// instead of failing: the caller decides by shape whether they are
/// cut edges (fan splitting) or a refusal.
fn assign_parity(
    vertices: &[Vertex],
    faces: &[Face],
    twin: &[Option<usize>],
) -> Option<ParityAssignment> {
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
    if vote.iter().any(|value| {
        value.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            && value.partial_cmp(&0.0) != Some(std::cmp::Ordering::Less)
    }) {
        return None;
    }
    Some((
        flip.into_iter().map(|value| value == Some(true)).collect(),
        part_of,
        vote,
        conflict,
    ))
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
