use super::{
    BrimPoint, Request, Rng, Scene, Volume, box_mesh, identity, multiply, ring_mesh, rotation_x,
    rotation_y, rotation_z, scaling, translation,
};

fn random_polygon(rng: &mut Rng, kind: usize) -> Vec<[i64; 2]> {
    let scale = 1_000_000.0_f64;
    let mut points = Vec::new();
    match kind % 4 {
        0 => {
            // Convex-ish n-gon around a random centre.
            let n = 3 + (rng.next() % 7) as usize;
            let radius = rng.range(0.2, 12.0) * scale;
            let offset_x = rng.range(-5000.0, 5000.0);
            let offset_y = rng.range(-5000.0, 5000.0);
            let start = rng.range(0.0, std::f64::consts::TAU);
            for i in 0..n {
                let angle = start + std::f64::consts::TAU * i as f64 / n as f64;
                let wobble = rng.range(0.35, 1.0);
                points.push([
                    (offset_x + radius * wobble * angle.cos()).round() as i64,
                    (offset_y + radius * wobble * angle.sin()).round() as i64,
                ]);
            }
        }
        1 => {
            // L-shaped concave polygon, possibly very thin.
            let w = rng.range(0.08, 8.0) * scale;
            let h = rng.range(0.08, 8.0) * scale;
            let arm = rng.range(0.08, 0.7);
            points = vec![
                [0, 0],
                [(w * arm) as i64, 0],
                [(w * arm) as i64, (h * arm) as i64],
                [w as i64, (h * arm) as i64],
                [w as i64, h as i64],
                [0, h as i64],
            ];
            if rng.next().is_multiple_of(3) {
                points.reverse();
            }
        }
        2 => {
            // Thin wall / long needle triangle or rectangle.
            let length = rng.range(1.0, 30.0) * scale;
            let thickness = rng.range(0.02, 0.5) * scale;
            let angle = rng.range(0.0, std::f64::consts::TAU);
            let (sin, cos) = angle.sin_cos();
            let corners = [
                (0.0, 0.0),
                (length, 0.0),
                (length, thickness),
                (0.0, thickness),
            ];
            for (x, y) in corners {
                points.push([
                    (x * cos - y * sin).round() as i64,
                    (x * sin + y * cos).round() as i64,
                ]);
            }
            if rng.next().is_multiple_of(4) {
                points.truncate(3);
            }
        }
        _ => {
            // Star-like concave polygon with occasional repeated/collinear vertices.
            let n = 5 + (rng.next() % 9) as usize;
            let outer = rng.range(1.0, 15.0) * scale;
            let inner = outer * rng.range(0.15, 0.8);
            for i in 0..n {
                let angle = std::f64::consts::TAU * i as f64 / n as f64;
                let radius = if i.is_multiple_of(2) { outer } else { inner };
                points.push([
                    (radius * angle.cos()).round() as i64,
                    (radius * angle.sin()) as i64,
                ]);
            }
            if rng.next().is_multiple_of(3) && points.len() > 3 {
                let duplicate = points[0];
                points.insert(2, duplicate);
            }
        }
    }
    if points.is_empty() {
        points.push([0, 0]);
    }
    points
}

fn random_requests(rng: &mut Rng) -> Vec<Request> {
    let detection_choices = [0.0_f32, 0.01, 0.1, 0.5, 1.0, 2.5, 100.0];
    let angle_choices = [1.0_f32, 30.0, 45.0, 90.0, 125.0, 179.0, 180.0];
    let count = 2 + (rng.next() % 3) as usize;
    (0..count)
        .map(|_| {
            let shape = rng.next() as usize;
            Request {
                polygon: random_polygon(rng, shape),
                detection_radius: if rng.next().is_multiple_of(5) {
                    detection_choices[(rng.next() as usize) % detection_choices.len()]
                } else {
                    rng.range(0.0, 3.0) as f32
                },
                max_angle: angle_choices[(rng.next() as usize) % angle_choices.len()],
                is_outer: rng.next().is_multiple_of(2),
            }
        })
        .collect()
}

