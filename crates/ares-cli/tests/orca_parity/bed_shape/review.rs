use ares_core::{BedShapeDialog, BedShapePage};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

use super::probe_request;

fn point_text(value: f64) -> String {
    if value.is_finite() && value.trunc() == value && value.abs() <= i32::MAX as f64 {
        format!("{}", value as i32)
    } else {
        format!("{value:.2}")
    }
}

fn double_text(value: f64) -> String {
    let mut text = format!("{value:.4}");
    if let Some(dot) = text.find('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.len() == dot + 1 {
            text.pop();
        }
    }
    if text == "-0" {
        return "0".to_owned();
    }
    text
}

fn parse_text(text: &str) -> f64 {
    text.replace(',', ".").parse().unwrap()
}

fn binary_stl(triangles: &[[[f64; 3]; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for point in triangle {
            for axis in point {
                out.extend_from_slice(&(*axis as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn box_triangles(x0: f64, y0: f64, x1: f64, y1: f64, z1: f64) -> Vec<[[f64; 3]; 3]> {
    let p = |x: f64, y: f64, z: f64| [x, y, z];
    let mut tris = Vec::new();
    let mut quad = |a, b, c, d| {
        tris.push([a, b, c]);
        tris.push([a, c, d]);
    };
    quad(
        p(x0, y0, 0.0),
        p(x0, y1, 0.0),
        p(x1, y1, 0.0),
        p(x1, y0, 0.0),
    );
    quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1));
    quad(p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y0, z1), p(x0, y0, z1));
    quad(p(x1, y0, 0.0), p(x1, y1, 0.0), p(x1, y1, z1), p(x1, y0, z1));
    quad(p(x1, y1, 0.0), p(x0, y1, 0.0), p(x0, y1, z1), p(x1, y1, z1));
    quad(p(x0, y1, 0.0), p(x0, y0, 0.0), p(x0, y0, z1), p(x0, y1, z1));
    tris
}

fn assert_exact_points(actual: &[[f64; 2]], expected: &Value, label: &str) {
    let expected = expected
        .as_array()
        .unwrap_or_else(|| panic!("{label}: no probe points"));
    assert_eq!(actual.len(), expected.len(), "{label}: point count");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        let expected = expected.as_array().unwrap();
        for axis in 0..2 {
            assert_eq!(
                actual[axis],
                expected[axis].as_f64().unwrap(),
                "{label}: point {index} axis {axis}"
            );
        }
    }
}

pub(super) fn check_stl_centering(probe: &Path) {
    let temp = tempfile::tempdir().unwrap();
    let box_bytes = binary_stl(&box_triangles(123.456, 17.1, 201.156, 78.4, 35.7));
    let box_path = temp.path().join("offcenter.stl");
    fs::write(&box_path, &box_bytes).unwrap();
    // L-shaped outline with a rectangular hole: [0,100]x[0,40] + [0,40]x[40,100],
    // hole [50,10]-[90,30], built as touching watertight prisms.
    let mut ring = box_triangles(0.0, 0.0, 100.0, 10.0, 12.5);
    ring.extend(box_triangles(0.0, 30.0, 100.0, 40.0, 12.5));
    ring.extend(box_triangles(0.0, 10.0, 50.0, 30.0, 12.5));
    ring.extend(box_triangles(90.0, 10.0, 100.0, 30.0, 12.5));
    ring.extend(box_triangles(0.0, 40.0, 40.0, 100.0, 12.5));
    let ring_bytes = binary_stl(&ring);
    let ring_path = temp.path().join("l-hole.stl");
    fs::write(&ring_path, &ring_bytes).unwrap();

    let request = json!({"shapes": [
        {"name": "offcenter", "page": 2, "actions": [{"op": "load_stl", "path": box_path.to_str().unwrap()}]},
        {"name": "l_hole", "page": 2, "actions": [{"op": "load_stl", "path": ring_path.to_str().unwrap()}]},
    ]});
    let result = probe_request(probe, &request);
    for (name, path, bytes) in [
        ("offcenter", &box_path, &box_bytes),
        ("l_hole", &ring_path, &ring_bytes),
    ] {
        let action = result["shapes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == name)
            .unwrap()["actions"][0]
            .clone();
        assert_eq!(action["errors"], "");
        let mut dialog = BedShapeDialog::new(&[], "", "");
        dialog.set_page(BedShapePage::Custom);
        dialog.load_stl(path.to_str().unwrap(), bytes).unwrap();
        assert_exact_points(
            dialog.loaded_shape(),
            &action["loaded"],
            &format!("{name} loaded"),
        );
        assert_exact_points(dialog.shape(), &action["shape"], &format!("{name} shape"));
    }
}

pub(super) fn check_profile_beds(probe: &Path) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../tests/parity/bed-shape/printable_areas.json"
    ))
    .unwrap();
    let areas: Vec<Vec<[f64; 2]>> = fixture["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|area| serde_json::from_value(area.clone()).unwrap())
        .collect();
    assert_eq!(areas.len(), 165);
    let classify: Vec<Value> = areas
        .iter()
        .enumerate()
        .map(|(index, points)| json!({"name": format!("a{index}"), "points": points}))
        .collect();
    let classified = probe_request(probe, &json!({"classify": classify}));
    let observed = classified["classify"].as_array().unwrap();
    assert_eq!(observed.len(), areas.len());

    let mut shapes_request = Vec::with_capacity(areas.len());
    let mut expected_dialogs = Vec::with_capacity(areas.len());
    for (index, (points, observed)) in areas.iter().zip(observed).enumerate() {
        let dialog = BedShapeDialog::new(points, "", "");
        let name = format!("a{index}");
        let page = observed["page"].as_u64().unwrap() as u8;
        assert_eq!(
            page,
            match dialog.page() {
                BedShapePage::Rectangle => 0,
                BedShapePage::Circle => 1,
                BedShapePage::Custom => 2,
            },
            "{name}: page for {points:?}"
        );
        assert_eq!(
            observed["page_name"].as_str().unwrap(),
            dialog.page_name(),
            "{name}: name"
        );

        let mut shape = json!({"name": name});
        match page {
            0 => {
                let size = observed["bbox_size"].as_array().unwrap();
                let min = observed["bbox_min"].as_array().unwrap();
                let expected_size = [
                    point_text(size[0].as_f64().unwrap()),
                    point_text(size[1].as_f64().unwrap()),
                ];
                let expected_origin = [
                    point_text(-min[0].as_f64().unwrap()),
                    point_text(-min[1].as_f64().unwrap()),
                ];
                assert_eq!(
                    dialog.rect_size_text(),
                    &expected_size,
                    "{name}: size for {points:?}"
                );
                assert_eq!(
                    dialog.rect_origin_text(),
                    &expected_origin,
                    "{name}: origin"
                );
                assert_eq!(dialog.diameter_text(), "200", "{name}: diameter default");
                shape["page"] = json!(0);
                shape["rect_size"] =
                    json!([parse_text(&expected_size[0]), parse_text(&expected_size[1])]);
                shape["rect_origin"] = json!([
                    parse_text(&expected_origin[0]),
                    parse_text(&expected_origin[1])
                ]);
            }
            1 => {
                let diameter = observed["circle_diameter"].as_f64().unwrap();
                let expected = double_text(diameter);
                assert_eq!(
                    dialog.diameter_text(),
                    expected,
                    "{name}: diameter for {points:?}"
                );
                assert_eq!(
                    dialog.rect_size_text(),
                    &["200".to_owned(), "200".to_owned()]
                );
                assert_eq!(dialog.rect_origin_text(), &["0".to_owned(), "0".to_owned()]);
                shape["page"] = json!(1);
                shape["diameter"] = json!(parse_text(&expected));
            }
            _ => {
                assert_eq!(
                    dialog.rect_size_text(),
                    &["200".to_owned(), "200".to_owned()]
                );
                assert_eq!(dialog.rect_origin_text(), &["0".to_owned(), "0".to_owned()]);
                assert_eq!(dialog.diameter_text(), "200");
                let mut ccw = points.clone();
                let area: f64 = ccw
                    .iter()
                    .zip(ccw.iter().cycle().skip(1))
                    .take(ccw.len())
                    .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                    .sum::<f64>()
                    / 2.0;
                if area < 0.0 {
                    ccw.reverse();
                }
                shape["page"] = json!(2);
                shape["loaded_shape"] = json!(ccw);
            }
        }
        shapes_request.push(shape);
        expected_dialogs.push(dialog);
    }
    let shaped = probe_request(probe, &json!({"shapes": shapes_request}));
    for (index, (dialog, observed)) in expected_dialogs
        .iter()
        .zip(shaped["shapes"].as_array().unwrap())
        .enumerate()
    {
        let actual = dialog.shape();
        let expected = observed["shape"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "a{index}: shape count");
        for (point_index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            let expected = expected.as_array().unwrap();
            for axis in 0..2 {
                let want = expected[axis].as_f64().unwrap();
                assert!(
                    (actual[axis] - want).abs() <= 1e-9,
                    "a{index}: point {point_index} axis {axis}: {} != {want}",
                    actual[axis]
                );
            }
        }
    }
}
