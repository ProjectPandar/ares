use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

use ares_core::{ConvexHull3d, convex_hull_3d};

#[test]
fn duplicate_ridge_with_forced_merge_produces_a_hull() {
    compare_hull(include_str!("fixtures/qhull_qt/duplicate-minimal.points"));
}

#[test]
fn mirror_facet_deletion_produces_a_hull() {
    compare_hull(include_str!("fixtures/qhull_qt/mirror-minimal.points"));
}

#[test]
fn ordered_hull_control_7549() {
    compare_hull(include_str!("fixtures/qhull_qt/7549.points"));
}

#[test]
fn ordered_hull_control_11719() {
    compare_hull(include_str!("fixtures/qhull_qt/11719.points"));
}

#[test]
fn ordered_hull_control_14413() {
    compare_hull(include_str!("fixtures/qhull_qt/14413.points"));
}

#[test]
fn ordered_hull_control_15526() {
    compare_hull(include_str!("fixtures/qhull_qt/15526.points"));
}

#[test]
fn ordered_hull_control_18730() {
    compare_hull(include_str!("fixtures/qhull_qt/18730.points"));
}

#[test]
fn ordered_hull_control_19578() {
    compare_hull(include_str!("fixtures/qhull_qt/19578.points"));
}

fn compare_hull(input: &str) {
    let mut tokens = input.split_ascii_whitespace();
    let count: usize = tokens.next().unwrap().parse().unwrap();
    let points: Vec<[f32; 3]> = (0..count)
        .map(|_| std::array::from_fn(|_| tokens.next().unwrap().parse().unwrap()))
        .collect();
    assert!(tokens.next().is_none());

    let reference = std::env::var_os("ARES_QHULL_QT_ORACLE").map(|oracle| {
        let mut child = Command::new(oracle)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the Qhull 8.0.2 oracle");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "Qhull 8.0.2 failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    });

    let hull = convex_hull_3d(&points).expect("expected a convex hull for this point set");
    assert!(!hull.vertices.is_empty() && !hull.facets.is_empty());
    assert_eq!(hull.facets.len(), hull.normals.len());
    if let Some(reference) = reference {
        let actual = ordered_hull(&hull);
        assert_eq!(actual, reference, "ordered convex hull differs from Qhull");
    }
}

fn ordered_hull(hull: &ConvexHull3d) -> String {
    let mut output = String::new();
    let mut emitted = 0;
    for (&[a, b, c], normal) in hull.facets.iter().zip(&hull.normals) {
        // Orca packs new vertices as it walks the facet list, before setting winding.
        while emitted <= a.max(b).max(c) as usize {
            let [x, y, z] = hull.vertices[emitted].map(f32::to_bits);
            writeln!(output, "v {x:x} {y:x} {z:x}").unwrap();
            emitted += 1;
        }
        let [x, y, z] = normal.map(f32::to_bits);
        writeln!(output, "f {a} {b} {c} {x:x} {y:x} {z:x}").unwrap();
    }
    assert_eq!(emitted, hull.vertices.len());
    output.push_str("end\n");
    output
}
