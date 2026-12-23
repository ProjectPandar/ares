//! OBJ colour clustering and filament/facet mapping (`ObjColorUtils.hpp:14-330`, `Model.cpp:3297-3456`).

pub(crate) use super::opencv::Rng;
use super::opencv::{bgr_to_lab, kmeans, lab_to_bgr};
use crate::{Point3d, geometry::fixed_gcc_sort_by, project::facets_annotation::FacetsAnnotation};

const CONST_FILAMENTS: [&str; 33] = [
    "", "4", "8", "0C", "1C", "2C", "3C", "4C", "5C", "6C", "7C", "8C", "9C", "AC", "BC", "CC",
    "DC", "EC", "0FC", "1FC", "2FC", "3FC", "4FC", "5FC", "6FC", "7FC", "8FC", "9FC", "AFC", "BFC",
    "CFC", "DFC", "EFC",
];

pub(crate) fn get_real_filament_id(id: u8, output: &mut String) {
    output.push_str(CONST_FILAMENTS.get(usize::from(id)).copied().unwrap_or(""));
}

fn flatten_colors(colors: &[[f32; 4]]) -> Vec<[u8; 3]> {
    colors
        .iter()
        .map(|pixel| {
            [
                (pixel[0] * 255.0) as i32 as u8,
                (pixel[1] * 255.0) as i32 as u8,
                (pixel[2] * 255.0) as i32 as u8,
            ]
        })
        .collect()
}

fn unique_color(color: &[u8; 3], seen: &[[u8; 3]]) -> bool {
    !seen.iter().any(|existing| {
        existing[0] == color[0] && existing[1] == color[1] && existing[2] == color[2]
    })
}

fn more_than_request(image: &[[u8; 3]], target: usize) -> bool {
    let mut unique = Vec::new();
    for color in image {
        if unique_color(color, &unique) {
            unique.push(*color);
            if unique.len() >= target {
                return true;
            }
        }
    }
    false
}

fn compute_num_colors(image: &[[u8; 3]]) -> usize {
    let mut unique = Vec::new();
    for color in image {
        if unique_color(color, &unique) {
            unique.push(*color);
        }
    }
    unique.len()
}

fn repeat_center(lab_centers: &[[f32; 3]]) -> bool {
    let mut unique = Vec::new();
    for center in lab_centers {
        let lab = [
            center[0] as i32 as u8,
            center[1] as i32 as u8,
            center[2] as i32 as u8,
        ];
        let bgr = lab_to_bgr(lab);
        if unique_color(&bgr, &unique) {
            unique.push(bgr);
        } else {
            return true;
        }
    }
    false
}

pub(crate) fn quantize_cluster(
    input: &[[f32; 4]],
    max_cluster: usize,
    rng: &mut Rng,
) -> (Vec<[f32; 4]>, Vec<i32>) {
    let flattened = flatten_colors(input);
    let lab_image: Vec<[u8; 3]> = flattened.into_iter().map(bgr_to_lab).collect();
    let data: Vec<[f32; 3]> = lab_image
        .iter()
        .map(|color| {
            [
                f32::from(color[0]),
                f32::from(color[1]),
                f32::from(color[2]),
            ]
        })
        .collect();
    let mut cluster_limit = max_cluster;
    if !more_than_request(&lab_image, max_cluster) {
        cluster_limit = compute_num_colors(&lab_image);
    }
    let first = kmeans(&data, 1, rng);
    let mut best_score = first.compactness;
    let mut best_cluster = 1usize;
    if cluster_limit > 0 {
        for cur_cluster in 2..=cluster_limit {
            let current = kmeans(&data, cur_cluster, rng);
            if repeat_center(&current.centers) {
                break;
            }
            if current.compactness < best_score {
                best_cluster = cur_cluster;
                best_score = current.compactness;
            }
        }
    }
    let final_result = kmeans(&data, best_cluster, rng);
    let centers8: Vec<[u8; 3]> = final_result
        .centers
        .iter()
        .map(|center| {
            [
                center[0] as i32 as u8,
                center[1] as i32 as u8,
                center[2] as i32 as u8,
            ]
        })
        .collect();
    let results = centers8
        .into_iter()
        .map(|lab| {
            let bgr = lab_to_bgr(lab);
            [
                f32::from(bgr[0]) / 255.0,
                f32::from(bgr[1]) / 255.0,
                f32::from(bgr[2]) / 255.0,
                1.0,
            ]
        })
        .collect();
    (results, final_result.labels)
}

