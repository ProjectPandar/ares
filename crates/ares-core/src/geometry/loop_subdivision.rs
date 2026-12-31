//! Port of `Slic3r::TriangleMeshDeal::smooth_triangle_mesh` (`TriangleMeshDeal.cpp`)
//! and `igl::loop` (`deps_src/libigl/igl/loop.cpp`, `adjacency_list.cpp`,
//! `triangle_triangle_adjacency.cpp`).
//!
//! The libigl loop subdivision code is Copyright (C) 2016 Oded Stein and is
//! licensed under the Mozilla Public License v. 2.0
//! (https://mozilla.org/MPL/2.0/). This file is a function-for-function Rust
//! port preserving the topology order and float accumulation order.

use crate::{IndexedTriangleSet, SliceError};

fn face_vertex_adjacency(
    faces: &[[i32; 3]],
    vertex_count: usize,
) -> Result<(Vec<usize>, Vec<usize>), SliceError> {
    let mut degree = vec![0usize; vertex_count];
    for face in faces {
        for &vertex in face {
            let index = vertex as usize;
            if index >= vertex_count {
                return Err(SliceError::InvalidInput(
                    "subdivision mesh index is out of range".into(),
                ));
            }
            degree[index] += 1;
        }
    }
    let mut offsets = vec![0usize; vertex_count + 1];
    for index in 0..vertex_count {
        offsets[index + 1] = offsets[index] + degree[index];
    }
    let mut cursor = offsets.clone();
    let mut adjacency = vec![0usize; faces.len() * 3];
    for (face_index, face) in faces.iter().enumerate() {
        for &vertex in face {
            let index = vertex as usize;
            adjacency[cursor[index]] = face_index;
            cursor[index] += 1;
        }
    }
    Ok((adjacency, offsets))
}

struct TriangleAdjacency {
    neighbors: Vec<[i32; 3]>,
    corners: Vec<[i32; 3]>,
}

fn triangle_triangle_adjacency(
    faces: &[[i32; 3]],
    vertex_count: usize,
) -> Result<TriangleAdjacency, SliceError> {
    let (adjacency, offsets) = face_vertex_adjacency(faces, vertex_count)?;
    let mut neighbors = vec![[-1i32; 3]; faces.len()];
    for (face_index, face) in faces.iter().enumerate() {
        for corner in 0..3 {
            let vertex = face[corner];
            let next = face[(corner + 1) % 3];
            let start = offsets[vertex as usize];
            let end = offsets[vertex as usize + 1];
            neighbors[face_index][corner] =
                first_neighbor(face_index, next, faces, &adjacency[start..end]);
        }
    }
    let mut neighbor_corners = vec![[-1i32; 3]; faces.len()];
    for (face_index, face) in faces.iter().enumerate() {
        for corner in 0..3 {
            let vertex = face[corner];
            let next = face[(corner + 1) % 3];
            let neighbor = neighbors[face_index][corner];
            if neighbor < 0 {
                continue;
            }
            neighbor_corners[face_index][corner] =
                matching_corner(vertex, next, faces[neighbor as usize]);
        }
    }
    Ok(TriangleAdjacency {
        neighbors,
        corners: neighbor_corners,
    })
}

fn first_neighbor(face_index: usize, next: i32, faces: &[[i32; 3]], incident: &[usize]) -> i32 {
    for &neighbor in incident {
        if neighbor == face_index {
            continue;
        }
        let other = faces[neighbor];
        if other[0] == next || other[1] == next || other[2] == next {
            return neighbor as i32;
        }
    }
    -1
}

fn matching_corner(vertex: i32, next: i32, other: [i32; 3]) -> i32 {
    for corner in 0..3 {
        if vertex == other[(corner + 1) % 3] && other[corner] == next {
            return corner as i32;
        }
    }
    -1
}

