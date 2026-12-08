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
    let original_section: Vec<_> = input[..original_count]
        .iter()
        .enumerate()
        .filter(|(_, vertex)| equal(vertex[2], z))
        .collect();
    let mut remap: Vec<_> = (0..input.len()).collect();
    let mut end = 0;
    let mut i = 0;
    while let Some(&(x, y, index)) = section.get(i) {
        section[end] = (x, y, index);
        end += 1;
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
    section.truncate(end);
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
                let point = p.map(|v| v as f32);
                section_vertex(&original_section, &section, point)
                    .unwrap_or_else(|| cap_vertex(&mut new_points, &mut vertices, point))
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

fn section_vertex(
    original: &[(usize, &[f32; 3])],
    welded: &[(f32, f32, usize)],
    [x, y, z]: [f32; 3],
) -> Option<u32> {
    if let Some(&(index, _)) = original
        .iter()
        .find(|(_, point)| equal(point[0], x) && equal(point[1], y) && equal(point[2], z))
    {
        return Some(index as u32);
    }
    // Native tries welded vertices forward from the insertion point, then backward.
    let first = welded.partition_point(|&(sx, sy, _)| sx < x || ((sx - x).abs() <= 1e-8 && sy < y));
    let forward = welded[first..]
        .iter()
        .take_while(|&&(sx, _, _)| equal(sx, x));
    // Native's backward scan stops before the first entry.
    let backward = welded[1.min(first)..first]
        .iter()
        .rev()
        .take_while(|&&(sx, _, _)| equal(sx, x));
    forward
        .chain(backward)
        .find(|&&(_, sy, _)| equal(sy, y))
        .map(|&(_, _, index)| index as u32)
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
