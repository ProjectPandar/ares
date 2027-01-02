//! `TexturePainting.cpp:468-615` and `TextureImportDialog.cpp:3468-3612`:
//! filament matching, virtual filaments and applying the painted mesh.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    ExistingFilament, FilamentKind, FilamentMatch, PaintedMesh, TexturedMatchState,
    color::calc_rgb_color_difference_by_ciede2000,
};
use crate::{Point3d, ProjectVolume, project::facets_annotation::FacetsAnnotation};

fn compute_delta_e(rgb: [u8; 3], rgba: [f32; 4]) -> f64 {
    let other = [
        (rgba[0] * 255.0_f32) as u8,
        (rgba[1] * 255.0_f32) as u8,
        (rgba[2] * 255.0_f32) as u8,
    ];
    calc_rgb_color_difference_by_ciede2000(rgb, other)
}

fn match_clusters_to_filaments(
    cluster_colors: &[[u8; 3]],
    filament_colors: &[[f32; 4]],
) -> Vec<FilamentMatch> {
    cluster_colors
        .iter()
        .enumerate()
        .map(|(cluster_index, &cluster_color)| {
            let mut delta_e = 1e9_f64;
            let mut filament_index = None;
            let mut filament_color = [0.0_f32; 4];
            for (index, &color) in filament_colors.iter().enumerate() {
                let distance = compute_delta_e(cluster_color, color);
                if distance < delta_e {
                    delta_e = distance;
                    filament_index = Some(index);
                    filament_color = color;
                }
            }
            FilamentMatch {
                cluster_index,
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

fn add_virtual(
    state: &mut TexturedMatchState,
    dropped: &mut bool,
    color: [u8; 3],
) -> Option<usize> {
    if state.colors.len() >= 32 {
        *dropped = true;
        return None;
    }
    let index = state.colors.len();
    state.colors.push([
        f32::from(color[0]) / 255.0_f32,
        f32::from(color[1]) / 255.0_f32,
        f32::from(color[2]) / 255.0_f32,
        1.0,
    ]);
    state.hexes.push(hex_of_rgb(color));
    state.kinds.push(FilamentKind::NewPhysical);
    Some(index)
}

fn closest_filament(state: &TexturedMatchState, color: [u8; 3]) -> Option<usize> {
    let mut best = None;
    let mut best_delta = f64::MAX;
    for (index, &filament) in state.colors.iter().enumerate().take(32) {
        let delta = compute_delta_e(color, filament);
        if delta < best_delta {
            best_delta = delta;
            best = Some(index);
        }
    }
    best
}

fn find_virtual_by_color(state: &TexturedMatchState, color: [u8; 3]) -> Option<usize> {
    let hex = hex_of_rgb(color);
    state
        .hexes
        .iter()
        .enumerate()
        .skip(state.existing_count)
        .find(|(_, candidate)| candidate.as_str() == hex)
        .map(|(index, _)| index)
}

fn resolve_filament_index(
    state: &mut TexturedMatchState,
    dropped: &mut bool,
    map: &mut BTreeMap<[u8; 3], usize>,
    color: [u8; 3],
) -> Option<usize> {
    if let Some(&index) = map.get(&color) {
        return Some(index);
    }
    let index = find_virtual_by_color(state, color).or_else(|| add_virtual(state, dropped, color));
    if let Some(index) = index {
        map.insert(color, index);
    }
    index.or_else(|| closest_filament(state, color))
}

fn set_match_target(
    state: &TexturedMatchState,
    matching: &mut FilamentMatch,
    index: Option<usize>,
) {
    matching.filament_index = index;
    let Some(index) = index else {
        return;
    };
    let Some(&color) = state.colors.get(index) else {
        return;
    };
    matching.filament_color = color;
    matching.delta_e = if index >= state.existing_count {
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
        kinds: existing.iter().map(|filament| filament.kind).collect(),
        ..TexturedMatchState::default()
    };
    if cluster_colors.is_empty() {
        state.display_numbers = compute_display_numbers(&state);
        return state;
    }
    let existing_colors: Vec<[f32; 4]> = existing.iter().map(|filament| filament.color).collect();
    let mut dropped = false;
    if auto_merge {
        state.matches = match_clusters_to_filaments(cluster_colors, &existing_colors);
        let mut virtual_color_index: BTreeMap<[u8; 3], usize> = BTreeMap::new();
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
        let mut virtual_map: BTreeMap<[u8; 3], usize> = BTreeMap::new();
        for (cluster_index, &color) in cluster_colors.iter().enumerate() {
            let mut matching = FilamentMatch {
                cluster_index,
                filament_index: None,
                delta_e: 0.0,
                cluster_color: color,
                filament_color: [0.0; 4],
            };
            let index = resolve_filament_index(&mut state, &mut dropped, &mut virtual_map, color);
            set_match_target(&state, &mut matching, index);
            state.matches.push(matching);
        }
    }
    compact_used_virtual_filaments(&mut state);
    state.dropped = dropped;
    state
        .matches
        .sort_by_key(|matching| (matching.filament_index.is_none(), matching.filament_index));
    state
}

/// `compact_used_virtual_filaments` (`TextureImportDialog.cpp:2801-2976`)
/// and `compute_display_numbers` (`:2977-3023`) over the subset used here:
/// existing entries (physical or mixed) are fixed, unused new entries are
/// removed and matches are remapped.
pub fn compact_used_virtual_filaments(state: &mut TexturedMatchState) {
    compact_used_virtuals(state);
    recompute_match_colors(state);
    state.display_numbers = compute_display_numbers(state);
}

fn recompute_match_colors(state: &mut TexturedMatchState) {
    for matching in &mut state.matches {
        let Some(index) = matching.filament_index else {
            continue;
        };
        let Some(&color) = state.colors.get(index) else {
            matching.filament_index = None;
            continue;
        };
        matching.filament_color = color;
        matching.delta_e = if index >= state.existing_count {
            0.0
        } else {
            compute_delta_e(matching.cluster_color, color)
        };
    }
}

fn compute_display_numbers(state: &TexturedMatchState) -> Vec<usize> {
    let mut result = vec![0usize; state.kinds.len()];
    let mut next = 1usize;
    for kind in [
        FilamentKind::ExistingPhysical,
        FilamentKind::NewPhysical,
        FilamentKind::ExistingMixed,
        FilamentKind::NewMixed,
    ] {
        for (index, &entry_kind) in state.kinds.iter().enumerate() {
            if entry_kind != kind {
                continue;
            }
            if let Some(slot) = result.get_mut(index) {
                *slot = next;
                next += 1;
            }
        }
    }
    result
}

fn compact_used_virtuals(state: &mut TexturedMatchState) {
    if state.matches.is_empty() {
        return;
    }
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for matching in &state.matches {
        if let Some(index) = matching.filament_index
            && index >= state.existing_count
            && index < state.colors.len()
        {
            used.insert(index);
        }
    }
    if used.len() == state.colors.len().saturating_sub(state.existing_count) {
        return;
    }
    let existing_count = state.existing_count.min(state.colors.len());
    let mut colors = state.colors[..existing_count].to_vec();
    let mut hexes = state.hexes[..existing_count].to_vec();
    let mut kinds = state.kinds.get(..existing_count).map_or_else(
        || vec![FilamentKind::ExistingPhysical; existing_count],
        |k| k.to_vec(),
    );
    let mut remap = BTreeMap::new();
    for old_index in used {
        remap.insert(old_index, colors.len());
        colors.push(state.colors[old_index]);
        hexes.push(state.hexes[old_index].clone());
        kinds.push(
            state
                .kinds
                .get(old_index)
                .copied()
                .unwrap_or(FilamentKind::NewPhysical),
        );
    }
    for matching in &mut state.matches {
        if let Some(index) = matching.filament_index
            && index >= state.existing_count
        {
            matching.filament_index = remap.get(&index).copied();
        }
    }
    state.colors = colors;
    state.hexes = hexes;
    state.kinds = kinds;
}

/// A filament popup pick: sets the row target in the engine state.
pub fn retarget_match(
    state: &TexturedMatchState,
    cluster_index: usize,
    filament_index: usize,
) -> Result<TexturedMatchState, crate::SliceError> {
    if filament_index >= state.colors.len() {
        return Err(crate::SliceError::InvalidInput(
            "The filament mapping does not fit the project.".into(),
        ));
    }
    let mut next = state.clone();
    let matching = next
        .matches
        .iter_mut()
        .find(|matching| matching.cluster_index == cluster_index)
        .ok_or_else(|| crate::SliceError::InvalidInput("No such color mapping.".into()))?;
    matching.filament_index = Some(filament_index);
    matching.filament_color = next.colors[filament_index];
    matching.delta_e = if filament_index >= next.existing_count {
        0.0
    } else {
        compute_delta_e(matching.cluster_color, next.colors[filament_index])
    };
    Ok(next)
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
    let mut color_to_filament: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for matching in matches {
        if matching.cluster_index < painted.cluster_colors.len()
            && let Some(index) = matching.filament_index
        {
            color_to_filament.insert(painted.cluster_colors[matching.cluster_index], index);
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