fn sorted_adjacency_list(
    faces: &[[i32; 3]],
    vertex_count: usize,
) -> Result<Vec<Vec<i32>>, SliceError> {
    let max_vertex = faces.iter().flatten().copied().max().unwrap_or(-1);
    if max_vertex < 0 || max_vertex as usize + 1 != vertex_count {
        return Err(SliceError::InvalidInput(
            "subdivision mesh has unreferenced or missing vertices".into(),
        ));
    }
    let mut adjacency = vec![Vec::<i32>::new(); vertex_count];
    for face in faces {
        for corner in 0..3 {
            let source = face[corner];
            let target = face[(corner + 1) % 3];
            adjacency[source as usize].push(target);
            adjacency[target as usize].push(source);
        }
    }
    for neighbors in &mut adjacency {
        neighbors.sort_unstable();
        neighbors.dedup();
    }
    let mut surrounding = vec![Vec::<[i32; 2]>::new(); vertex_count];
    for face in faces {
        for corner in 0..3 {
            let source = face[corner];
            let next = face[(corner + 1) % 3];
            let opposite = face[(corner + 2) % 3];
            surrounding[source as usize].push([next, opposite]);
        }
    }
    for vertex in 0..vertex_count {
        if adjacency[vertex].is_empty() {
            continue;
        }
        let ring = &surrounding[vertex];
        if ring.is_empty() {
            return Err(SliceError::InvalidInput(
                "subdivision mesh is not manifold at a vertex".into(),
            ));
        }
        let mut links = vec![[-1i32; 2]; ring.len()];
        for (index, entry) in ring.iter().enumerate() {
            links[index][0] = ring
                .iter()
                .rposition(|candidate| candidate[1] == entry[0])
                .map_or(-1, |position| position as i32);
            links[index][1] = ring
                .iter()
                .rposition(|candidate| candidate[0] == entry[1])
                .map_or(-1, |position| position as i32);
        }
        let mut cursor = 0usize;
        for _ in 0..=ring.len() {
            let previous = links[cursor][0];
            if previous != -1 {
                cursor = previous as usize;
            }
        }
        if links[cursor][0] == -1 {
            let cursor = fill_boundary_ring(ring, &links, cursor, &mut adjacency[vertex]);
            let last = adjacency[vertex].len() - 1;
            adjacency[vertex][last] = ring[cursor][1];
        } else {
            fill_closed_ring(ring, &links, cursor, &mut adjacency[vertex])?;
        }
    }
    Ok(adjacency)
}

fn assign_neighbor_edge(
    edge_ids: &mut [[i32; 3]],
    neighbor: usize,
    other_corner: i32,
    counter: i32,
) {
    if other_corner >= 0 {
        edge_ids[neighbor][other_corner as usize] = counter;
    }
}

fn fill_boundary_ring(
    ring: &[[i32; 2]],
    links: &[[i32; 2]],
    mut cursor: usize,
    adjacency: &mut [i32],
) -> usize {
    for slot in 0..ring.len() {
        if slot < adjacency.len() {
            adjacency[slot] = ring[cursor][0];
        }
        let next = links[cursor][1];
        if next != -1 {
            cursor = next as usize;
        }
    }
    cursor
}

fn fill_closed_ring(
    ring: &[[i32; 2]],
    links: &[[i32; 2]],
    mut cursor: usize,
    adjacency: &mut [i32],
) -> Result<usize, SliceError> {
    for slot in 0..ring.len() {
        if slot < adjacency.len() {
            adjacency[slot] = ring[cursor][0];
        }
        let next = links[cursor][1];
        if next < 0 || next as usize >= ring.len() {
            return Err(SliceError::InvalidInput(
                "subdivision mesh is not manifold at a vertex".into(),
            ));
        }
        cursor = next as usize;
    }
    Ok(cursor)
}

