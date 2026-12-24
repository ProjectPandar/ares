//! `duplicate_non_manifold_vertices` (`manifoldness.h:160-457`).

use std::collections::BTreeMap;

use super::mesh::{Mesh, NULL};

#[derive(Default)]
struct Collector {
    collections: BTreeMap<usize, Vec<usize>>,
}

impl Collector {
    fn has_old_vertex(&self, v: usize) -> bool {
        self.collections.contains_key(&v)
    }
    fn tag_old_vertex(&mut self, v: usize) {
        self.collections.entry(v).or_default();
    }
    fn collect_vertices(&mut self, old: usize, new: usize) {
        let list = self.collections.entry(old).or_default();
        if list.is_empty() {
            list.push(old);
        }
        list.push(new);
    }
}

fn non_manifold_vertices(mesh: &Mesh) -> Vec<usize> {
    let mut known: Vec<bool> = vec![false; mesh.num_vertices()];
    let mut visited_vertex: Vec<usize> = vec![NULL; mesh.num_vertices()];
    let mut visited_halfedge: Vec<bool> = vec![false; mesh.num_edges() * 2];
    let mut out = Vec::new();
    for h in 0..mesh.num_edges() * 2 {
        if mesh.is_removed_edge(h) || visited_halfedge[h] {
            continue;
        }
        visited_halfedge[h] = true;
        let mut is_non_manifold = false;
        let v = mesh.target(h);
        if visited_vertex[v] != NULL {
            is_non_manifold = true;
            if !known[v] {
                out.push(visited_vertex[v]);
            }
        } else {
            visited_vertex[v] = h;
        }
        let mut ih = h;
        let done = ih;
        let mut border_counter = 0;
        loop {
            visited_halfedge[ih] = true;
            if mesh.is_border(ih) {
                border_counter += 1;
            }
            ih = mesh.prev(ih ^ 1);
            if ih == done {
                break;
            }
        }
        if border_counter > 1 {
            is_non_manifold = true;
        }
        if is_non_manifold {
            out.push(h);
            known[v] = true;
        }
    }
    out
}

fn create_new_vertex_for_sector(
    mesh: &mut Mesh,
    sector_begin_h: usize,
    sector_last_h: usize,
) -> usize {
    let old_vd = mesh.target(sector_begin_h);
    let new_vd = mesh.add_vertex();
    mesh.points[new_vd] = mesh.points[old_vd];
    mesh.set_halfedge_of_vertex(new_vd, sector_begin_h);
    let mut h = sector_begin_h;
    loop {
        mesh.set_target(h, new_vd);
        if h == sector_last_h {
            break;
        }
        h = mesh.prev(h ^ 1);
        if h == sector_begin_h {
            break;
        }
    }
    new_vd
}

fn make_umbrella_manifold(mesh: &mut Mesh, h: usize, dmap: &mut Collector) -> usize {
    let mut nb_new_vertices = 0usize;
    let old_v = mesh.target(h);
    let mut border_counter = 0;
    let mut ih = h;
    let done = ih;
    let mut border_h = h;
    loop {
        if mesh.is_border(ih) {
            border_h = ih;
            border_counter += 1;
        }
        ih = mesh.prev(ih ^ 1);
        if ih == done {
            break;
        }
    }
    let is_non_manifold_within_umbrella = border_counter > 1;
    if !is_non_manifold_within_umbrella {
        let first_time = !dmap.has_old_vertex(old_v);
        if first_time {
            mesh.set_halfedge_of_vertex(old_v, h);
            dmap.tag_old_vertex(old_v);
        } else {
            let last_h = mesh.next(h) ^ 1;
            let new_v = create_new_vertex_for_sector(mesh, h, last_h);
            dmap.collect_vertices(old_v, new_v);
            nb_new_vertices = 1;
        }
    } else {
        let mut sector_start_h = border_h;
        let mut is_main_sector = true;
        loop {
            let sector_last_h = sector_end(mesh, sector_start_h);
            let next_start_h = mesh.prev(sector_last_h ^ 1);
            let must_create = !is_main_sector || dmap.has_old_vertex(old_v);
            mesh.set_next(sector_start_h, sector_last_h ^ 1);
            if must_create {
                let new_v = create_new_vertex_for_sector(mesh, sector_start_h, sector_last_h);
                dmap.collect_vertices(old_v, new_v);
                nb_new_vertices += 1;
            } else {
                mesh.set_halfedge_of_vertex(old_v, sector_start_h);
            }
            is_main_sector = false;
            sector_start_h = next_start_h;
            if sector_start_h == border_h {
                break;
            }
        }
    }
    nb_new_vertices
}

pub(super) fn duplicate_non_manifold_vertices(mesh: &mut Mesh) {
    let cones = non_manifold_vertices(mesh);
    if cones.is_empty() {
        return;
    }
    let mut dmap = Collector::default();
    for h in cones {
        make_umbrella_manifold(mesh, h, &mut dmap);
    }
}

fn sector_end(mesh: &Mesh, start: usize) -> usize {
    let mut last = start;
    loop {
        let next = mesh.prev(last ^ 1);
        if mesh.is_border(next) {
            return last;
        }
        last = next;
        if last == start {
            return last;
        }
    }
}
