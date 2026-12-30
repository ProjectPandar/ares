//! Bed Shape dialog (`BedShapeDialog.cpp`, `BuildVolume.cpp`, `project_mesh`)
//! against the integrated probe `tools/chain-probe/bed-shape.nix`.
use ares_core::{BedShapeDialog, BedShapePage, bed_stl_contour};
use serde_json::{Value, json};
use std::fs;
use std::process::Command;

#[path = "bed_shape/review.rs"]
mod review;

fn rectangle(w: f64, h: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

fn circle_points(diameter: f64) -> Vec<[f64; 2]> {
    let radius = diameter / 2.0;
    (1..=72)
        .map(|i| {
            let angle = i as f64 * 2.0 * std::f64::consts::PI / 72.0;
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect()
}

fn ascii_stl(name: &str, triangles: &[[[f64; 3]; 3]]) -> Vec<u8> {
    let mut out = format!("solid {name}\n");
    for triangle in triangles {
        out.push_str("facet normal 0 0 1\nouter loop\n");
        for point in triangle {
            out.push_str(&format!("vertex {} {} {}\n", point[0], point[1], point[2]));
        }
        out.push_str("endloop\nendfacet\n");
    }
    out.push_str(&format!("endsolid {name}\n"));
    out.into_bytes()
}

fn cube(x0: f64, y0: f64, size: f64, height: f64) -> Vec<[[f64; 3]; 3]> {
    let p = |x: f64, y: f64, z: f64| [x0 + x * size, y0 + y * size, z * height];
    let mut tris = Vec::new();
    let mut quad = |a, b, c, d| {
        tris.push([a, b, c]);
        tris.push([a, c, d]);
    };
    quad(
        p(0.0, 0.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(1.0, 0.0, 0.0),
    );
    quad(
        p(0.0, 0.0, 1.0),
        p(1.0, 0.0, 1.0),
        p(1.0, 1.0, 1.0),
        p(0.0, 1.0, 1.0),
    );
    quad(
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(1.0, 0.0, 1.0),
        p(0.0, 0.0, 1.0),
    );
    quad(
        p(1.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(1.0, 1.0, 1.0),
        p(1.0, 0.0, 1.0),
    );
    quad(
        p(1.0, 1.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(0.0, 1.0, 1.0),
        p(1.0, 1.0, 1.0),
    );
    quad(
        p(0.0, 1.0, 0.0),
        p(0.0, 0.0, 0.0),
        p(0.0, 0.0, 1.0),
        p(0.0, 1.0, 1.0),
    );
    tris
}

fn page_number(page: BedShapePage) -> u8 {
    match page {
        BedShapePage::Rectangle => 0,
        BedShapePage::Circle => 1,
        BedShapePage::Custom => 2,
    }
}

fn points_close(actual: &[[f64; 2]], expected: &Value, tolerance: f64) -> Result<(), String> {
    let expected = expected.as_array().ok_or("probe points are not an array")?;
    if actual.len() != expected.len() {
        return Err(format!(
            "point count {} != {}",
            actual.len(),
            expected.len()
        ));
    }
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        let expected = expected.as_array().ok_or("probe point is not an array")?;
        for axis in 0..2 {
            let want = expected[axis]
                .as_f64()
                .ok_or("probe coordinate is not a number")?;
            if (actual[axis] - want).abs() > tolerance {
                return Err(format!(
                    "point {index} axis {axis}: {} != {want}",
                    actual[axis]
                ));
            }
        }
    }
    Ok(())
}

fn sorted_points(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted
}

fn probe_request(probe: &std::path::Path, request: &Value) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("request.json");
    let output = dir.path().join("result.json");
    fs::write(&input, serde_json::to_vec(request).unwrap()).unwrap();
    let status = Command::new(probe)
        .arg(&input)
        .arg(&output)
        .status()
        .expect("run bed-shape-probe");
    assert!(status.success(), "bed-shape-probe exited with {status}");
    serde_json::from_slice(&fs::read(&output).unwrap()).unwrap()
}

#[test]
fn bed_shape_core_matches_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_BED_SHAPE_BIN") else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let cube_bytes = ascii_stl("cube", &cube(0.0, 0.0, 10.0, 5.0));
    let cube_path = temp.path().join("cube.stl");
    fs::write(&cube_path, &cube_bytes).unwrap();
    let malformed_bytes = ascii_stl("bad", &[]);
    let malformed_path = temp.path().join("malformed.stl");
    fs::write(&malformed_path, &malformed_bytes).unwrap();
    let vertical_bytes = ascii_stl(
        "vertical_double",
        &[
            [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [0.0, 10.0, 0.0]],
            [[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]],
        ],
    );
    let vertical_path = temp.path().join("vertical.stl");
    fs::write(&vertical_path, &vertical_bytes).unwrap();
    let mut disjoint_tris = cube(0.0, 0.0, 10.0, 5.0);
    disjoint_tris.extend(cube(30.0, 0.0, 10.0, 5.0));
    let disjoint_bytes = ascii_stl("disjoint", &disjoint_tris);
    let disjoint_path = temp.path().join("disjoint.stl");
    fs::write(&disjoint_path, &disjoint_bytes).unwrap();

    let triangle = vec![[0.0, 0.0], [100.0, 0.0], [0.0, 80.0]];
    let concave = vec![
        [0.0, 0.0],
        [100.0, 0.0],
        [100.0, 40.0],
        [40.0, 40.0],
        [40.0, 100.0],
        [0.0, 100.0],
    ];
    let clockwise = vec![[0.0, 0.0], [0.0, 200.0], [200.0, 200.0], [200.0, 0.0]];
    let mut closed = rectangle(200.0, 200.0);
    closed.insert(1, [100.0, 0.0]);
    let rounded = vec![
        [0.0, 0.0],
        [200.123, 0.0],
        [200.123, 150.456],
        [0.0, 150.456],
    ];
    let diamond = vec![[0.0, -5.0], [10.0, 0.0], [0.0, 5.0], [-10.0, 0.0]];

    let classify = vec![
        ("rect", rectangle(200.0, 200.0)),
        ("closed", closed),
        ("circle", circle_points(200.0)),
        ("triangle", triangle.clone()),
        ("concave", concave),
        ("empty", Vec::new()),
        ("two_points", vec![[0.0, 0.0], [100.0, 50.0]]),
        ("rounded", rounded.clone()),
    ];
    let classify_json: Vec<Value> = classify
        .iter()
        .map(|(name, points)| json!({"name": name, "points": points}))
        .collect();

    let shapes_json = vec![
        json!({"name": "rectangle_default", "page": 0, "rect_size": [200.0, 200.0], "rect_origin": [0.0, 0.0]}),
        json!({"name": "rectangle_shifted", "page": 0, "rect_size": [200.0, 200.0], "rect_origin": [10.0, 20.0]}),
        json!({"name": "rectangle_rounded", "page": 0, "rect_size": [200.12, 150.46], "rect_origin": [0.0, 0.0]}),
        json!({"name": "circle_200", "page": 1, "diameter": 200.0}),
        json!({"name": "circle_150_5", "page": 1, "diameter": 150.5}),
        json!({"name": "custom_triangle", "page": 2, "loaded_shape": triangle}),
        json!({"name": "rect_zero_previous", "page": 0, "rect_size": [0.0, 100.0], "rect_origin": [0.0, 0.0], "previous_shape": diamond.clone()}),
        json!({"name": "circle_zero_previous", "page": 1, "diameter": 0.0, "previous_shape": diamond.clone()}),
        json!({
            "name": "stl_actions",
            "page": 2,
            "actions": [
                {"op": "load_stl", "path": cube_path.to_str().unwrap()},
                {"op": "load_stl", "path": temp.path().join("cube.obj").to_str().unwrap()},
                {"op": "load_stl", "path": malformed_path.to_str().unwrap()},
                {"op": "load_stl", "path": vertical_path.to_str().unwrap()},
                {"op": "load_stl", "path": disjoint_path.to_str().unwrap()},
            ]
        }),
        json!({
            "name": "file_actions",
            "page": 2,
            "actions": [
                {"op": "load_texture", "path": "0123456789abcdef/logo.png"},
                {"op": "load_texture", "path": "0123456789abcdef/logo.jpg"},
                {"op": "load_texture", "path": "0123456789abcdef/logo.SVG"},
                {"op": "remove_texture"},
                {"op": "load_model", "path": "0123456789abcdef/bed.stl"},
                {"op": "load_model", "path": "0123456789abcdef/bed.obj"},
                {"op": "load_model", "path": "0123456789abcdef/bed.STL"},
                {"op": "remove_model"},
            ]
        }),
    ];
    let result = probe_request(
        &probe,
        &json!({"classify": classify_json, "shapes": shapes_json}),
    );

    let observed = result["classify"].as_array().unwrap();
    for ((name, points), observed) in classify.iter().zip(observed) {
        let dialog = BedShapeDialog::new(points, "", "");
        assert_eq!(observed["name"], *name);
        assert_eq!(
            observed["page"].as_u64().unwrap() as u8,
            page_number(dialog.page()),
            "{name}: page"
        );
        assert_eq!(
            observed["page_name"].as_str().unwrap(),
            dialog.page_name(),
            "{name}: page name"
        );
    }

    let shapes = result["shapes"].as_array().unwrap();
    let shape_for = |name: &str| {
        shapes
            .iter()
            .find(|item| item["name"] == name)
            .unwrap_or_else(|| panic!("missing shape {name}"))
    };

    let rectangle_default = BedShapeDialog::new(&rectangle(200.0, 200.0), "", "");
    points_close(
        rectangle_default.shape(),
        &shape_for("rectangle_default")["shape"],
        1e-9,
    )
    .unwrap();

    let mut shifted = BedShapeDialog::new(&rectangle(200.0, 200.0), "", "");
    assert_eq!(shifted.set_rect_origin("10", "20"), None);
    points_close(
        shifted.shape(),
        &shape_for("rectangle_shifted")["shape"],
        1e-9,
    )
    .unwrap();

    let rounded_dialog = BedShapeDialog::new(&rounded, "", "");
    points_close(
        rounded_dialog.shape(),
        &shape_for("rectangle_rounded")["shape"],
        1e-9,
    )
    .unwrap();

    let circle = BedShapeDialog::new(&circle_points(200.0), "", "");
    points_close(circle.shape(), &shape_for("circle_200")["shape"], 1e-9).unwrap();

    let mut circle_150 = BedShapeDialog::new(&circle_points(200.0), "", "");
    assert_eq!(circle_150.set_diameter("150,5"), None);
    points_close(
        circle_150.shape(),
        &shape_for("circle_150_5")["shape"],
        1e-9,
    )
    .unwrap();

    let custom = BedShapeDialog::new(&triangle, "", "");
    points_close(custom.shape(), &shape_for("custom_triangle")["shape"], 1e-9).unwrap();

    let mut rect_zero = BedShapeDialog::new(&diamond, "", "");
    assert_eq!(rect_zero.set_rect_size("0", "100"), None);
    rect_zero.set_page(BedShapePage::Rectangle);
    points_close(
        rect_zero.shape(),
        &shape_for("rect_zero_previous")["shape"],
        1e-9,
    )
    .unwrap();

    let mut circle_zero = BedShapeDialog::new(&diamond, "", "");
    assert_eq!(circle_zero.set_diameter("0"), None);
    circle_zero.set_page(BedShapePage::Circle);
    points_close(
        circle_zero.shape(),
        &shape_for("circle_zero_previous")["shape"],
        1e-9,
    )
    .unwrap();

    let stl_actions = shape_for("stl_actions")["actions"].as_array().unwrap();
    let mut dialog = BedShapeDialog::new(&[], "", "");
    dialog.set_page(BedShapePage::Custom);
    fn check_stl(
        dialog: &BedShapeDialog,
        probe_action: &Value,
        index: usize,
        result: Result<(), ares_core::BedShapeFileError>,
    ) {
        let message = result
            .err()
            .map(|error| format!("{}\n", error.message()))
            .unwrap_or_default();
        assert_eq!(
            probe_action["errors"].as_str().unwrap(),
            message,
            "STL action {index} message"
        );
        if message.is_empty() {
            points_close(dialog.loaded_shape(), &probe_action["loaded"], 1e-6).unwrap();
            points_close(dialog.shape(), &probe_action["shape"], 1e-6).unwrap();
        }
    }
    let result = dialog.load_stl(cube_path.to_str().unwrap(), &cube_bytes);
    check_stl(&dialog, &stl_actions[0], 0, result);
    let result = dialog.load_stl(
        cube_path.with_extension("obj").to_str().unwrap(),
        &cube_bytes,
    );
    check_stl(&dialog, &stl_actions[1], 1, result);
    let result = dialog.load_stl(malformed_path.to_str().unwrap(), &malformed_bytes);
    check_stl(&dialog, &stl_actions[2], 2, result);
    let result = dialog.load_stl(vertical_path.to_str().unwrap(), &vertical_bytes);
    check_stl(&dialog, &stl_actions[3], 3, result);
    let result = dialog.load_stl(disjoint_path.to_str().unwrap(), &disjoint_bytes);
    check_stl(&dialog, &stl_actions[4], 4, result);
    // The valid cube contour and the Ares direct contour helper agree.
    let contour = bed_stl_contour(&cube_bytes).unwrap();
    let mut dialog_cube = BedShapeDialog::new(&[], "", "");
    dialog_cube.load_stl("cube.stl", &cube_bytes).unwrap();
    assert_eq!(dialog_cube.loaded_shape(), contour.as_slice());
    points_close(
        &sorted_points(&contour),
        &json!(sorted_points(&probe_contour(&stl_actions[0]))),
        1e-6,
    )
    .unwrap();

    let file_actions = shape_for("file_actions")["actions"].as_array().unwrap();
    fn check_file(dialog: &BedShapeDialog, action: &Value, index: usize, message: Option<String>) {
        assert_eq!(
            action.get("errors").and_then(Value::as_str).unwrap_or(""),
            message.unwrap_or_default(),
            "file action {index} error"
        );
        if let Some(texture) = action.get("texture").and_then(Value::as_str) {
            assert_eq!(dialog.texture(), texture, "file action {index} texture");
        }
        if let Some(model) = action.get("model").and_then(Value::as_str) {
            assert_eq!(dialog.model(), model, "file action {index} model");
        }
    }
    let mut files = BedShapeDialog::new(&rectangle(200.0, 200.0), "", "");
    let result = files
        .load_texture("0123456789abcdef/logo.png")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[0], 0, result);
    let result = files
        .load_texture("0123456789abcdef/logo.jpg")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[1], 1, result);
    let result = files
        .load_texture("0123456789abcdef/logo.SVG")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[2], 2, result);
    files.remove_texture();
    check_file(&files, &file_actions[3], 3, None);
    let result = files
        .load_model("0123456789abcdef/bed.stl")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[4], 4, result);
    let result = files
        .load_model("0123456789abcdef/bed.obj")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[5], 5, result);
    let result = files
        .load_model("0123456789abcdef/bed.STL")
        .err()
        .map(|e| format!("{}\n", e.message()));
    check_file(&files, &file_actions[6], 6, result);
    files.remove_model();
    check_file(&files, &file_actions[7], 7, None);
    review::check_stl_centering(&probe);
    review::check_profile_beds(&probe);
}

fn probe_contour(action: &Value) -> Vec<[f64; 2]> {
    action["loaded"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let point = point.as_array().unwrap();
            [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()]
        })
        .collect()
}
