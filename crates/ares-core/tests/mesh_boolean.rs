use ares_core::{
    BooleanError, BooleanOp, BooleanPart, BooleanStackOp, IndexedTriangleSet, Transform3d,
    boolean_pair, evaluate,
};

fn box_mesh(min: [f64; 3], max: [f64; 3]) -> IndexedTriangleSet {
    let corner = |index: usize| {
        std::array::from_fn(|axis| {
            if index >> (2 - axis) & 1 == 0 {
                min[axis]
            } else {
                max[axis]
            }
        })
    };
    let vertices = (0..8).map(corner).collect();
    let triangles = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ]
    .into_iter()
    .map(|[a, b, c]| [a as u32, c as u32, b as u32])
    .collect();
    IndexedTriangleSet {
        vertices,
        triangles,
    }
}

fn volume(mesh: &IndexedTriangleSet) -> f64 {
    let mut sum = 0.0;
    for &[a, b, c] in &mesh.triangles {
        let p = mesh.vertices[a as usize];
        let q = mesh.vertices[b as usize];
        let r = mesh.vertices[c as usize];
        sum += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
            + p[2] * (q[0] * r[1] - q[1] * r[0]);
    }
    sum / 6.0
}

fn mesh_hash(mesh: &IndexedTriangleSet) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut byte = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(0x100000001b3);
    };
    byte(mesh.vertices.len() as u64);
    for vertex in &mesh.vertices {
        for coordinate in vertex {
            byte(coordinate.to_bits());
        }
    }
    byte(mesh.triangles.len() as u64);
    for triangle in &mesh.triangles {
        for index in triangle {
            byte(u64::from(*index));
        }
    }
    hash
}

#[test]
fn ordinary_closed_cases_match_exact_volumes() {
    let a = box_mesh([0.0; 3], [10.0, 10.0, 10.0]);
    let b = box_mesh([5.0; 3], [15.0, 15.0, 15.0]);
    for (op, expected) in [
        (BooleanOp::Union, 1875.0),
        (BooleanOp::Difference, 875.0),
        (BooleanOp::Intersection, 125.0),
    ] {
        let result = boolean_pair(&a, &b, op).unwrap();
        assert!((volume(&result.mesh) - expected).abs() < 1e-9, "{op:?}");
    }

    let coplanar = box_mesh([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]);
    let union = boolean_pair(&a, &coplanar, BooleanOp::Union).unwrap();
    assert!((volume(&union.mesh) - 2000.0).abs() < 1e-9);
    let difference = boolean_pair(&a, &coplanar, BooleanOp::Difference).unwrap();
    assert!((volume(&difference.mesh) - 1000.0).abs() < 1e-9);
    let intersection = boolean_pair(&a, &coplanar, BooleanOp::Intersection).unwrap();
    assert!(intersection.mesh.is_empty() || volume(&intersection.mesh).abs() < 1e-9);
}

#[test]
fn containment_uses_the_exact_solid() {
    let outer = box_mesh([0.0; 3], [10.0, 10.0, 10.0]);
    let inner = box_mesh([3.0; 3], [7.0, 7.0, 7.0]);
    for (op, expected) in [
        (BooleanOp::Union, 1000.0),
        (BooleanOp::Difference, 936.0),
        (BooleanOp::Intersection, 64.0),
    ] {
        let result = boolean_pair(&outer, &inner, op).unwrap();
        assert!((volume(&result.mesh) - expected).abs() < 1e-9, "{op:?}");
    }
}

#[test]
fn disjoint_intersection_is_empty_success() {
    let a = box_mesh([0.0; 3], [2.0, 2.0, 2.0]);
    let b = box_mesh([10.0; 3], [12.0, 12.0, 12.0]);
    let result = boolean_pair(&a, &b, BooleanOp::Intersection).unwrap();
    assert!(result.mesh.is_empty());
}

#[test]
fn open_mesh_is_refused() {
    let mut open = box_mesh([0.0; 3], [10.0, 10.0, 10.0]);
    open.triangles.pop();
    let other = box_mesh([5.0; 3], [15.0, 15.0, 15.0]);
    assert_eq!(
        boolean_pair(&open, &other, BooleanOp::Union).unwrap_err(),
        BooleanError::NotClosed
    );
}

#[test]
fn transform_applies_to_part_and_handles_mirroring() {
    let a = box_mesh([0.0; 3], [10.0, 10.0, 10.0]);
    let b = box_mesh([0.0; 3], [10.0, 10.0, 10.0]);
    let shifted = Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 5 0 0").unwrap();
    let mirrored = Transform3d::parse_3mf("-1 0 0 0 1 0 0 0 1 10 0 0").unwrap();
    for (transform, expected) in [(shifted, 1500.0), (mirrored, 1000.0)] {
        let parts = [
            BooleanPart {
                mesh: a.clone(),
                transform: Transform3d::IDENTITY,
                op: BooleanOp::Union,
                stack: BooleanStackOp::Continue,
            },
            BooleanPart {
                mesh: b.clone(),
                transform,
                op: BooleanOp::Union,
                stack: BooleanStackOp::Continue,
            },
        ];
        let result = evaluate(&parts).unwrap();
        assert!((volume(&result.mesh) - expected).abs() < 1e-9);
    }
}

#[test]
fn stack_expression_matches_ordered_csg() {
    let parts = [
        BooleanPart {
            mesh: box_mesh([0.0; 3], [10.0, 10.0, 10.0]),
            transform: Transform3d::IDENTITY,
            op: BooleanOp::Union,
            stack: BooleanStackOp::Continue,
        },
        BooleanPart {
            mesh: box_mesh([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
            transform: Transform3d::IDENTITY,
            op: BooleanOp::Union,
            stack: BooleanStackOp::Push,
        },
        BooleanPart {
            mesh: box_mesh([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
            transform: Transform3d::IDENTITY,
            op: BooleanOp::Union,
            stack: BooleanStackOp::Pop,
        },
    ];
    let result = evaluate(&parts).unwrap();
    assert!((volume(&result.mesh) - 2000.0).abs() < 1e-9);
}

#[test]
fn native_probe_hashes_are_stable() {
    let cases = [
        (
            "overlap-union",
            boolean_pair(
                &box_mesh([0.0; 3], [10.0, 10.0, 10.0]),
                &box_mesh([5.0; 3], [15.0, 15.0, 15.0]),
                BooleanOp::Union,
            )
            .unwrap(),
        ),
        (
            "inside-diff",
            boolean_pair(
                &box_mesh([0.0; 3], [10.0, 10.0, 10.0]),
                &box_mesh([3.0; 3], [7.0, 7.0, 7.0]),
                BooleanOp::Difference,
            )
            .unwrap(),
        ),
    ];
    let hashes: Vec<(&str, u64)> = cases
        .iter()
        .map(|(name, result)| (*name, mesh_hash(&result.mesh)))
        .collect();
    assert_eq!(
        hashes,
        [
            ("overlap-union", 0x58cc36e3a4c87999u64),
            ("inside-diff", 0xec26c73a88abf0fdu64),
        ]
    );
}
