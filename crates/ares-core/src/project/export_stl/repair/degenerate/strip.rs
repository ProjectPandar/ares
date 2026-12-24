//! The last loop of `remove_degenerate_faces` (`repair_degeneracies.h:2230-2820`):
//! flip the longest edge of a lone face, collapse a connected strip.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::super::self_intersection::exact_distance::exact_compare_distance;
use super::{Mesh, NULL};

fn point_cmp(a: [f64; 3], b: [f64; 3]) -> Ordering {
    for k in 0..3 {
        match a[k].partial_cmp(&b[k]).unwrap_or(Ordering::Equal) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    Ordering::Equal
}

fn sorted_points(points: &mut [[f64; 3]]) {
    points.sort_by(|a, b| point_cmp(*a, *b));
}

pub(super) fn process(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>) {
    while let Some(&fd) = degenerate.iter().next() {
        let anchor = mesh.face_anchor(fd);
        let connected = mesh.around_face(anchor).into_iter().any(|h| {
            let adjacent = mesh.face(h ^ 1);
            adjacent != NULL && degenerate.contains(&adjacent)
        });
        if connected {
            collapse_component(mesh, degenerate, fd);
        } else {
            degenerate.remove(&fd);
            flip_or_remove(mesh, fd);
        }
    }
}

fn flip_or_remove(mesh: &mut Mesh, fd: usize) {
    let h = mesh.face_anchor(fd);
    let p1 = mesh.point(mesh.target(h));
    let p2 = mesh.point(mesh.target(mesh.next(h)));
    let p3 = mesh.point(mesh.source(h));
    let edge_to_flip = if exact_compare_distance(p1, p2, p3) >= 0 {
        if exact_compare_distance(p2, p1, p3) >= 0 {
            mesh.next(h)
        } else {
            mesh.prev(h)
        }
    } else if exact_compare_distance(p3, p1, p2) >= 0 {
        h
    } else {
        mesh.prev(h)
    };
    let oh = edge_to_flip ^ 1;
    if mesh.face(oh) == NULL {
        mesh.remove_face(edge_to_flip);
        return;
    }
    let u = mesh.target(mesh.next(edge_to_flip));
    let v = mesh.target(mesh.next(oh));
    if !mesh.has_edge(u, v) {
        mesh.flip_edge(edge_to_flip);
    }
}

fn drop_component(degenerate: &mut BTreeSet<usize>, cc_faces: &BTreeSet<usize>) {
    for &face in cc_faces {
        degenerate.remove(&face);
    }
}

fn visit_face(
    mesh: &Mesh,
    degenerate: &BTreeSet<usize>,
    top: usize,
    cc_faces: &mut BTreeSet<usize>,
    queue: &mut Vec<usize>,
) -> (Vec<usize>, Vec<usize>) {
    let mut boundary = Vec::new();
    let mut inside = Vec::new();
    let anchor = mesh.face_anchor(top);
    for hd in mesh.around_face(anchor) {
        let adjacent = mesh.face(hd ^ 1);
        if adjacent == NULL || !degenerate.contains(&adjacent) {
            boundary.push(hd);
            continue;
        }
        if cc_faces.insert(adjacent) {
            queue.push(adjacent);
        }
        if hd < (hd ^ 1) {
            inside.push(hd);
        }
    }
    (boundary, inside)
}

fn collapse_component(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>, start: usize) {
    let mut cc_faces = BTreeSet::new();
    let mut queue = vec![start];
    cc_faces.insert(start);
    let mut boundary_hedges = Vec::new();
    let mut inside_hedges = Vec::new();
    while let Some(top) = queue.pop() {
        let (boundary, inside) = visit_face(mesh, degenerate, top, &mut cc_faces, &mut queue);
        boundary_hedges.extend(boundary);
        inside_hedges.extend(inside);
    }
    let mut boundary_vertices = BTreeSet::new();
    for &hd in &boundary_hedges {
        boundary_vertices.insert(mesh.target(hd));
    }
    let mut inside_vertices = BTreeSet::new();
    for &hd in &inside_hedges {
        let target = mesh.target(hd);
        let source = mesh.source(hd);
        if !boundary_vertices.contains(&target) {
            inside_vertices.insert(target);
        }
        if !boundary_vertices.contains(&source) {
            inside_vertices.insert(source);
        }
    }
    let left = boundary_vertices.len() + inside_vertices.len();
    let right = (cc_faces.len() + boundary_hedges.len()) / 2;
    if left != right + 1 {
        drop_component(degenerate, &cc_faces);
        return;
    }
    let mut ref_first = *boundary_vertices.iter().next().unwrap();
    let mut ref_second = ref_first;
    let mut first_point = mesh.point(ref_first);
    let mut second_point = first_point;
    for &vertex in &boundary_vertices {
        let point = mesh.point(vertex);
        if point_cmp(point, first_point) == Ordering::Less {
            ref_first = vertex;
            first_point = point;
        }
        if point_cmp(point, second_point) != Ordering::Less {
            ref_second = vertex;
            second_point = point;
        }
    }
    let mut sorted: Vec<[f64; 3]> = boundary_vertices
        .iter()
        .map(|&vertex| mesh.point(vertex))
        .collect();
    sorted_points(&mut sorted);
    sorted.dedup();
    let xtrm1 = sorted[0];
    let xtrm2 = *sorted.last().unwrap();

    let mut side_one = Vec::new();
    for &hd in &boundary_hedges {
        if mesh.point(mesh.source(hd)) == xtrm1 {
            side_one.push(hd);
            break;
        }
    }
    if side_one.is_empty() {
        drop_component(degenerate, &cc_faces);
        return;
    }
    let mut non_monotone = false;
    while mesh.point(mesh.target(*side_one.last().unwrap())) != xtrm2 {
        let previous = mesh.target(*side_one.last().unwrap());
        let next = boundary_hedges
            .iter()
            .copied()
            .find(|&hd| mesh.source(hd) == previous);
        let Some(hd) = next else {
            non_monotone = true;
            break;
        };
        if point_cmp(mesh.point(mesh.target(hd)), mesh.point(previous)) == Ordering::Less {
            non_monotone = true;
        }
        side_one.push(hd);
        if non_monotone {
            break;
        }
    }
    if non_monotone {
        drop_component(degenerate, &cc_faces);
        return;
    }
    let mut side_two = Vec::new();
    let second_start = mesh.target(*side_one.last().unwrap());
    for &hd in &boundary_hedges {
        if mesh.source(hd) == second_start {
            side_two.push(hd);
            break;
        }
    }
    if side_two.is_empty() {
        drop_component(degenerate, &cc_faces);
        return;
    }
    let first_end = mesh.source(*side_one.first().unwrap());
    while mesh.target(*side_two.last().unwrap()) != first_end {
        let previous = mesh.target(*side_two.last().unwrap());
        let next = boundary_hedges
            .iter()
            .copied()
            .find(|&hd| mesh.source(hd) == previous);
        let Some(hd) = next else {
            non_monotone = true;
            break;
        };
        if point_cmp(mesh.point(previous), mesh.point(mesh.target(hd))) == Ordering::Less {
            non_monotone = true;
        }
        side_two.push(hd);
        if non_monotone {
            break;
        }
    }
    if non_monotone {
        drop_component(degenerate, &cc_faces);
        return;
    }
    side_two.reverse();
    for h in &mut side_two {
        *h ^= 1;
    }
    for side in [&side_one, &side_two] {
        let mut points: Vec<[f64; 3]> = vec![mesh.point(mesh.source(side[0]))];
        for &h in side {
            points.push(mesh.point(mesh.target(h)));
        }
        sorted_points(&mut points);
        for (i, &h) in side.iter().enumerate().take(side.len().saturating_sub(1)) {
            mesh.set_point(mesh.target(h), points[i + 1]);
        }
    }
    let mut non_collapsible = false;
    let mut side_one_it = 0;
    let mut side_two_it = 0;
    for &point in sorted.iter().skip(1).take(sorted.len().saturating_sub(2)) {
        let target_one = mesh.point(mesh.target(side_one[side_one_it])) == point;
        let target_two = mesh.point(mesh.target(side_two[side_two_it])) == point;
        if target_one && target_two {
            let v = mesh.target(side_two[side_two_it]);
            non_collapsible = mesh
                .around_target_from(side_one[side_one_it])
                .into_iter()
                .any(|h| mesh.source(h) == v);
        } else {
            let v1 = if target_one {
                mesh.target(side_one[side_one_it])
            } else {
                mesh.target(side_two[side_two_it])
            };
            let v2 = if target_two {
                let next = mesh.next(side_one[side_one_it] ^ 1);
                mesh.target(next)
            } else {
                let next = mesh.next(side_two[side_two_it]);
                mesh.target(next)
            };
            non_collapsible = mesh
                .around_target_vertex(v1)
                .into_iter()
                .any(|h| mesh.source(h) == v2);
        }
        if non_collapsible {
            break;
        }
        if target_one {
            side_one_it += 1;
        }
        if target_two {
            side_two_it += 1;
        }
    }
    if non_collapsible {
        drop_component(degenerate, &cc_faces);
        return;
    }

    for &h in &boundary_hedges {
        mesh.set_face(h, NULL);
        let target = mesh.target(h);
        mesh.set_vertex_halfedge_for(target, h);
    }
    for &h in &boundary_hedges {
        let mut candidate = mesh.next(h);
        while mesh.face(candidate) != NULL {
            candidate = mesh.next(candidate ^ 1);
        }
        mesh.set_next(h, candidate);
    }
    for &face in &cc_faces {
        degenerate.remove(&face);
        mesh.remove_face_low(face);
    }
    for &h in &inside_hedges {
        mesh.remove_edge(h);
    }
    for &vertex in &inside_vertices {
        mesh.remove_vertex(vertex);
    }

    let mut hi = 0;
    for &point in sorted.iter().skip(1) {
        let h = side_one[hi];
        if point != mesh.point(mesh.target(h)) {
            let h1 = mesh.next(h ^ 1);
            let split = mesh.split_edge(h);
            let new_vertex = mesh.target(split);
            mesh.set_point(new_vertex, point);
            if mesh.source(h1) == ref_first {
                let prev = mesh.prev(mesh.prev(h));
                mesh.set_vertex_halfedge_for(ref_first, prev);
            }
            if mesh.face(h1) != NULL {
                mesh.split_face(h1, h ^ 1);
            }
        } else {
            hi += 1;
        }
    }
    hi = 0;
    for &point in sorted.iter().skip(1) {
        let h = side_two[hi];
        if point != mesh.point(mesh.target(h)) {
            let split = mesh.split_edge(h);
            let new_vertex = mesh.target(split);
            mesh.set_point(new_vertex, point);
            if mesh.source(split) == ref_first {
                mesh.set_vertex_halfedge_for(ref_first, split ^ 1);
            }
            if mesh.face(split) != NULL {
                let next = mesh.next(h);
                mesh.split_face(split, next);
            }
        } else {
            hi += 1;
        }
    }

    let mut h_side2 = mesh.halfedge_of_vertex(ref_first);
    let mut h_side1 = mesh.next(h_side2);
    loop {
        let vertex_to_remove = mesh.target(h_side1);
        if vertex_to_remove != ref_second {
            let replacement = mesh.source(h_side2);
            for hd in mesh.around_target_from(h_side1) {
                mesh.set_target(hd, replacement);
            }
        }
        let h_side2_next = mesh.prev(h_side2);
        let opposite_h_side1 = h_side1 ^ 1;
        let the_face = mesh.face(opposite_h_side1);
        mesh.set_face(h_side2, the_face);
        if the_face != NULL {
            mesh.set_face_anchor(the_face, h_side2);
        }
        let next_opposite = mesh.next(opposite_h_side1);
        mesh.set_next(h_side2, next_opposite);
        let prev_opposite = mesh.prev(opposite_h_side1);
        mesh.set_next(prev_opposite, h_side2);
        let edge_halfedge = h_side1;
        h_side1 = mesh.next(h_side1);
        mesh.remove_edge(edge_halfedge);
        if vertex_to_remove == ref_second {
            mesh.set_vertex_halfedge_for(vertex_to_remove, h_side2 ^ 1);
            break;
        }
        mesh.remove_vertex(vertex_to_remove);
        h_side2 = h_side2_next;
    }
}
