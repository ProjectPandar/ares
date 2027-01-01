//! Vertex-colour clustering (`TextureToColor/ColorUtils.cpp:1040-1370`).

mod lab;

pub use lab::calc_rgb_color_difference_by_ciede2000;
use lab::{ciede2000, lab_to_rgb, rgb_to_lab};

const MAX_ITER: usize = 50;
const MAX_COLOR_DISTANCE: f64 = 25.0;
const MAX_CLUSTER_K: usize = 32;

fn squared_rgb(c1: [f64; 3], c2: [f64; 3]) -> f64 {
    let dr = c1[0] - c2[0];
    let dg = c1[1] - c2[1];
    let db = c1[2] - c2[2];
    dr * dr + dg * dg + db * db
}

fn distance(lab: bool, a: [f64; 3], b: [f64; 3]) -> f64 {
    if lab {
        ciede2000(a, b)
    } else {
        squared_rgb(a, b)
    }
}

fn nearest_index(color: [f64; 3], centers: &[[f64; 3]], lab: bool) -> usize {
    let mut min_dist = f64::MAX;
    let mut best = 0usize;
    for (index, center) in centers.iter().enumerate() {
        let d = distance(lab, color, *center);
        if d < min_dist {
            min_dist = d;
            best = index;
        }
    }
    best
}

fn nearest_distance(color: [f64; 3], centers: &[[f64; 3]], lab: bool) -> f64 {
    let mut min_dist = f64::MAX;
    for center in centers {
        let d = distance(lab, color, *center);
        if d < min_dist {
            min_dist = d;
        }
    }
    min_dist
}

fn nearest_other_distance(
    color: [f64; 3],
    centers: &[[f64; 3]],
    counts: &[usize],
    skip: usize,
    lab: bool,
) -> f64 {
    let mut nearest = f64::MAX;
    for (index, center) in centers.iter().enumerate() {
        if index == skip || counts[index] == 0 {
            continue;
        }
        let d = distance(lab, color, *center);
        if d < nearest {
            nearest = d;
        }
    }
    nearest
}

fn kmeans_core(working: &[[f64; 3]], k: usize, lab: bool) -> Vec<[f64; 3]> {
    let mut centers = farthest_point_sampling_init(working, k, lab);
    let mut assignments = vec![0usize; working.len()];
    for _ in 0..MAX_ITER {
        let mut changed = false;
        for (i, color) in working.iter().enumerate() {
            let best = nearest_index(*color, &centers, lab);
            if assignments[i] != best {
                assignments[i] = best;
                changed = true;
            }
        }
        if !changed {
            break;
        }
        let mut new_centers = vec![[0.0; 3]; k];
        let mut counts = vec![0usize; k];
        for (i, color) in working.iter().enumerate() {
            let id = assignments[i];
            counts[id] += 1;
            for (sum, value) in new_centers[id].iter_mut().zip(color) {
                *sum += value;
            }
        }
        for i in 0..k {
            if counts[i] == 0 {
                centers[i] = farthest_unassigned(working, &centers, &counts, i, lab);
                continue;
            }
            let count = counts[i] as f64;
            centers[i] = [
                new_centers[i][0] / count,
                new_centers[i][1] / count,
                new_centers[i][2] / count,
            ];
        }
    }
    centers
}

fn farthest_unassigned(
    working: &[[f64; 3]],
    centers: &[[f64; 3]],
    counts: &[usize],
    skip: usize,
    lab: bool,
) -> [f64; 3] {
    let mut max_min = -1.0;
    let mut best = 0usize;
    for (index, color) in working.iter().enumerate() {
        let nearest = nearest_other_distance(*color, centers, counts, skip, lab);
        if nearest > max_min {
            max_min = nearest;
            best = index;
        }
    }
    working[best]
}

