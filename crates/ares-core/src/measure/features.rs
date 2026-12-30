use super::circle::get_center_and_radius;
use super::planes::Measuring;
use super::types::{EPSILON, SurfaceFeature, SurfaceFeatureType, Vec3};
use crate::Transform3d;
use std::f64::consts::PI;

const FEATURE_HOVER_LIMIT: f64 = 0.5;

fn is_approx(a: f64, b: f64, precision: f64) -> bool {
    (a - b).abs() < precision
}

fn is_approx_vec(a: Vec3, b: Vec3) -> bool {
    (a.0[0] - b.0[0]).abs() < EPSILON
        && (a.0[1] - b.0[1]).abs() < EPSILON
        && (a.0[2] - b.0[2]).abs() < EPSILON
}

pub fn ensure_features(measuring: &mut Measuring<'_>, plane_index: usize) {
    if measuring.surface_features[plane_index].is_some() {
        return;
    }
    let normal = measuring.plane_normal(plane_index);
    let borders = measuring.plane_borders(plane_index);
    let features = extract_features(&borders, normal, plane_index);
    measuring.surface_features[plane_index] = Some(features.into_boxed_slice());
}

fn extract_features(borders: &[&[Vec3]], normal: Vec3, plane_index: usize) -> Vec<SurfaceFeature> {
    let q = super::ops::plane_to_z(normal);
    let mut plane_features = Vec::new();
    for border in borders {
        let border = *border;
        if border.len() <= 1 {
            continue;
        }
        if let Some(features) = whole_border_features(border, normal, q) {
            plane_features.extend(features);
            continue;
        }
        plane_features.extend(complex_border_features(border, normal, q));
    }
    let mut cog = Vec3::ZERO;
    let mut counter = 0_usize;
    for border in borders {
        for &point in *border {
            cog = cog.plus(point);
            counter += 1;
        }
    }
    let cog = if counter == 0 {
        cog.div_by(0.0)
    } else {
        cog.div_by(counter as f64)
    };
    plane_features.push(SurfaceFeature::plane(normal, cog, plane_index));
    plane_features
}

fn whole_border_features(
    border: &[Vec3],
    normal: Vec3,
    q: super::ops::Quaternion,
) -> Option<Vec<SurfaceFeature>> {
    if border.len() <= 4 {
        return None;
    }
    let (center, radius, err) = get_center_and_radius(border, q);
    if err >= 0.05 {
        return None;
    }
    let border_len = border.len();
    let is_polygon = border_len > 4 && border_len <= 8;
    let lengths_match = (2..border_len).all(|i| {
        let prev = border[i].minus(border[i - 1]).squared_norm();
        let prev2 = border[i - 1].minus(border[i - 2]).squared_norm();
        is_approx(prev, prev2, 0.01)
    });
    if !lengths_match || !(is_polygon || border_len > 8) {
        return None;
    }
    if !is_polygon {
        return Some(vec![SurfaceFeature::circle(center, normal, radius)]);
    }
    let mut features = Vec::with_capacity(border_len);
    for j in 0..border_len {
        let from = border[if j == 0 { border_len - 1 } else { j - 1 }];
        let to = border[j];
        features.push(SurfaceFeature::edge(from, to, Some(center)));
    }
    Some(features)
}

fn offset_to_index(len: i32, idx: i32, offset: i32) -> i32 {
    let mut out = idx + offset;
    if out >= len {
        out -= len;
    } else if out < 0 {
        out += len;
    }
    out
}

fn vertex_angle(border: &[Vec3], normal: Vec3, i: usize) -> f64 {
    let len = border.len();
    let prev = if i == 0 { len - 1 } else { i - 1 };
    let next = if i == len - 1 { 0 } else { i + 1 };
    let v2 = border[i].minus(border[prev]);
    let v1 = border[next].minus(border[i]);
    let mut angle = (-normal.dot(v1.cross(v2))).atan2(-v1.dot(v2)) + PI;
    if angle > PI {
        angle = 2.0 * PI - angle;
    }
    angle
}

