use super::*;

fn cube() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let v = vec![
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let t = vec![
        [4, 5, 6],
        [4, 6, 7],
        [0, 2, 1],
        [0, 3, 2],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    (v, t)
}

fn area(cut: &SectionCut) -> f64 {
    let mut total = 0.0;
    for island in &cut.islands {
        for t in &island.triangles {
            let a = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
            let b = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
            let c = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            total += 0.5 * f64::from(c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        }
    }
    total
}

#[test]
fn bottom_and_top_planes_cut_at_the_right_height() {
    let (v, t) = cube();
    let top = cut_mesh(
        &v,
        &t,
        identity4(),
        ClippingPlane::new([0.0, 0.0, 1.0], 0.0).unwrap(),
        SectionCutOptions {
            limiting_plane: None,
            fill: true,
            contour_width: 0.0,
        },
    )
    .unwrap();
    assert!((area(&top) - 4.0).abs() < 1e-3, "top area {}", area(&top));
    for island in &top.islands {
        for tri in &island.triangles {
            for p in tri {
                assert!((p[2] - 0.001).abs() < 1e-3, "top lift {:?}", p);
            }
        }
    }
    let bottom = cut_mesh(
        &v,
        &t,
        identity4(),
        ClippingPlane::new([0.0, 0.0, -1.0], 0.0).unwrap(),
        SectionCutOptions {
            limiting_plane: None,
            fill: true,
            contour_width: 0.0,
        },
    )
    .unwrap();
    assert!(
        (area(&bottom) - 4.0).abs() < 1e-3,
        "bottom area {}",
        area(&bottom)
    );
    for island in &bottom.islands {
        for tri in &island.triangles {
            for p in tri {
                assert!((p[2] + 0.001).abs() < 1e-3, "bottom lift {:?}", p);
            }
        }
    }
}

#[test]
fn moved_scaled_mirrored_cube_cut_keeps_world_plane() {
    let (v, t) = cube();
    let m = [
        [-2.0, 0.0, 0.0, 10.0],
        [0.0, 3.0, 0.0, 20.0],
        [0.0, 0.0, 1.0, 5.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let plane = ClippingPlane::new([0.0, 1.0, 0.0], 23.0).unwrap();
    let cut = cut_mesh(
        &v,
        &t,
        m,
        plane,
        SectionCutOptions {
            limiting_plane: None,
            fill: true,
            contour_width: 0.0,
        },
    )
    .unwrap();
    assert!((area(&cut) - 8.0).abs() < 1e-2, "area {}", area(&cut));
    for island in &cut.islands {
        for tri in &island.triangles {
            for p in tri {
                assert!((f64::from(p[1]) - 23.0).abs() < 2e-3, "plane y {:?}", p);
            }
        }
    }
}

fn identity4() -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}