/// Loop subdivision one level (`TriangleMeshDeal::smooth_triangle_mesh` / `igl::loop`).
pub fn smooth_triangle_mesh(mesh: &IndexedTriangleSet) -> Result<IndexedTriangleSet, SliceError> {
    let vertex_count = mesh.vertices.len();
    let mut faces = Vec::with_capacity(mesh.indices.len());
    for triangle in &mesh.indices {
        let mut face = [0i32; 3];
        for (corner, &index) in triangle.iter().enumerate() {
            if index as usize >= vertex_count {
                return Err(SliceError::InvalidInput(
                    "subdivision mesh index is out of range".into(),
                ));
            }
            face[corner] = index as i32;
        }
        faces.push(face);
    }
    if faces.is_empty() {
        return Ok(IndexedTriangleSet {
            vertices: mesh.vertices.clone(),
            indices: Vec::new(),
        });
    }
    let TriangleAdjacency {
        neighbors,
        corners: neighbor_corners,
    } = triangle_triangle_adjacency(&faces, vertex_count)?;
    let adjacency = sorted_adjacency_list(&faces, vertex_count)?;
    let mut edge_ids = vec![[-1i32; 3]; faces.len()];
    let mut doubles = vec![[0i32; 3]; faces.len()];
    let mut on_boundary = vec![0i32; vertex_count];
    let mut counter = 0i32;
    for face_index in 0..faces.len() {
        for corner in 0..3 {
            if edge_ids[face_index][corner] != -1 {
                continue;
            }
            edge_ids[face_index][corner] = counter;
            doubles[face_index][corner] = 0;
            let neighbor = neighbors[face_index][corner];
            if neighbor != -1 {
                doubles[face_index][corner] = 1;
                let other_corner = neighbor_corners[face_index][corner];
                assign_neighbor_edge(&mut edge_ids, neighbor as usize, other_corner, counter);
            } else {
                on_boundary[faces[face_index][corner] as usize] = 1;
                on_boundary[faces[face_index][(corner + 1) % 3] as usize] = 1;
            }
            counter += 1;
        }
    }
    let odd_count = vertex_count;
    let new_count = odd_count + counter as usize;
    let mut triplets: Vec<(usize, usize, f32)> = Vec::new();
    let eighth = (1.0f64 / 8.0) as f32;
    let three_quarters = (3.0f64 / 4.0) as f32;
    let half = (1.0f64 / 2.0) as f32;
    let three_eighths = (3.0f64 / 8.0) as f32;
    for (vertex, ring) in adjacency.iter().enumerate() {
        if ring.is_empty() {
            return Err(SliceError::InvalidInput(
                "subdivision mesh has an unused vertex".into(),
            ));
        }
        if on_boundary[vertex] == 1 {
            triplets.push((vertex, ring[0] as usize, eighth));
            triplets.push((vertex, ring[ring.len() - 1] as usize, eighth));
            triplets.push((vertex, vertex, three_quarters));
        } else {
            let degree = ring.len();
            let dn = degree as f32;
            let beta = if degree == 3 {
                (3.0f64 / 16.0) as f32
            } else {
                (3.0f64 / 8.0 / f64::from(dn)) as f32
            };
            for &neighbor in ring {
                triplets.push((vertex, neighbor as usize, beta));
            }
            let diagonal = (1.0f64 - f64::from(dn * beta)) as f32;
            triplets.push((vertex, vertex, diagonal));
        }
    }
    for face_index in 0..faces.len() {
        for corner in 0..3 {
            if doubles[face_index][corner] != 0 {
                continue;
            }
            let row = (edge_ids[face_index][corner] + odd_count as i32) as usize;
            let face = faces[face_index];
            if neighbors[face_index][corner] == -1 {
                triplets.push((row, face[corner] as usize, half));
                triplets.push((row, face[(corner + 1) % 3] as usize, half));
            } else {
                let neighbor = neighbors[face_index][corner] as usize;
                let other_corner = neighbor_corners[face_index][corner];
                triplets.push((row, face[corner] as usize, three_eighths));
                triplets.push((row, face[(corner + 1) % 3] as usize, three_eighths));
                triplets.push((row, face[(corner + 2) % 3] as usize, eighth));
                let opposite = faces[neighbor][(other_corner + 2).rem_euclid(3) as usize];
                triplets.push((row, opposite as usize, eighth));
            }
        }
    }
    let mut columns = vec![Vec::<(usize, f32)>::new(); vertex_count];
    for (row, column, value) in triplets {
        columns[column].push((row, value));
    }
    for column in &mut columns {
        column.sort_by_key(|&(row, _)| row);
        let mut merged: Vec<(usize, f32)> = Vec::with_capacity(column.len());
        for &(row, value) in column.iter() {
            if let Some(last) = merged.last_mut()
                && last.0 == row
            {
                last.1 += value;
                continue;
            }
            merged.push((row, value));
        }
        *column = merged;
    }
    let mut vertices = vec![[0.0f32; 3]; new_count];
    for (column, entries) in columns.iter().enumerate() {
        let source = mesh.vertices[column];
        for &(row, value) in entries {
            for component in 0..3 {
                vertices[row][component] += value * source[component];
            }
        }
    }
    let mut indices = Vec::with_capacity(faces.len() * 4);
    for (face_index, face) in faces.iter().enumerate() {
        let edge0 = (edge_ids[face_index][0] + odd_count as i32) as u32;
        let edge1 = (edge_ids[face_index][1] + odd_count as i32) as u32;
        let edge2 = (edge_ids[face_index][2] + odd_count as i32) as u32;
        let old0 = face[0] as u32;
        let old1 = face[1] as u32;
        let old2 = face[2] as u32;
        indices.push([old0, edge0, edge2]);
        indices.push([old1, edge1, edge0]);
        indices.push([edge0, edge1, edge2]);
        indices.push([edge1, old2, edge2]);
    }
    Ok(IndexedTriangleSet { vertices, indices })
}
