use super::angles::{angle_edge_edge, angle_edge_plane, angle_plane_plane};
use super::circle_distance::circle_circle;
use super::ops::{Hyperplane3, Line3, get_orthogonal};
use super::types::{
    DistAndPoints, EPSILON, MeasurementResult, SurfaceFeature, SurfaceFeatureType, Vec3,
};

fn point_edge(point: Vec3, e: (Vec3, Vec3)) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (s, end) = e;
    let line = Line3::through(s, end);
    let dist_inf = line.distance(point);
    let proj = line.projection(point);
    let len_sq = end.minus(s).squared_norm();
    let dist_start_sq = proj.minus(s).squared_norm();
    let dist_end_sq = proj.minus(end).squared_norm();
    if dist_start_sq < len_sq && dist_end_sq < len_sq {
        result.distance_strict = Some(DistAndPoints::new(dist_inf, point, proj));
    } else {
        let s_is_closer = dist_start_sq < dist_end_sq;
        let min_sq = dist_start_sq.min(dist_end_sq);
        result.distance_strict = Some(DistAndPoints::new(
            (min_sq + dist_inf * dist_inf).sqrt(),
            point,
            if s_is_closer { s } else { end },
        ));
    }
    result.distance_infinite = Some(DistAndPoints::new(dist_inf, point, proj));
    result
}

fn point_circle(
    point: Vec3,
    circle: &SurfaceFeature,
    deal_circle_result: bool,
) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (c, radius, n) = circle.get_circle();
    let circle_plane = Hyperplane3::new(n, c);
    let proj = circle_plane.projection(point);
    if proj.is_approx(c) {
        let p_on_circle = c.plus(get_orthogonal(n, true).scale(radius));
        result.distance_strict = Some(DistAndPoints::new(radius, c, p_on_circle));
    } else if !deal_circle_result {
        let proj_dist = proj.minus(c).norm();
        let diff = proj_dist - radius;
        let dist = (diff * diff + point.minus(proj).squared_norm()).sqrt();
        let p_on_circle = c.plus(proj.minus(c).normalized().scale(radius));
        result.distance_strict = Some(DistAndPoints::new(dist, point, p_on_circle));
    } else {
        let dist = point.minus(c).norm();
        result.distance_strict = Some(DistAndPoints::new(dist, point, c));
    }
    result
}

fn point_plane(point: Vec3, plane: &SurfaceFeature) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (_idx, normal, pt) = plane.get_plane();
    let plane = Hyperplane3::new(normal, pt);
    result.distance_infinite = Some(DistAndPoints::new(
        plane.abs_distance(point),
        point,
        plane.projection(point),
    ));
    result
}

