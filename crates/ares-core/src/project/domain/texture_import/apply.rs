//! `TexturePainting.cpp:468-615` and `TextureImportDialog.cpp:3468-3612`:
//! filament matching, virtual filaments and applying the painted mesh.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    ExistingFilament, FilamentMatch, PaintedMesh, TexturedMatchState,
    color::calc_rgb_color_difference_by_ciede2000,
};
use crate::{Point3d, ProjectVolume, project::facets_annotation::FacetsAnnotation};

pub fn compute_delta_e(rgb: [u8; 3], rgba: [f32; 4]) -> f64 {
    let other = [
        (rgba[0] * 255.0_f32) as u8,
        (rgba[1] * 255.0_f32) as u8,
        (rgba[2] * 255.0_f32) as u8,
    ];
    calc_rgb_color_difference_by_ciede2000(rgb, other)
}

pub fn match_clusters_to_filaments(
    cluster_colors: &[[u8; 3]],
    filament_colors: &[[f32; 4]],
) -> Vec<FilamentMatch> {
    cluster_colors
        .iter()
        .enumerate()
        .map(|(cluster_index, &cluster_color)| {
            let mut delta_e = 1e9_f64;
            let mut filament_index = -1_i32;
            let mut filament_color = [0.0_f32; 4];
            for (index, &color) in filament_colors.iter().enumerate() {
                let distance = compute_delta_e(cluster_color, color);
                if distance < delta_e {
                    delta_e = distance;
                    filament_index = index as i32;
                    filament_color = color;
                }
            }
            FilamentMatch {
                cluster_index: cluster_index as i32,
                filament_index,
                delta_e,
                cluster_color,
                filament_color,
            }
        })
        .collect()
}