/// `ColorSpaceConvert.cpp:111-116` `RGB2Lab` (float XYZ, float outputs).
fn rgb_to_lab(color: [f32; 4]) -> [f32; 3] {
    let pivot_rgb = |value: f32| -> f32 {
        let value = f64::from(value);
        let linear = if value > 0.04045 {
            ((value + 0.055) / 1.055).powf(2.4)
        } else {
            value / 12.92
        };
        (linear * 100.0) as f32
    };
    let pivot_xyz = |value: f64| -> f64 {
        if value > 0.008856 {
            value.cbrt()
        } else {
            7.787 * value + 16.0 / 116.0
        }
    };
    let r = pivot_rgb(color[0]);
    let g = pivot_rgb(color[1]);
    let b = pivot_rgb(color[2]);
    let x = 0.412453_f32 * r + 0.357580_f32 * g + 0.180423_f32 * b;
    let y = 0.212671_f32 * r + 0.715160_f32 * g + 0.072169_f32 * b;
    let z = 0.019334_f32 * r + 0.119193_f32 * g + 0.950227_f32 * b;
    let fx = pivot_xyz(f64::from(x) / 95.047);
    let fy = pivot_xyz(f64::from(y) / 100.0);
    let fz = pivot_xyz(f64::from(z) / 108.883);
    [
        (116.0 * fy - 16.0) as f32,
        (500.0 * (fx - fy)) as f32,
        (200.0 * (fy - fz)) as f32,
    ]
}

/// `GuiColor.cpp:37-45` `calc_color_distance(RGBA, RGBA)` and `DeltaE76`
/// (`ColorSpaceConvert.cpp:240-243`).
pub(crate) fn calc_color_distance(left: [f32; 4], right: [f32; 4]) -> f32 {
    let left = rgb_to_lab(left);
    let right = rgb_to_lab(right);
    let dl = f64::from(left[0] - right[0]);
    let da = f64::from(left[1] - right[1]);
    let db = f64::from(left[2] - right[2]);
    (dl * dl + da * da + db * db).sqrt() as f32
}

/// `convert_obj_cluster_colors` (`OrcaSlicer.cpp:762-816`): appends cluster
/// colours to the shared palette and maps every input colour to a 1-based id.
pub(crate) fn convert_obj_cluster_colors(
    input_colors: &[[f32; 4]],
    all_colours: &mut Vec<[f32; 4]>,
    max_filament_count: usize,
    output_filament_ids: &mut Vec<u8>,
    rng: &mut Rng,
) {
    if input_colors.is_empty() {
        return;
    }
    let (cluster_colors, cluster_labels) = quantize_cluster(input_colors, max_filament_count, rng);
    let mut maps = vec![1_i32; cluster_colors.len()];
    let init_size = all_colours.len();
    for (index, &cluster) in cluster_colors.iter().enumerate() {
        if init_size + index < max_filament_count {
            all_colours.push(cluster);
            maps[index] = all_colours.len() as i32;
        } else {
            let mut distances = (0..max_filament_count)
                .map(|slot| (calc_color_distance(cluster, all_colours[slot]), slot + 1))
                .collect::<Vec<_>>();
            fixed_gcc_sort_by(&mut distances, |left, right| left.0 < right.0);
            maps[index] = distances[0].1 as i32;
        }
    }
    output_filament_ids.clear();
    output_filament_ids.extend(
        cluster_labels
            .into_iter()
            .map(|label| maps[label as usize] as u8),
    );
}

fn string_for_color(id: u8) -> String {
    let mut result = String::new();
    get_real_filament_id(id, &mut result);
    result
}

fn normalized(from: Point3d, to: Point3d) -> [f32; 3] {
    let delta = [
        (to.x - from.x) as f32,
        (to.y - from.y) as f32,
        (to.z - from.z) as f32,
    ];
    let squared = delta[0] * delta[0] + (delta[1] * delta[1] + delta[2] * delta[2]);
    if squared == 0.0 {
        return delta;
    }
    let length = squared.sqrt();
    [delta[0] / length, delta[1] / length, delta[2] / length]
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + (left[1] * right[1] + left[2] * right[2])
}

