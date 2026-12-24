//! `PMP::refine` with `Refine_Polyhedron_3`
//! (`refine.h:81-105`, `internal/refine_impl.h:64-367`).

use std::collections::{HashMap, HashSet};

use super::geom;
use super::mesh::Mesh;

pub(super) fn refine(mesh: &mut Mesh, faces: &[usize]) -> Vec<usize> {
    let interior_map: HashSet<usize> = faces.iter().copied().collect();
    let mut border_edges = HashSet::new();
    for &f in faces {
        for h in mesh.around_face(mesh.halfedge(f)) {
            let opp = h ^ 1;
            if !interior_map.contains(&mesh.face(opp)) {
                border_edges.insert(h);
            }
        }
    }
    let accept_internal_facets = contain_internal_facets(mesh, faces, &interior_map);
    let mut scale_attribute: HashMap<usize, f64> = HashMap::new();
    calculate_scale_attribute(
        mesh,
        faces,
        &interior_map,
        &mut scale_attribute,
        accept_internal_facets,
    );
    let mut all_faces = faces.to_vec();
    let mut new_vertices = Vec::new();
    for _ in 0..10 {
        let mut new_faces = Vec::new();
        let subdivided = subdivide(
            mesh,
            &all_faces,
            &border_edges,
            &mut scale_attribute,
            (&mut new_vertices, &mut new_faces),
        );
        if !subdivided {
            break;
        }
        let relaxed = relax(mesh, faces, &new_faces, &border_edges);
        if !relaxed {
            break;
        }
        all_faces.extend(new_faces);
    }
    new_vertices
}

fn contain_internal_facets(mesh: &Mesh, faces: &[usize], interior: &HashSet<usize>) -> bool {
    for &fd in faces {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            if all_incident_interior(mesh, h, interior) {
                return true;
            }
        }
    }
    false
}

fn all_incident_interior(mesh: &Mesh, h: usize, interior: &HashSet<usize>) -> bool {
    let f = mesh.face(h);
    if !interior.contains(&f) {
        return false;
    }
    mesh.around_target(h)
        .into_iter()
        .all(|hv| interior.contains(&mesh.face(hv ^ 1)))
}

fn average_length(
    mesh: &Mesh,
    v: usize,
    interior: &HashSet<usize>,
    accept_internal_facets: bool,
) -> f64 {
    let vp = mesh.points[v];
    let mut deg = 0usize;
    let mut sum = 0.0;
    for h in mesh.around_vertex(v) {
        let f = mesh.face(h);
        let f_op = mesh.face(h ^ 1);
        if !accept_internal_facets && interior.contains(&f) && interior.contains(&f_op) {
            continue;
        }
        let vq = mesh.points[mesh.target(h ^ 1)];
        sum += geom::squared_distance(vp, vq).sqrt();
        deg += 1;
    }
    let _ = deg;
    if deg == 0 {
        return f64::NAN;
    }
    sum / deg as f64
}

fn calculate_scale_attribute(
    mesh: &Mesh,
    faces: &[usize],
    interior: &HashSet<usize>,
    scale: &mut HashMap<usize, f64>,
    accept_internal_facets: bool,
) {
    for &fd in faces {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            let v = mesh.target(h);
            if scale.contains_key(&v) {
                continue;
            }
            let value = average_length(mesh, v, interior, accept_internal_facets);
            scale.insert(v, value);
        }
    }
}

