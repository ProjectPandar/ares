use crate::project_slice::seam_placement::mesh::Triangle;

use super::*;
mod reference;
use reference::*;

struct Generator(u64);

impl Generator {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) as u32
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        let span = (high - low + 1) as u32;
        low + i64::from(self.next_u32() % span)
    }

    fn coordinate(&mut self, low: i64, high: i64) -> f32 {
        self.between(low, high) as f32
    }
}

fn check_mesh(mesh: &TriangleMesh, rays: &[(Vec3, Vec3)], points: &[(Vec3, f32)], label: &str) {
    let bvh = TriangleBvh::new(mesh);
    let rank_order = reference_rank_order(&mesh.triangles);
    for &(origin, direction) in rays {
        let expected = ref_first_hit(&mesh.triangles, &rank_order, origin, direction);
        let actual = bvh.first_hit(mesh, origin, direction);
        assert_eq!(
            actual, expected,
            "{label}: first_hit origin={origin:?} direction={direction:?}"
        );
        let mut hits = Vec::new();
        bvh.all_hits(mesh, origin, direction, &mut hits);
        let expected_hits = ref_all_hits(&mesh.triangles, &rank_order, origin, direction);
        assert_eq!(
            hits.len(),
            expected_hits.len(),
            "{label}: all_hits count origin={origin:?} direction={direction:?}"
        );
        for (actual, expected) in hits.iter().zip(expected_hits.iter()) {
            assert_eq!(
                (actual.triangle, actual.distance.to_bits()),
                (expected.0, expected.1.to_bits()),
                "{label}: all_hits origin={origin:?} direction={direction:?}"
            );
        }
    }
    for &(point, radius) in points {
        assert_eq!(
            bvh.any_in_radius(mesh, point, radius),
            ref_any_in_radius(&mesh.triangles, point, radius),
            "{label}: any_in_radius point={point:?} radius={radius:?}"
        );
        let extent = radius.abs().max(1.0);
        let low = Vec3::new(point.x - extent, point.y - extent, point.z - extent);
        let high = Vec3::new(point.x + extent, point.y + extent, point.z + extent);
        assert_eq!(
            bvh.any_intersecting_box(low, high),
            ref_any_intersects_box(&mesh.triangles, low, high),
            "{label}: any_intersecting_box low={low:?} high={high:?}"
        );
    }
}

fn random_triangle(generator: &mut Generator, base: f32, span: i64) -> Triangle {
    let vertex = |generator: &mut Generator| {
        Vec3::new(
            base + generator.coordinate(-span, span),
            base + generator.coordinate(-span, span),
            base + generator.coordinate(-span, span),
        )
    };
    let a = vertex(generator);
    let b = vertex(generator);
    let c = vertex(generator);
    Triangle::new(a, b, c)
}

fn mesh_of(triangles: Vec<Triangle>) -> TriangleMesh {
    TriangleMesh {
        triangles,
        normals: Vec::new(),
        negative_start: 0,
    }
}

fn generated_rays(
    generator: &mut Generator,
    count: usize,
    base: f32,
    span: i64,
) -> Vec<(Vec3, Vec3)> {
    (0..count)
        .map(|ray| {
            let origin = Vec3::new(
                base + generator.coordinate(-span, span),
                base + generator.coordinate(-span, span),
                base + generator.coordinate(-span, span),
            );
            let mut direction = Vec3::new(
                generator.coordinate(-4, 4),
                generator.coordinate(-4, 4),
                generator.coordinate(-4, 4),
            );
            if ray % 4 == 0 {
                direction = Vec3::new(direction.x, 0.0, direction.z);
            } else if ray % 4 == 1 {
                direction = Vec3::new(0.0, direction.y, direction.z);
            } else if ray % 4 == 2 {
                direction = Vec3::new(direction.x, direction.y, -0.0);
            }
            (origin, direction)
        })
        .collect()
}

fn generated_points(
    generator: &mut Generator,
    count: usize,
    base: f32,
    span: i64,
) -> Vec<(Vec3, f32)> {
    (0..count)
        .map(|_| {
            let point = Vec3::new(
                base + generator.coordinate(-span, span),
                base + generator.coordinate(-span, span),
                base + generator.coordinate(-span, span),
            );
            let radius = match generator.between(0, 4) {
                0 => 0.0,
                1 => generator.coordinate(0, 20),
                2 => generator.coordinate(20, 100),
                3 => 1e-6,
                _ => generator.coordinate(-10, 10).abs(),
            };
            (point, radius)
        })
        .collect()
}