fn border_angles_lengths(border: &[Vec3], normal: Vec3) -> (Vec<f64>, Vec<f64>, i32) {
    let mut angles = Vec::with_capacity(border.len());
    let mut lengths = Vec::with_capacity(border.len());
    let mut first_different_angle_idx = 0_i32;
    for i in 0..border.len() {
        let prev = if i == 0 { border.len() - 1 } else { i - 1 };
        angles.push(vertex_angle(border, normal, i));
        lengths.push(border[i].minus(border[prev]).norm());
        if first_different_angle_idx == 0
            && angles.len() > 1
            && !is_approx(angles[angles.len() - 1], angles[angles.len() - 2], 0.01)
        {
            first_different_angle_idx = (angles.len() - 1) as i32;
        }
    }
    (angles, lengths, first_different_angle_idx)
}

fn circle_segment(
    single_circle: &[Vec3],
    single_circle_length: f64,
    q: super::ops::Quaternion,
    normal: Vec3,
) -> Option<SurfaceFeature> {
    if single_circle.len() < 5 {
        return None;
    }
    let (center, radius, err) = get_center_and_radius(single_circle, q);
    if err >= 0.05 {
        return None;
    }
    if single_circle_length / radius <= 0.9 * PI / 2.0 {
        return None;
    }
    Some(SurfaceFeature::circle(center, normal, radius))
}

fn equal_internal_lengths(lengths: &[f64], start_idx: i32, i: i32, n: i32) -> bool {
    let mut j = offset_to_index(n, start_idx, 3);
    while j != i {
        let prev = offset_to_index(n, j, -1);
        if !is_approx(lengths[prev as usize], lengths[j as usize], 0.01) {
            return false;
        }
        j = offset_to_index(n, j, 1);
    }
    true
}

struct SegmentSearch {
    circles: Vec<SurfaceFeature>,
    circles_idxs: Vec<(i32, i32)>,
}

fn find_circle_segments(
    border: &[Vec3],
    angles: &[f64],
    lengths: &[f64],
    first_different_angle_idx: i32,
    (normal, q): (Vec3, super::ops::Quaternion),
) -> SegmentSearch {
    let n = border.len() as i32;
    let mut start_idx = -1_i32;
    let mut circle = false;
    let mut first_iter = true;
    let mut circles = Vec::new();
    let mut circles_idxs = Vec::new();
    let mut single_circle: Vec<Vec3> = Vec::new();
    let mut single_circle_length = 0.0;
    let first_pt_idx = offset_to_index(n, first_different_angle_idx, 1);
    let mut i = first_pt_idx;
    while i != first_pt_idx || first_iter {
        let prev_i = offset_to_index(n, i, -1);
        let is_circle_vertex = is_approx(angles[i as usize], angles[prev_i as usize], 0.01)
            && i != offset_to_index(n, first_pt_idx, -1)
            && i != start_idx;
        if is_circle_vertex {
            if !circle {
                circle = true;
                single_circle.clear();
                single_circle_length = 0.0;
                start_idx = offset_to_index(n, i, -2);
                single_circle.push(border[start_idx as usize]);
                single_circle.push(border[offset_to_index(n, start_idx, 1) as usize]);
                single_circle_length += lengths[prev_i as usize];
            }
            single_circle.push(border[i as usize]);
            single_circle_length += lengths[i as usize];
            first_iter = false;
            i = offset_to_index(n, i, 1);
            continue;
        }
        if circle && single_circle.len() >= 5 {
            single_circle.push(border[i as usize]);
            single_circle_length += lengths[i as usize];
            if equal_internal_lengths(lengths, start_idx, i, n)
                && let Some(feature) =
                    circle_segment(&single_circle, single_circle_length, q, normal)
            {
                circles_idxs.push((start_idx, i));
                circles.push(feature);
            }
        }
        circle = false;
        first_iter = false;
        i = offset_to_index(n, i, 1);
    }
    SegmentSearch {
        circles,
        circles_idxs,
    }
}

fn border_edges(border: &[Vec3], circles_idxs: &[(i32, i32)]) -> Vec<SurfaceFeature> {
    let n = border.len() as i32;
    let mut edges = Vec::new();
    if circles_idxs.is_empty() {
        for idx in 1..border.len() {
            edges.push(SurfaceFeature::edge(border[idx - 1], border[idx], None));
        }
        edges.push(SurfaceFeature::edge(
            border[0],
            border[border.len() - 1],
            None,
        ));
        return edges;
    }
    if circles_idxs.len() == 1 && circles_idxs[0].0 == circles_idxs[0].1 {
        return edges;
    }
    let mut idx = circles_idxs[0].1;
    let mut circle_idx = 1;
    loop {
        idx = offset_to_index(n, idx, 1);
        edges.push(SurfaceFeature::edge(
            border[offset_to_index(n, idx, -1) as usize],
            border[idx as usize],
            None,
        ));
        if circle_idx < circles_idxs.len() && idx == circles_idxs[circle_idx].0 {
            idx = circles_idxs[circle_idx].1;
            circle_idx += 1;
        }
        if idx == circles_idxs[0].0 {
            break;
        }
    }
    edges
}