fn farthest_point_sampling_init(working: &[[f64; 3]], k: usize, lab: bool) -> Vec<[f64; 3]> {
    let mut centers = vec![[0.0; 3]; k];
    let mut centroid = [0.0; 3];
    for color in working {
        for (sum, value) in centroid.iter_mut().zip(color) {
            *sum += value;
        }
    }
    let n = working.len() as f64;
    for value in &mut centroid {
        *value /= n;
    }
    let mut best_dist = f64::MAX;
    let mut first_idx = 0;
    for (i, color) in working.iter().enumerate() {
        let d = distance(lab, *color, centroid);
        if d < best_dist {
            best_dist = d;
            first_idx = i;
        }
    }
    centers[0] = working[first_idx];
    let mut min_distances = vec![f64::MAX; working.len()];
    for i in 1..k {
        let last_center = centers[i - 1];
        let mut farthest_dist = -1.0;
        let mut farthest_idx = 0;
        for (idx, color) in working.iter().enumerate() {
            let d = distance(lab, *color, last_center);
            if d < min_distances[idx] {
                min_distances[idx] = d;
            }
            if min_distances[idx] > farthest_dist {
                farthest_dist = min_distances[idx];
                farthest_idx = idx;
            }
        }
        centers[i] = working[farthest_idx];
    }
    centers
}

fn unique_sorted(colors: &[[u8; 3]]) -> Vec<[u8; 3]> {
    let mut unique = colors.to_vec();
    unique.sort_unstable();
    unique.dedup();
    unique
}

fn working_colors(unique: &[[u8; 3]], lab: bool) -> Vec<[f64; 3]> {
    unique
        .iter()
        .map(|&c| {
            if lab {
                rgb_to_lab(c)
            } else {
                [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
            }
        })
        .collect()
}

fn centers_to_rgb(centers: &[[f64; 3]]) -> Vec<[u8; 3]> {
    centers.iter().map(|c| lab_to_rgb(*c)).collect()
}

fn round_rgb(centers: &[[f64; 3]]) -> Vec<[u8; 3]> {
    centers
        .iter()
        .map(|c| [c[0].round() as u8, c[1].round() as u8, c[2].round() as u8])
        .collect()
}

pub fn cluster_k_means(colors: &[[u8; 3]], k: usize, lab: bool) -> Vec<[u8; 3]> {
    if k == 0 || colors.is_empty() {
        return Vec::new();
    }
    let unique = unique_sorted(colors);
    if unique.len() < k {
        return unique;
    }
    let working = working_colors(&unique, lab);
    let centers = kmeans_core(&working, k, lab);
    if lab {
        centers_to_rgb(&centers)
    } else {
        round_rgb(&centers)
    }
}

pub fn cluster_adaptive(colors: &[[u8; 3]], lab: bool) -> Vec<[u8; 3]> {
    cluster_adaptive_with(colors, lab, MAX_COLOR_DISTANCE, MAX_CLUSTER_K)
}

pub(super) fn cluster_adaptive_with(
    colors: &[[u8; 3]],
    lab: bool,
    max_color_distance: f64,
    max_cluster_k: usize,
) -> Vec<[u8; 3]> {
    if colors.is_empty() {
        return Vec::new();
    }
    let unique = unique_sorted(colors);
    if unique.len() <= 1 {
        return unique;
    }
    let working = working_colors(&unique, lab);
    let max_radius = |centers: &[[f64; 3]]| -> f64 {
        let mut distances: Vec<f64> = working
            .iter()
            .map(|color| nearest_distance(*color, centers, lab))
            .collect();
        if distances.is_empty() {
            return 0.0;
        }
        let idx = ((distances.len() as f64 * 0.99) as usize).min(distances.len() - 1);
        let (_, value, _) = distances.select_nth_unstable_by(idx, f64::total_cmp);
        *value
    };
    let mut lo = 1usize;
    let mut hi = max_cluster_k.min(unique.len());
    let mut best_k = 0usize;
    let mut best_centers = Vec::new();
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        let centers = kmeans_core(&working, mid, lab);
        if max_radius(&centers) <= max_color_distance {
            best_k = mid;
            best_centers = centers;
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    if best_k == 0 {
        best_k = max_cluster_k.min(unique.len());
        best_centers = kmeans_core(&working, best_k, lab);
    }
    if lab {
        centers_to_rgb(&best_centers)
    } else {
        round_rgb(&best_centers)
    }
}

pub fn calc_nearest_color_id(colors: &[[u8; 3]], color: [u8; 3]) -> usize {
    let mut min_dist = f64::MAX;
    let mut nearest = 0;
    for (i, &candidate) in colors.iter().enumerate() {
        let dist = calc_rgb_color_difference_by_ciede2000(candidate, color);
        if dist < min_dist {
            min_dist = dist;
            nearest = i;
        }
    }
    nearest
}