#[test]
fn seam_bvh_queries_match_brute_force_on_generated_and_degenerate_meshes() {
    let mut generator = Generator::new(0x243f_6a88_85a3_08d3);

    for case in 0..18_i64 {
        let count = 3 + (case % 14) as usize;
        let mut triangles = (0..count)
            .map(|_| random_triangle(&mut generator, 0.0, 60))
            .collect::<Vec<_>>();
        if case % 3 == 0 {
            triangles.push(triangles[0]);
        }
        if case % 4 == 0 {
            let a = Vec3::new(1.0, 2.0, 0.0);
            triangles.push(Triangle::new(a, a, a));
        }
        if case % 5 == 0 {
            let a = Vec3::new(-4.0, 3.0, 1.0);
            let b = Vec3::new(2.0, -5.0, 3.0);
            triangles.push(Triangle::new(a, b, a + (b - a) * 0.5));
        }
        let mesh = mesh_of(triangles);
        let rays = generated_rays(&mut generator, 10, 0.0, 80);
        let points = generated_points(&mut generator, 6, 0.0, 80);
        check_mesh(&mesh, &rays, &points, &format!("random case {case}"));
    }

    for case in 0..8_i64 {
        let base = 100_000_000.0_f32;
        let count = 5 + (case % 9) as usize;
        let mut triangles = (0..count)
            .map(|_| random_triangle(&mut generator, base, 2_000))
            .collect::<Vec<_>>();
        if case % 2 == 0 {
            triangles.push(triangles[0]);
        }
        let mesh = mesh_of(triangles);
        let rays = generated_rays(&mut generator, 7, base, 3_000);
        let points = generated_points(&mut generator, 4, base, 3_000);
        check_mesh(&mesh, &rays, &points, &format!("large case {case}"));
    }

    let flat = (0..10_i64)
        .map(|index| {
            let x = (index % 5) as f32;
            let y = (index / 5) as f32;
            Triangle::new(
                Vec3::new(x, y, 0.0),
                Vec3::new(x + 0.8, y + 0.1, 0.0),
                Vec3::new(x + 0.1, y + 0.9, 0.0),
            )
        })
        .collect::<Vec<_>>();
    let flat_mesh = mesh_of(flat);
    let flat_rays = vec![
        (Vec3::new(-0.2, 0.2, 0.0), Vec3::new(1.0, 0.0, 0.0)),
        (Vec3::new(-0.2, 0.2, -0.0), Vec3::new(1.0, 0.0, -0.0)),
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0)),
        (Vec3::new(1.5, 0.5, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(1.5, 0.5, 0.2), Vec3::new(1.0, 0.0, -0.0)),
        (Vec3::new(1.5, 0.5, 0.2), Vec3::new(0.0, 0.0, 0.0)),
    ];
    let flat_points = vec![
        (Vec3::new(0.0, 0.0, 0.0), 0.0),
        (Vec3::new(0.4, 0.4, 0.0), 0.1),
        (Vec3::new(1.2, 0.8, 1.0), 1.0),
    ];
    check_mesh(&flat_mesh, &flat_rays, &flat_points, "flat zero-direction");

    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(1.0, 1.0, 0.0);
    let c = Vec3::new(1.0, 0.0, 0.0);
    let d = Vec3::new(0.0, 1.0, 0.0);
    let shared = vec![
        Triangle::new(a, b, c),
        Triangle::new(a, d, b),
        Triangle::new(a, b, c),
        Triangle::new(a, d, b),
        Triangle::new(c, b, d),
        Triangle::new(a, c, d),
        Triangle::new(a, b, c),
    ];
    let shared_mesh = mesh_of(shared);
    let shared_rays = vec![
        (Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, 1.0, 0.0)),
        (Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, 1.0, 0.0)),
        (Vec3::new(0.5, 0.5, -1.0), Vec3::new(0.0, 0.0, 1.0)),
        (Vec3::new(0.5, 0.0, -1.0), Vec3::new(0.0, 0.0, 1.0)),
    ];
    let shared_points = vec![
        (Vec3::new(0.0, 0.0, 0.0), 0.0),
        (Vec3::new(0.5, 0.5, 0.0), 0.0),
        (Vec3::new(0.5, 0.5, 0.0), 1.0),
    ];
    check_mesh(&shared_mesh, &shared_rays, &shared_points, "shared edges");

    let mut boundary = vec![
        Triangle::new(
            Vec3::new(-2.0, -2.0, 0.0),
            Vec3::new(-1.5, 2.0, 0.0),
            Vec3::new(-1.0, 0.0, 1.0),
        ),
        Triangle::new(
            Vec3::new(-2.2, -1.0, 0.0),
            Vec3::new(-1.6, 1.0, 0.0),
            Vec3::new(-1.2, 0.0, 1.0),
        ),
        Triangle::new(
            Vec3::new(-1.8, -2.0, 0.0),
            Vec3::new(-1.4, 2.0, 0.0),
            Vec3::new(-1.1, 0.0, 1.0),
        ),
    ];
    boundary.push(Triangle::new(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(1.0, 1.0, 1.0),
    ));
    let boundary_mesh = mesh_of(boundary);
    let boundary_rays = vec![
        (Vec3::new(0.0, -1.0, 1.0), Vec3::new(0.0, 1.0, -1.0)),
        (Vec3::new(-0.0, -1.0, 1.0), Vec3::new(-0.0, 1.0, -1.0)),
        (Vec3::new(-0.5, -1.0, 1.0), Vec3::new(1.0, 1.0, -1.0)),
    ];
    let boundary_points = vec![(Vec3::new(0.0, 0.0, 0.0), 0.0)];
    check_mesh(
        &boundary_mesh,
        &boundary_rays,
        &boundary_points,
        "zero-direction boundary",
    );

    let duplicate = Triangle::new(
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 2.0),
    );
    let mut duplicates = vec![duplicate; 12];
    duplicates.push(Triangle::new(
        Vec3::new(-2.0, 3.0, 0.0),
        Vec3::new(2.0, 3.0, 0.0),
        Vec3::new(0.0, 5.0, 0.5),
    ));
    let duplicate_mesh = mesh_of(duplicates);
    let duplicate_rays = vec![
        (Vec3::new(0.0, -2.0, 1.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(0.0, -2.0, 1.0), Vec3::new(0.0, 1.0, -0.0)),
    ];
    let duplicate_points = vec![
        (Vec3::new(0.0, 0.0, 0.5), 0.0),
        (Vec3::new(0.0, 0.0, 0.5), 1.0),
    ];
    check_mesh(
        &duplicate_mesh,
        &duplicate_rays,
        &duplicate_points,
        "duplicate ties",
    );
}