fn merge_edges(edges: &mut Vec<SurfaceFeature>) {
    for idx in (0..edges.len()).rev() {
        let prev = if idx == 0 { edges.len() - 1 } else { idx - 1 };
        let (first_start, first_end) = edges[prev].get_edge();
        let (second_start, second_end) = edges[idx].get_edge();
        let same_direction = super::types::edge_direction(first_start, first_end)
            .dot(super::types::edge_direction(second_start, second_end));
        if is_approx_vec(first_end, second_start) && is_approx(same_direction, 1.0, EPSILON) {
            edges[prev] = SurfaceFeature::edge(first_start, second_end, None);
            edges.remove(idx);
        }
    }
}

fn complex_border_features(
    border: &[Vec3],
    normal: Vec3,
    q: super::ops::Quaternion,
) -> Vec<SurfaceFeature> {
    let (angles, lengths, first_different_angle_idx) = border_angles_lengths(border, normal);
    let search = find_circle_segments(
        border,
        &angles,
        &lengths,
        first_different_angle_idx,
        (normal, q),
    );
    let mut edges = border_edges(border, &search.circles_idxs);
    merge_edges(&mut edges);
    let mut features = search.circles;
    features.extend(edges);
    features
}

fn hover_strict_distance(feature: &SurfaceFeature, point: Vec3) -> Option<f64> {
    let point_sf = SurfaceFeature::point(point);
    super::distance::get_measurement(feature, &point_sf, false)
        .distance_strict
        .map(|strict| strict.dist)
}

fn closest_hover_feature(features: &[SurfaceFeature], point: Vec3) -> Option<usize> {
    let mut closest = None;
    let mut min_dist = f64::MAX;
    for (i, feature) in features.iter().enumerate().take(features.len() - 1) {
        let Some(dist) = hover_strict_distance(feature, point) else {
            continue;
        };
        if dist < FEATURE_HOVER_LIMIT && dist < min_dist {
            min_dist = dist;
            closest = Some(i);
        }
    }
    closest
}

fn promote_endpoint(
    feature: &SurfaceFeature,
    point: Vec3,
    world_tran: Transform3d,
) -> Option<SurfaceFeature> {
    if feature.get_type() != SurfaceFeatureType::Edge {
        return None;
    }
    let (sp, ep) = feature.get_edge();
    let len_sq = ep.minus(sp).squared_norm();
    let limit_sq = (0.025_f64 * 0.025).max((0.5_f64 * 0.5).min(0.1 * 0.1 * len_sq));
    let target = if point.minus(sp).squared_norm() < limit_sq {
        sp
    } else if point.minus(ep).squared_norm() < limit_sq {
        ep
    } else {
        return None;
    };
    let mut local_f = SurfaceFeature::point(target);
    local_f.translate_transform(world_tran);
    Some(local_f)
}

pub fn get_feature(
    measuring: &mut Measuring<'_>,
    face_idx: usize,
    point: Vec3,
    world_tran: Transform3d,
    only_select_plane: bool,
) -> Option<SurfaceFeature> {
    if face_idx >= measuring.face_to_plane.len() {
        return None;
    }
    let plane_id = measuring.face_to_plane[face_idx] as usize;
    ensure_features(measuring, plane_id);
    let features = measuring.surface_features[plane_id].as_deref().unwrap();
    if !only_select_plane && let Some(idx) = closest_hover_feature(features, point) {
        if let Some(promoted) = promote_endpoint(&features[idx], point, world_tran) {
            return Some(promoted);
        }
        let mut f_tran = features[idx].clone();
        f_tran.translate_transform(world_tran);
        return Some(f_tran);
    }
    let mut f_tran = features.last().unwrap().clone();
    f_tran.translate_transform(world_tran);
    Some(f_tran)
}
