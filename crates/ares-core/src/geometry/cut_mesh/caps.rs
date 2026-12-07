//! Section loops and cap triangulation (`TriangleMeshSlicer.cpp::triangulate_slice`).

use std::collections::BTreeMap;

use crate::geometry::{ExPolygon, Polygon, triangulate_expolygon_3d};
use crate::mesh_slicer::{chain_lines_by_triangle_connectivity, make_loops};

use super::{CutMesh, Half, SCALE, equal, push_triangle};

pub(super) fn finish(
    Half {
        mut triangles,
        lines,
    }: Half,
    input: &[[f32; 3]],
    original_count: usize,
    z: f32,
    normals_down: bool,
) -> CutMesh {
    let mut vertices = input.to_vec();
    // `triangulate_slice`: merge section vertices, then attach the cap to them.
    let mut section: Vec<_> = input
        .iter()
        .enumerate()
        .filter(|(_, vertex)| equal(vertex[2], z))
        .map(|(index, &[x, y, _])| (x, y, index))
        .collect();
    section.sort_unstable_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    let mut remap: Vec<_> = (0..input.len()).collect();
    let mut i = 0;
    while let Some(&(x, y, index)) = section.get(i) {
        i += 1;
        while let Some(&(next_x, next_y, next_index)) = section.get(i) {
            if !equal(x, next_x) || !equal(y, next_y) {
                break;
            }
            if next_index >= original_count {
                remap[next_index] = index;
            }
            i += 1;
        }
    }
    // `triangulate_slice` moves the last unprocessed facet into a degenerate slot.
    let mut i = 0;
    while let Some(facet) = triangles.get_mut(i) {
        let [a, b, c] = facet.map(|index| remap[index as usize] as u32);
        if a == b || a == c || b == c {
            triangles.swap_remove(i);
        } else {
            *facet = [a, b, c];
            i += 1;
        }
    }

    let loops = make_loops(chain_lines_by_triangle_connectivity(lines, &[]), 2_000_000);
    let (contours, holes): (Vec<_>, Vec<_>) = loops
        .polygons()
        .iter()
        .cloned()
        .partition(Polygon::is_counter_clockwise);
    let mut contours: Vec<_> = contours
        .into_iter()
        .map(|polygon| (polygon, Vec::new()))
        .collect();
    for hole in holes {
        if let Some((_, inner)) = contours
            .iter_mut()
            .filter(|(outer, _)| outer.contains(&hole.points()[0]))
            .min_by(|a, b| a.0.area().total_cmp(&b.0.area()))
        {
            inner.push(hole);
        }
    }
    let mut new_points = BTreeMap::new();
    for (outer, holes) in contours {
        let cap = triangulate_expolygon_3d(
            &ExPolygon::new(outer, holes),
            f64::from(z),
            normals_down,
            SCALE,
        );
        for &[a, b, c] in cap.as_chunks::<3>().0 {
            let facet = [a, b, c].map(|p| {
                let [x, y, z] = p.map(|v| v as f32);
                let first = section.partition_point(|entry| entry.0 < x - 1e-3);
                section[first..]
                    .iter()
                    .take_while(|entry| equal(entry.0, x))
                    .filter(|entry| equal(entry.1, y))
                    .map(|&(_, _, index)| remap[index])
                    .min_by_key(|&index| (index >= original_count, index))
                    .map(|index| index as u32)
                    .unwrap_or_else(|| cap_vertex(&mut new_points, &mut vertices, [x, y, z]))
            });
            push_triangle(&mut triangles, facet);
        }
    }

    let mut refs = vec![false; vertices.len()];
    for &index in triangles.iter().flatten() {
        refs[index as usize] = true;
    }
    remap.resize(vertices.len(), 0);
    let mut next = 0;
    vertices.retain(|_| {
        let keep = refs[next];
        remap[next] = if next == 0 {
            0
        } else {
            remap[next - 1] + usize::from(refs[next - 1])
        };
        next += 1;
        keep
    });
    for facet in &mut triangles {
        *facet = facet.map(|index| remap[index as usize] as u32);
    }
    CutMesh {
        vertices,
        triangles,
    }
}

fn cap_vertex(
    points: &mut BTreeMap<[u32; 2], u32>,
    vertices: &mut Vec<[f32; 3]>,
    point: [f32; 3],
) -> u32 {
    *points
        .entry([point[0].to_bits(), point[1].to_bits()])
        .or_insert_with(|| {
            let index = vertices.len() as u32;
            vertices.push(point);
            index
        })
}