fn vertex_color_case(c0: u8, c1: u8, c2: u8) -> (u8, u8) {
    if c0 == c1 && c1 == c2 {
        (0, 0)
    } else if c0 != c1 && c1 != c2 && c0 != c2 {
        (1, 0)
    } else if c0 == c1 {
        (2, 2)
    } else if c1 == c2 {
        (2, 0)
    } else {
        (2, 1)
    }
}

fn vertex_string(ids: [u8; 3], positions: [Point3d; 3]) -> Option<String> {
    let results = [
        string_for_color(ids[0]),
        string_for_color(ids[1]),
        string_for_color(ids[2]),
    ];
    let (case, iso_index) = vertex_color_case(ids[0], ids[1], ids[2]);
    match case {
        0 => Some(results[0].clone()),
        1 => {
            let dir_0_1 = normalized(positions[0], positions[1]);
            let dir_0_2 = normalized(positions[0], positions[2]);
            let sita0 = dot(dir_0_1, dir_0_2).acos();
            let dir_1_0 = [-dir_0_1[0], -dir_0_1[1], -dir_0_1[2]];
            let dir_1_2 = normalized(positions[1], positions[2]);
            let sita1 = dot(dir_1_0, dir_1_2).acos();
            let sita2 = ((std::f64::consts::PI - f64::from(sita0)) - f64::from(sita1)) as f32;
            let sitas = [sita0, sita1, sita2];
            let mut max_index = 0;
            let mut max_sita = sitas[0];
            for (index, &sita) in sitas.iter().enumerate().skip(1) {
                if sita > max_sita {
                    max_sita = sita;
                    max_index = index;
                }
            }
            let mut result = format!("{}{}{}", results[0], results[1], results[2]);
            if max_index == 0 {
                result.push_str(&format!("{}{}5", results[1], results[2]));
                result.push('3');
            } else if max_index == 1 {
                result.push_str(&format!("{}{}9", results[0], results[2]));
                result.push('3');
            } else {
                result.push_str(&format!("{}{}1", results[1], results[0]));
                result.push('3');
            }
            Some(result)
        }
        2 => {
            let result = match iso_index {
                0 => format!("{}{}{}2", results[0], results[1], results[1]),
                1 => format!("{}{}{}6", results[1], results[0], results[0]),
                _ => format!("{}{}{}A", results[2], results[0], results[0]),
            };
            Some(result)
        }
        _ => None,
    }
}

/// `Model::obj_import_vertex_color_deal` (`Model.cpp:3306-3424`).
pub(crate) fn vertex_color_facets(
    vertex_filament_ids: &[u8],
    positions: &[Point3d],
    triangles: &[[u32; 3]],
) -> Option<(FacetsAnnotation, u8)> {
    if vertex_filament_ids.is_empty() || vertex_filament_ids.len() != positions.len() {
        return None;
    }
    let mut entries = Vec::new();
    for (face_index, face) in triangles.iter().enumerate() {
        let f0 = vertex_filament_ids[face[0] as usize];
        let f1 = vertex_filament_ids[face[1] as usize];
        let f2 = vertex_filament_ids[face[2] as usize];
        if f0 <= 1 && f1 <= 1 && f2 <= 2 {
            continue;
        }
        let triangle_positions = [
            positions[face[0] as usize],
            positions[face[1] as usize],
            positions[face[2] as usize],
        ];
        if let Some(text) = vertex_string([f0, f1, f2], triangle_positions) {
            entries.push((face_index, text));
        }
    }
    Some((
        FacetsAnnotation::from_triangle_strings(entries),
        vertex_filament_ids[0],
    ))
}

/// `Model::obj_import_face_color_deal` (`Model.cpp:3426-3456`).
pub(crate) fn face_color_facets(
    face_filament_ids: &[u8],
    triangles: &[[u32; 3]],
) -> Option<(FacetsAnnotation, u8)> {
    if face_filament_ids.is_empty() || face_filament_ids.len() != triangles.len() {
        return None;
    }
    let mut entries = Vec::new();
    for (face_index, &filament_id) in face_filament_ids.iter().enumerate() {
        if filament_id < 1 {
            continue;
        }
        entries.push((face_index, string_for_color(filament_id)));
    }
    Some((
        FacetsAnnotation::from_triangle_strings(entries),
        face_filament_ids[0],
    ))
}