fn hex_of_rgb(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn add_virtual(state: &mut TexturedMatchState, dropped: &mut bool, color: [u8; 3]) -> i32 {
    if state.colors.len() >= 32 {
        *dropped = true;
        return -1;
    }
    let index = state.colors.len() as i32;
    state.colors.push([
        f32::from(color[0]) / 255.0_f32,
        f32::from(color[1]) / 255.0_f32,
        f32::from(color[2]) / 255.0_f32,
        1.0,
    ]);
    state.hexes.push(hex_of_rgb(color));
    index
}

fn closest_filament(state: &TexturedMatchState, color: [u8; 3]) -> i32 {
    let mut best = -1_i32;
    let mut best_delta = f64::MAX;
    for (index, &filament) in state.colors.iter().enumerate().take(32) {
        let delta = compute_delta_e(color, filament);
        if delta < best_delta {
            best_delta = delta;
            best = index as i32;
        }
    }
    best
}

fn find_virtual_by_color(state: &TexturedMatchState, color: [u8; 3]) -> i32 {
    let hex = hex_of_rgb(color);
    state
        .hexes
        .iter()
        .enumerate()
        .skip(state.existing_count)
        .find(|(_, candidate)| candidate.as_str() == hex)
        .map_or(-1, |(index, _)| index as i32)
}

fn resolve_filament_index(
    state: &mut TexturedMatchState,
    dropped: &mut bool,
    map: &mut BTreeMap<[u8; 3], i32>,
    color: [u8; 3],
) -> i32 {
    if let Some(&index) = map.get(&color) {
        return index;
    }
    let mut index = find_virtual_by_color(state, color);
    if index < 0 {
        index = add_virtual(state, dropped, color);
    }
    if index >= 0 {
        map.insert(color, index);
    }
    if index < 0 {
        index = closest_filament(state, color);
    }
    index
}

fn set_match_target(state: &TexturedMatchState, matching: &mut FilamentMatch, index: i32) {
    matching.filament_index = index;
    if index < 0 || index as usize >= state.colors.len() {
        return;
    }
    matching.filament_color = state.colors[index as usize];
    matching.delta_e = if index as usize >= state.existing_count {
        0.0
    } else {
        compute_delta_e(matching.cluster_color, matching.filament_color)
    };
}

/// The dialog's `do_auto_match` followed by `compact_used_virtual_filaments`
/// and `sort_current_matches_by_filament_index`.
pub fn do_auto_match(
    cluster_colors: &[[u8; 3]],
    existing: &[ExistingFilament],
    auto_merge: bool,
) -> TexturedMatchState {
    let mut state = TexturedMatchState {
        existing_count: existing.len(),
        colors: existing.iter().map(|filament| filament.color).collect(),
        hexes: existing
            .iter()
            .map(|filament| filament.hex.clone())
            .collect(),
        ..TexturedMatchState::default()
    };
    if cluster_colors.is_empty() {
        return state;
    }
    let existing_colors: Vec<[f32; 4]> = existing.iter().map(|filament| filament.color).collect();
    let mut dropped = false;
    if auto_merge {
        state.matches = match_clusters_to_filaments(cluster_colors, &existing_colors);
        let mut virtual_color_index: BTreeMap<[u8; 3], i32> = BTreeMap::new();
        for match_index in 0..state.matches.len() {
            let mut matching = state.matches[match_index].clone();
            if matching.delta_e <= 5.0 {
                continue;
            }
            let index = resolve_filament_index(
                &mut state,
                &mut dropped,
                &mut virtual_color_index,
                matching.cluster_color,
            );
            set_match_target(&state, &mut matching, index);
            state.matches[match_index] = matching;
        }
    } else {
        let mut virtual_map: BTreeMap<[u8; 3], i32> = BTreeMap::new();
        for (cluster_index, &color) in cluster_colors.iter().enumerate() {
            let mut matching = FilamentMatch {
                cluster_index: cluster_index as i32,
                filament_index: -1,
                delta_e: 0.0,
                cluster_color: color,
                filament_color: [0.0; 4],
            };
            let index = resolve_filament_index(&mut state, &mut dropped, &mut virtual_map, color);
            set_match_target(&state, &mut matching, index);
            state.matches.push(matching);
        }
    }
    compact_used_virtuals(&mut state);
    state.dropped = dropped;
    state.matches.sort_by(|lhs, rhs| {
        let lhs_valid = lhs.filament_index >= 0;
        let rhs_valid = rhs.filament_index >= 0;
        if lhs_valid != rhs_valid {
            return if lhs_valid {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        if !lhs_valid {
            return std::cmp::Ordering::Equal;
        }
        lhs.filament_index.cmp(&rhs.filament_index)
    });
    state
}

fn compact_used_virtuals(state: &mut TexturedMatchState) {
    if state.matches.is_empty() {
        return;
    }
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for matching in &state.matches {
        if matching.filament_index >= state.existing_count as i32
            && (matching.filament_index as usize) < state.colors.len()
        {
            used.insert(matching.filament_index as usize);
        }
    }
    if used.len() == state.colors.len() - state.existing_count {
        return;
    }
    let existing_count = state.existing_count.min(state.colors.len());
    let mut colors = state.colors[..existing_count].to_vec();
    let mut hexes = state.hexes[..existing_count].to_vec();
    let mut remap = BTreeMap::new();
    for old_index in used {
        remap.insert(old_index, colors.len() as i32);
        colors.push(state.colors[old_index]);
        hexes.push(state.hexes[old_index].clone());
    }
    for matching in &mut state.matches {
        if matching.filament_index >= state.existing_count as i32 {
            matching.filament_index = remap
                .get(&(matching.filament_index as usize))
                .copied()
                .unwrap_or(-1);
        }
    }
    state.colors = colors;
    state.hexes = hexes;
}

/// `apply_painted_mesh_to_volume` (`TexturePainting.cpp:468-615`). The
/// `matches` carry final 0-based project filament indices.
pub fn apply_painted_mesh_to_volume(
    painted: &PaintedMesh,
    matches: &[FilamentMatch],
    volume: &mut ProjectVolume,
) -> bool {
    if painted.face_colors.is_empty() || matches.is_empty() {
        return false;
    }
    let mut color_to_filament: BTreeMap<[u8; 3], i32> = BTreeMap::new();
    for matching in matches {
        if matching.cluster_index >= 0
            && (matching.cluster_index as usize) < painted.cluster_colors.len()
            && matching.filament_index >= 0
        {
            color_to_filament.insert(
                painted.cluster_colors[matching.cluster_index as usize],
                matching.filament_index,
            );
        }
    }
    // Ares keeps the volume mesh centered in its own frame (`center_raw_volumes`
    // at load); the painted mesh comes from that same centered mesh, so the
    // recorded source offset is not subtracted again. A repair/subdivision
    // bbox drift is re-centered below, matching the upstream final transform.
    let mut vertices = painted.vertices.clone();
    let shift = bbox_center(&vertices);
    if shift != [0.0; 3] {
        translate_vertices(&mut vertices, shift.map(|value| -(value as f32)));
    }
    let points: Vec<Point3d> = vertices
        .into_iter()
        .map(|vertex| {
            Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            )
        })
        .collect();
    let mesh = crate::ProjectMesh::new(points, painted.indices.clone(), Vec::new());
    volume.replace_mesh(mesh);
    if shift != [0.0; 3] {
        volume.transform = volume
            .transform
            .pretranslated(Point3d::new(shift[0], shift[1], shift[2]));
        volume.reset_live_mesh_preparation();
    }
    let states = painted
        .face_colors
        .iter()
        .enumerate()
        .filter_map(|(face, color)| {
            let filament = *color_to_filament.get(color)?;
            let state = filament + 1;
            (1..=32).contains(&state).then_some((face, state as u8))
        });
    volume.set_mmu_segmentation_facets(FacetsAnnotation::from_leaf_states(states));
    true
}

fn translate_vertices(vertices: &mut [[f32; 3]], shift: [f32; 3]) {
    for vertex in vertices {
        vertex[0] += shift[0];
        vertex[1] += shift[1];
        vertex[2] += shift[2];
    }
}

fn bbox_center(vertices: &[[f32; 3]]) -> [f64; 3] {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex[axis]);
            max[axis] = max[axis].max(vertex[axis]);
        }
    }
    std::array::from_fn(|axis| (f64::from(min[axis]) + f64::from(max[axis])) * 0.5)
}