fn collinear(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> bool {
    geom::collinear(a, b, c)
}

fn should_flip(mesh: &Mesh, h: usize) -> bool {
    let p0 = mesh.points[mesh.target(h)];
    let p1 = mesh.points[mesh.target(mesh.next(h))];
    let p2 = mesh.points[mesh.source(h)];
    let p3 = mesh.points[mesh.target(mesh.next(h ^ 1))];
    geom::approximate_angle(p0, p1, p2) + geom::approximate_angle(p2, p3, p0) > 180.0
}

fn flippable(mesh: &Mesh, h: usize) -> bool {
    let v_tip_0 = mesh.target(mesh.next(h));
    let v_tip_1 = mesh.target(mesh.next(h ^ 1));
    for hh in mesh.around_target(mesh.next(h)) {
        if mesh.target(hh ^ 1) == v_tip_1 {
            return false;
        }
    }
    let a = mesh.points[v_tip_0];
    let b = mesh.points[v_tip_1];
    if collinear(a, b, mesh.points[mesh.target(h)])
        || collinear(a, b, mesh.points[mesh.target(h ^ 1)])
    {
        return false;
    }
    true
}

fn relax_edge(mesh: &mut Mesh, h: usize) -> bool {
    if mesh.is_border(h) || mesh.is_border(h ^ 1) {
        return false;
    }
    if should_flip(mesh, h) && flippable(mesh, h) {
        mesh.flip_edge(h);
        return true;
    }
    false
}

fn subdivide(
    mesh: &mut Mesh,
    faces: &[usize],
    border_edges: &HashSet<usize>,
    scale_attribute: &mut HashMap<usize, f64>,
    (vertex_out, new_faces): (&mut Vec<usize>, &mut Vec<usize>),
) -> bool {
    let alpha = 2.0f64.sqrt();
    for &fd in faces {
        let h0 = mesh.halfedge(fd);
        let vi = mesh.target(h0);
        let vj = mesh.target(mesh.next(h0));
        let vk = mesh.target(mesh.prev(h0));
        let pi = mesh.points[vi];
        let pj = mesh.points[vj];
        let pk = mesh.points[vk];
        let c = [
            (pi[0] + pj[0] + pk[0]) / 3.0,
            (pi[1] + pj[1] + pk[1]) / 3.0,
            (pi[2] + pj[2] + pk[2]) / 3.0,
        ];
        let sac = (scale_attribute[&vi] + scale_attribute[&vj] + scale_attribute[&vk]) / 3.0;
        let dvi = geom::squared_distance(c, pi).sqrt();
        let dvj = geom::squared_distance(c, pj).sqrt();
        let dvk = geom::squared_distance(c, pk).sqrt();
        if alpha * dvi > sac
            && alpha * dvj > sac
            && alpha * dvk > sac
            && alpha * dvi > scale_attribute[&vi]
            && alpha * dvj > scale_attribute[&vj]
            && alpha * dvk > scale_attribute[&vk]
        {
            let h = mesh.add_center_vertex(h0);
            let vnew = mesh.target(h);
            mesh.points[vnew] = c;
            scale_attribute.insert(vnew, sac);
            vertex_out.push(vnew);
            let h1 = mesh.face(mesh.next(h) ^ 1);
            let h2 = mesh.face(h ^ 1);
            new_faces.push(h1);
            new_faces.push(h2);
            let e_ij = mesh.prev(h);
            let e_ik = mesh.next(h ^ 1);
            let e_jk = mesh.prev(mesh.next(h) ^ 1);
            if !border_edges.contains(&e_ij) {
                relax_edge(mesh, e_ij);
            }
            if !border_edges.contains(&e_ik) {
                relax_edge(mesh, e_ik);
            }
            if !border_edges.contains(&e_jk) {
                relax_edge(mesh, e_jk);
            }
        }
    }
    !new_faces.is_empty()
}

fn relax(
    mesh: &mut Mesh,
    faces: &[usize],
    new_faces: &[usize],
    border_edges: &HashSet<usize>,
) -> bool {
    let mut interior_edges = Vec::new();
    let mut included = HashSet::new();
    collect_interior_edges(
        mesh,
        faces,
        border_edges,
        &mut interior_edges,
        &mut included,
    );
    collect_interior_edges(
        mesh,
        new_faces,
        border_edges,
        &mut interior_edges,
        &mut included,
    );
    let mut flips = 0;
    for h in interior_edges {
        if relax_edge(mesh, h) {
            flips += 1;
        }
    }
    flips > 0
}

fn collect_interior_edges(
    mesh: &Mesh,
    faces: &[usize],
    border_edges: &HashSet<usize>,
    interior_edges: &mut Vec<usize>,
    included: &mut HashSet<usize>,
) {
    for &fd in faces {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            if border_edges.contains(&h) {
                continue;
            }
            let oh = h ^ 1;
            let h_rep = if h < oh { h } else { oh };
            if included.insert(h_rep) {
                interior_edges.push(h_rep);
            }
        }
    }
}