fn random_point(rng: &mut Rng, index: usize) -> BrimPoint {
    let radius = match index % 11 {
        0 => 0.1,
        1 => 100.0,
        _ => match rng.next() % 6 {
            0 => rng.range(0.1, 0.6) as f32,
            1 => rng.range(0.6, 2.0) as f32,
            2 => rng.range(2.0, 6.0) as f32,
            3 => rng.range(6.0, 20.0) as f32,
            4 => 0.1,
            _ => 100.0,
        },
    };
    BrimPoint {
        position: [
            rng.range(-14.0, 14.0) as f32,
            rng.range(-14.0, 14.0) as f32,
            rng.range(-3.0, 4.0) as f32,
        ],
        head_front_radius: radius,
    }
}

pub(super) fn scene(rng: &mut Rng, index: usize) -> Scene {
    let kind = index % 10;
    let mut instance = identity();
    let mut volumes = Vec::new();
    let category = match kind {
        0 => "ring-hole",
        1 => "thin-wall",
        2 => "two-volumes",
        3 => "negative-volume",
        4 => "rotation",
        5 => "mirror",
        6 => "unequal-scale",
        7 => "above-first-layer",
        8 => "ear-chain",
        _ => "mixed-tilt-negative",
    };
    let mut points = Vec::new();
    match kind {
        0 => {
            let outer = rng.range(3.0, 9.0);
            let inner = outer * rng.range(0.15, 0.8);
            volumes.push(Volume {
                kind: "part",
                mesh: ring_mesh(outer, inner, rng.range(0.5, 4.0), 12),
                volume_transform: identity(),
            });
        }
        1 => {
            if rng.next().is_multiple_of(2) {
                volumes.push(Volume {
                    kind: "part",
                    mesh: ring_mesh(rng.range(5.0, 10.0), rng.range(4.4, 4.95), 2.0, 16),
                    volume_transform: identity(),
                });
            } else {
                let x = rng.range(4.0, 9.0);
                volumes.push(Volume {
                    kind: "part",
                    mesh: box_mesh(
                        (-x, x),
                        (-rng.range(0.06, 0.35), rng.range(0.06, 0.35)),
                        (0.0, 2.0),
                    ),
                    volume_transform: identity(),
                });
            }
        }
        2 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-4.0, 2.0), (-3.0, 3.0), (0.0, 2.0)),
                volume_transform: identity(),
            });
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((1.0, 6.0), (-2.0, 4.0), (0.0, 2.0)),
                volume_transform: translation(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), 0.0),
            });
        }
        3 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-6.0, 6.0), (-6.0, 6.0), (0.0, 2.0)),
                volume_transform: identity(),
            });
            volumes.push(Volume {
                kind: "negative",
                mesh: ring_mesh(2.5, 0.5, 2.0, 10),
                volume_transform: identity(),
            });
        }
        4 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-5.0, 5.0), (-2.5, 2.5), (0.0, 2.0)),
                volume_transform: identity(),
            });
            instance = multiply(
                translation(
                    rng.range(-3.0, 3.0),
                    rng.range(-3.0, 3.0),
                    rng.range(0.0, 1.0),
                ),
                rotation_z(rng.range(0.0, std::f64::consts::TAU)),
            );
        }
        5 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-5.0, 5.0), (-2.0, 2.0), (0.0, 2.0)),
                volume_transform: identity(),
            });
            instance = multiply(
                rotation_z(rng.range(0.0, std::f64::consts::TAU)),
                scaling(
                    -rng.range(0.6, 1.7),
                    rng.range(0.6, 1.7),
                    rng.range(0.7, 1.5),
                ),
            );
        }
        6 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-4.0, 4.0), (-3.0, 3.0), (0.0, 2.0)),
                volume_transform: identity(),
            });
            instance = multiply(
                rotation_z(rng.range(0.0, std::f64::consts::TAU)),
                scaling(
                    rng.range(0.3, 2.8),
                    rng.range(0.3, 2.8),
                    rng.range(0.4, 2.0),
                ),
            );
        }
        7 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-4.0, 4.0), (-4.0, 4.0), (0.0, 2.0)),
                volume_transform: translation(0.0, 0.0, rng.range(1.0, 5.0)),
            });
            points.push(BrimPoint {
                position: [
                    rng.range(-3.0, 3.0) as f32,
                    rng.range(-3.0, 3.0) as f32,
                    0.0,
                ],
                head_front_radius: 2.0,
            });
        }
        8 => {
            volumes.push(Volume {
                kind: "part",
                mesh: box_mesh((-5.0, 5.0), (-5.0, 5.0), (0.0, 2.0)),
                volume_transform: identity(),
            });
            let step = rng.range(3.8, 5.2);
            points.push(BrimPoint {
                position: [5.8, 0.0, 0.0],
                head_front_radius: 3.0,
            });
            let mut x = 5.8;
            for _ in 0..4 {
                x += step;
                points.push(BrimPoint {
                    position: [x as f32, 0.0, 0.0],
                    head_front_radius: 3.0,
                });
            }
            points.push(BrimPoint {
                position: [300.0, 300.0, 0.0],
                head_front_radius: 0.1,
            });
        }
        _ => {
            volumes.push(Volume {
                kind: "part",
                mesh: ring_mesh(
                    rng.range(5.0, 9.0),
                    rng.range(1.0, 3.5),
                    rng.range(0.8, 3.0),
                    10,
                ),
                volume_transform: identity(),
            });
            volumes.push(Volume {
                kind: "negative",
                mesh: box_mesh((-1.2, 1.2), (-1.2, 1.2), (0.0, 2.0)),
                volume_transform: translation(rng.range(-2.5, 2.5), rng.range(-2.5, 2.5), 0.0),
            });
            volumes.push(Volume {
                kind: rng.pick_kind(),
                mesh: box_mesh((-1.0, 1.0), (-1.0, 1.0), (0.0, 1.0)),
                volume_transform: translation(rng.range(-3.0, 3.0), rng.range(-3.0, 3.0), 0.0),
            });
            instance = multiply(
                translation(
                    rng.range(-2.0, 2.0),
                    rng.range(-2.0, 2.0),
                    rng.range(0.0, 1.0),
                ),
                multiply(
                    rotation_z(rng.range(0.0, std::f64::consts::TAU)),
                    multiply(
                        rotation_x(rng.range(-0.5, 0.5)),
                        multiply(
                            rotation_y(rng.range(-0.5, 0.5)),
                            scaling(
                                rng.range(0.5, 1.7),
                                rng.range(0.5, 1.7),
                                rng.range(0.6, 1.5),
                            ),
                        ),
                    ),
                ),
            );
        }
    }

    if kind != 7 && kind != 8 {
        let count = if index.is_multiple_of(13) {
            0
        } else {
            1 + (rng.next() % 7) as usize
        };
        for i in 0..count {
            let point = random_point(rng, index + i);
            points.push(point);
        }
        if !points.is_empty() && rng.next().is_multiple_of(7) {
            let duplicate = points[0];
            let mut duplicate = duplicate;
            duplicate.head_front_radius += 1e-5;
            points.push(duplicate);
        }
    }
    if index.is_multiple_of(17) {
        points.push(BrimPoint {
            position: [
                rng.range(-2.0, 2.0) as f32,
                rng.range(-2.0, 2.0) as f32,
                0.0,
            ],
            head_front_radius: 0.1,
        });
        points.push(BrimPoint {
            position: [
                rng.range(-2.0, 2.0) as f32,
                rng.range(-2.0, 2.0) as f32,
                0.0,
            ],
            head_front_radius: 100.0,
        });
    }
    let requests = random_requests(rng);
    Scene {
        category,
        instance,
        volumes,
        points,
        requests,
    }
}

trait RngPick {
    fn pick_kind(&mut self) -> &'static str;
}
impl RngPick for Rng {
    fn pick_kind(&mut self) -> &'static str {
        ["modifier", "support_blocker", "support_enforcer"][(self.next() as usize) % 3]
    }
}