fn edge_edge(
    e1: (Vec3, Vec3),
    e2: (Vec3, Vec3),
    f1: &SurfaceFeature,
    f2: &SurfaceFeature,
) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let mut distances: Vec<DistAndPoints> = Vec::new();
    let add_point_edge_distance = |v: Vec3, e: (Vec3, Vec3), distances: &mut Vec<DistAndPoints>| {
        let res = get_measurement(
            &SurfaceFeature::point(v),
            &SurfaceFeature::edge(e.0, e.1, None),
            false,
        );
        let strict = res.distance_strict.unwrap();
        let distance = strict.dist;
        let v2 = strict.to;
        let e1e2 = e.1.minus(e.0);
        let e1v2 = v2.minus(e.0);
        if e1v2.dot(e1e2) >= 0.0 && e1v2.norm() < e1e2.norm() {
            distances.push(DistAndPoints::new(distance, v, v2));
        }
    };
    distances.push(DistAndPoints::new(e2.0.minus(e1.0).norm(), e1.0, e2.0));
    distances.push(DistAndPoints::new(e2.1.minus(e1.0).norm(), e1.0, e2.1));
    distances.push(DistAndPoints::new(e2.0.minus(e1.1).norm(), e1.1, e2.0));
    distances.push(DistAndPoints::new(e2.1.minus(e1.1).norm(), e1.1, e2.1));
    add_point_edge_distance(e1.0, e2, &mut distances);
    add_point_edge_distance(e1.1, e2, &mut distances);
    add_point_edge_distance(e2.0, e1, &mut distances);
    add_point_edge_distance(e2.1, e1, &mut distances);
    let it = distances
        .iter()
        .cloned()
        .min_by(|a, b| {
            a.dist
                .partial_cmp(&b.dist)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap();
    result.distance_infinite = Some(it);
    result.angle = Some(angle_edge_edge(f1.get_edge(), f2.get_edge()));
    result
}

fn edge_circle(
    edge: (Vec3, Vec3),
    circle: &SurfaceFeature,
    deal_circle_result: bool,
) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (center, _radius, _normal) = circle.get_circle();
    let e1e2 = edge.1.minus(edge.0);
    let e1e2_unit = e1e2.normalized();
    let mut distances: Vec<DistAndPoints> = Vec::new();
    distances.push(
        get_measurement(&SurfaceFeature::point(edge.0), circle, false)
            .distance_strict
            .unwrap(),
    );
    distances.push(
        get_measurement(&SurfaceFeature::point(edge.1), circle, false)
            .distance_strict
            .unwrap(),
    );
    let plane = Hyperplane3::new(e1e2_unit, center);
    let line = Line3::through(edge.0, edge.1);
    let inter = line.intersection_point(&plane);
    let e1inter = inter.minus(edge.0);
    if e1inter.dot(e1e2) >= 0.0 && e1inter.norm() < e1e2.norm() {
        distances.push(
            get_measurement(&SurfaceFeature::point(inter), circle, false)
                .distance_strict
                .unwrap(),
        );
    }
    let it = distances
        .iter()
        .cloned()
        .min_by(|a, b| {
            a.dist
                .partial_cmp(&b.dist)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap();
    if !deal_circle_result {
        result.distance_infinite = Some(DistAndPoints::new(it.dist, it.from, it.to));
    } else {
        let dist = it.from.minus(center).norm();
        result.distance_infinite = Some(DistAndPoints::new(dist, it.from, center));
    }
    result
}

fn edge_plane(edge: (Vec3, Vec3), plane: &SurfaceFeature) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (from, to) = edge;
    let (_idx, normal, origin) = plane.get_plane();
    let edge_unit = to.minus(from).normalized();
    if super::types::are_perpendicular_vec(edge_unit, normal) {
        let plane = Hyperplane3::new(normal, origin);
        let distances = [
            DistAndPoints::new(plane.abs_distance(from), from, plane.projection(from)),
            DistAndPoints::new(plane.abs_distance(to), to, plane.projection(to)),
        ];
        let it = distances
            .iter()
            .cloned()
            .min_by(|a, b| {
                a.dist
                    .partial_cmp(&b.dist)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap();
        result.distance_infinite = Some(it);
    } else {
        let other = SurfaceFeature::edge(from, to, None);
        result.distance_infinite =
            min_plane_edge_distance(plane.world_plane_features.as_deref(), &other);
    }
    result.angle = Some(angle_edge_plane(edge, plane.get_plane()));
    result
}

fn circle_plane(circle: &SurfaceFeature, plane: &SurfaceFeature) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let (center, _radius, normal1) = circle.get_circle();
    let (_idx2, normal2, origin2) = plane.get_plane();
    let coplanar = super::types::are_parallel_vec(normal1, normal2)
        && Hyperplane3::new(normal1, center).abs_distance(origin2) < EPSILON;
    if !coplanar {
        let found = min_plane_edge_distance(plane.world_plane_features.as_deref(), circle);
        result.distance_infinite = Some(found.unwrap_or_else(|| {
            let plane_h = Hyperplane3::new(normal2, origin2);
            DistAndPoints::new(
                plane_h.abs_distance(center),
                center,
                plane_h.projection(center),
            )
        }));
    } else {
        result.distance_strict = Some(DistAndPoints::new(0.0, center, origin2));
    }
    result
}

pub fn get_measurement(
    a: &SurfaceFeature,
    b: &SurfaceFeature,
    deal_circle_result: bool,
) -> MeasurementResult {
    let swap = a.get_type().as_i32() > b.get_type().as_i32();
    let (f1, f2) = if swap { (b, a) } else { (a, b) };
    let mut result = MeasurementResult::default();
    use SurfaceFeatureType::*;
    if f1.get_type() == Point {
        match f2.get_type() {
            Point => {
                let diff = f2.get_point().minus(f1.get_point());
                result.distance_strict = Some(DistAndPoints::new(
                    diff.norm(),
                    f1.get_point(),
                    f2.get_point(),
                ));
                result.distance_xyz = Some(diff);
            }
            Edge => result = point_edge(f1.get_point(), f2.get_edge()),
            Circle => result = point_circle(f1.get_point(), f2, deal_circle_result),
            Plane => result = point_plane(f1.get_point(), f2),
            Undef => {}
        }
    } else if f1.get_type() == Edge {
        match f2.get_type() {
            Edge => result = edge_edge(f1.get_edge(), f2.get_edge(), f1, f2),
            Circle => result = edge_circle(f1.get_edge(), f2, deal_circle_result),
            Plane => result = edge_plane(f1.get_edge(), f2),
            _ => {}
        }
    } else if f1.get_type() == Circle {
        match f2.get_type() {
            Circle => {
                let (c0, r0, n0) = f1.get_circle();
                let (c1, r1, n1) = f2.get_circle();
                result = circle_circle((c0, r0, n0), (c1, r1, n1), deal_circle_result);
            }
            Plane => result = circle_plane(f1, f2),
            _ => {}
        }
    } else if f1.get_type() == Plane {
        let (_idx1, normal1, pt1) = f1.get_plane();
        let (_idx2, normal2, pt2) = f2.get_plane();
        if super::types::are_parallel_vec(normal1, normal2) {
            let plane = Hyperplane3::new(normal2, pt2);
            result.distance_infinite = Some(DistAndPoints::new(
                plane.abs_distance(pt1),
                pt1,
                plane.projection(pt1),
            ));
        } else {
            result.angle = Some(angle_plane_plane(f1.get_plane(), f2.get_plane()));
        }
    }
    if swap {
        if let Some(d) = &mut result.distance_infinite {
            d.swap_endpoints();
        }
        if let Some(d) = &mut result.distance_strict {
            d.swap_endpoints();
        }
    }
    result
}

pub fn can_set_xyz_distance(a: &SurfaceFeature, b: &SurfaceFeature) -> bool {
    let swap = a.get_type().as_i32() > b.get_type().as_i32();
    let (f1, f2) = if swap { (b, a) } else { (a, b) };
    use SurfaceFeatureType::*;
    matches!(
        (f1.get_type(), f2.get_type()),
        (Point, Point) | (Circle, Circle)
    )
}

fn min_plane_edge_distance(
    plane_features: Option<&Vec<SurfaceFeature>>,
    other: &SurfaceFeature,
) -> Option<DistAndPoints> {
    let features = plane_features?;
    let mut distances: Vec<DistAndPoints> = Vec::new();
    for sf in features.iter() {
        if sf.get_type() != SurfaceFeatureType::Edge {
            continue;
        }
        let m = get_measurement(sf, other, false);
        distances.push(m.distance_infinite?);
    }
    distances.into_iter().min_by(|a, b| {
        a.dist
            .partial_cmp(&b.dist)
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}
