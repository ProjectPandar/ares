use ares_core::{
    BedShapeDialog, BedShapeFieldError, BedShapeFileError, BedShapePage, bed_model_suffix_valid,
    bed_stl_contour, bed_texture_suffix_valid,
};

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

#[test]
fn rectangle_initial_values_and_pointctrl_rounding_match_the_dialog() {
    let dialog = BedShapeDialog::new(&rectangle(200.0, 200.0), "", "");
    assert_eq!(dialog.page(), BedShapePage::Rectangle);
    assert_eq!(dialog.page_name(), "Rectangular");
    assert_eq!(
        dialog.rect_size_text(),
        &["200".to_owned(), "200".to_owned()]
    );
    assert_eq!(dialog.rect_origin_text(), &["0".to_owned(), "0".to_owned()]);
    assert_eq!(
        dialog.shape(),
        &[[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]
    );

    // PointCtrl shows non-integers with two decimals; update_shape reads the shown text.
    let rounded = BedShapeDialog::new(&rectangle(200.123, 150.456), "", "");
    assert_eq!(
        rounded.rect_size_text(),
        &["200.12".to_owned(), "150.46".to_owned()]
    );
    assert_eq!(
        rounded.shape(),
        &[[0.0, 0.0], [200.12, 0.0], [200.12, 150.46], [0.0, 150.46]]
    );
    assert_eq!(
        rounded.accept().unwrap().printable_area,
        vec![[0.0, 0.0], [200.12, 0.0], [200.12, 150.46], [0.0, 150.46]]
    );

    let shifted = BedShapeDialog::new(
        &[
            [10.126, 20.127],
            [110.126, 20.127],
            [110.126, 120.127],
            [10.126, 120.127],
        ],
        "",
        "",
    );
    assert_eq!(
        shifted.rect_origin_text(),
        &["-10.13".to_owned(), "-20.13".to_owned()]
    );
    assert_eq!(shifted.shape()[0], [10.13, 20.13]);

    // A closed rectangle with a collinear vertex is still a rectangle.
    let mut closed = rectangle(200.0, 200.0);
    closed.insert(1, [100.0, 0.0]);
    let closed = BedShapeDialog::new(&closed, "", "");
    assert_eq!(closed.page(), BedShapePage::Rectangle);
    assert_eq!(closed.shape().len(), 4);

    // Clockwise input is made counter-clockwise before classification.
    let clockwise = vec![[0.0, 0.0], [0.0, 200.0], [200.0, 200.0], [200.0, 0.0]];
    let clockwise = BedShapeDialog::new(&clockwise, "", "");
    assert_eq!(clockwise.page(), BedShapePage::Rectangle);
    assert_eq!(clockwise.shape().len(), 4);
}

#[test]
fn circle_page_uses_fitted_diameter_and_72_generated_points() {
    let points = circle_points(200.0);
    let dialog = BedShapeDialog::new(&points, "", "");
    assert_eq!(dialog.page(), BedShapePage::Circle);
    assert_eq!(dialog.page_name(), "Circular");
    assert_eq!(dialog.diameter_text(), "200");
    assert_eq!(
        dialog.rect_size_text(),
        &["200".to_owned(), "200".to_owned()]
    );
    assert_eq!(dialog.shape().len(), 72);
    let expected = circle_points(200.0);
    for (actual, expected) in dialog.shape().iter().zip(&expected) {
        assert!((actual[0] - expected[0]).abs() < 1e-9);
        assert!((actual[1] - expected[1]).abs() < 1e-9);
    }
    // No vertex at angle zero; the last vertex closes at 2*pi.
    assert!(dialog.shape()[0][0] < 99.7);
    assert!((dialog.shape()[71][0] - 100.0).abs() < 1e-9);
    assert!(dialog.shape()[71][1].abs() < 1e-9);
}

#[test]
fn custom_page_keeps_the_loaded_shape_and_rectangle_defaults() {
    let triangle = vec![[0.0, 0.0], [100.0, 0.0], [0.0, 80.0]];
    let mut dialog = BedShapeDialog::new(&triangle, "", "");
    assert_eq!(dialog.page(), BedShapePage::Custom);
    assert_eq!(dialog.page_name(), "Custom");
    assert_eq!(dialog.shape(), triangle.as_slice());
    assert_eq!(dialog.loaded_shape(), triangle.as_slice());
    assert_eq!(
        dialog.rect_size_text(),
        &["200".to_owned(), "200".to_owned()]
    );
    assert_eq!(dialog.rect_origin_text(), &["0".to_owned(), "0".to_owned()]);
    assert_eq!(dialog.diameter_text(), "200");

    let l_shape = vec![
        [0.0, 0.0],
        [100.0, 0.0],
        [100.0, 40.0],
        [40.0, 40.0],
        [40.0, 100.0],
        [0.0, 100.0],
    ];
    let custom = BedShapeDialog::new(&l_shape, "", "");
    assert_eq!(custom.page(), BedShapePage::Custom);
    assert_eq!(custom.shape(), l_shape.as_slice());

    dialog.set_page(BedShapePage::Rectangle);
    assert_eq!(
        dialog.shape(),
        &[[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]
    );
    dialog.set_page(BedShapePage::Custom);
    assert_eq!(dialog.shape(), triangle.as_slice());
}

#[test]
fn invalid_and_empty_areas_follow_set_shape() {
    let empty = BedShapeDialog::new(&[], "", "logo.png");
    assert_eq!(empty.page(), BedShapePage::Rectangle);
    assert_eq!(empty.shape(), &[] as &[[f64; 2]]);
    assert_eq!(empty.accept(), None);

    let two_points = BedShapeDialog::new(&[[0.0, 0.0], [100.0, 50.0]], "", "");
    assert_eq!(two_points.page(), BedShapePage::Rectangle);
    assert_eq!(
        two_points.rect_size_text(),
        &["100".to_owned(), "50".to_owned()]
    );
    assert_eq!(
        two_points.shape(),
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]]
    );
}

#[test]
fn point_fields_accept_both_separators_restore_and_clamp() {
    let mut dialog = BedShapeDialog::new(&rectangle(200.0, 200.0), "", "");
    assert_eq!(dialog.set_rect_size("200,5", "150"), None);
    assert_eq!(
        dialog.rect_size_text(),
        &["200,5".to_owned(), "150".to_owned()]
    );
    assert_eq!(dialog.shape()[1], [200.5, 0.0]);

    assert_eq!(
        dialog.set_rect_size("abc", "150"),
        Some(BedShapeFieldError::InvalidNumeric)
    );
    assert_eq!(
        dialog.set_rect_size(" 200 ", "150"),
        Some(BedShapeFieldError::InvalidNumeric)
    );
    assert_eq!(
        dialog.rect_size_text(),
        &["200.50".to_owned(), "150".to_owned()]
    );
    assert_eq!(
        BedShapeFieldError::InvalidNumeric.message(),
        "Invalid numeric."
    );
    assert_eq!(
        dialog.rect_size_text(),
        &["200.50".to_owned(), "150".to_owned()]
    );
    assert_eq!(dialog.shape()[1], [200.5, 0.0]);

    assert_eq!(
        dialog.set_rect_origin("300000", "-200000"),
        Some(BedShapeFieldError::OutOfRange)
    );
    assert_eq!(
        BedShapeFieldError::OutOfRange.message(),
        "Value is out of range."
    );
    assert_eq!(
        dialog.rect_origin_text(),
        &["107350".to_owned(), "-107350".to_owned()]
    );
    assert_eq!(dialog.shape()[0], [-107350.0, 107350.0]);

    assert_eq!(
        dialog.set_rect_size("-5", "100"),
        Some(BedShapeFieldError::OutOfRange)
    );
    assert_eq!(dialog.rect_size_text(), &["0".to_owned(), "100".to_owned()]);
    // Zero size returns from update_shape without changing the previous shape.
    assert_eq!(dialog.shape()[0], [-107350.0, 107350.0]);
}

#[test]
fn diameter_field_follows_textctrl_cofloat_rules() {
    let mut dialog = BedShapeDialog::new(&circle_points(200.0), "", "");
    let previous = dialog.shape().to_vec();
    assert_eq!(dialog.set_diameter("0"), None);
    assert_eq!(dialog.diameter_text(), "0");
    assert_eq!(dialog.shape(), previous.as_slice());

    assert_eq!(dialog.set_diameter("150,5"), None);
    assert_eq!(dialog.diameter_text(), "150.5");
    assert_eq!(dialog.shape().len(), 72);
    let expected = circle_points(150.5);
    assert!((dialog.shape()[0][0] - expected[0][0]).abs() < 1e-9);

    assert_eq!(dialog.set_diameter("."), None);
    assert_eq!(dialog.diameter_text(), ".");
    assert_eq!(dialog.shape()[0][0], expected[0][0]);

    assert_eq!(
        dialog.set_diameter("abc"),
        Some(BedShapeFieldError::InvalidNumeric)
    );
    assert_eq!(dialog.diameter_text(), "0");
    assert_eq!(dialog.shape()[0][0], expected[0][0]);

    assert_eq!(
        dialog.set_diameter("12abc"),
        Some(BedShapeFieldError::InvalidNumeric)
    );
    assert_eq!(dialog.diameter_text(), "12");
    let expected_12 = circle_points(12.0);
    assert!((dialog.shape()[0][0] - expected_12[0][0]).abs() < 1e-9);

    assert_eq!(
        dialog.set_diameter("1e39"),
        Some(BedShapeFieldError::OutOfRange)
    );
    assert!(dialog.diameter_text().starts_with("3402823466385288"));
    assert_eq!(
        dialog.set_diameter("50%"),
        Some(BedShapeFieldError::NotPercentage)
    );
    assert_eq!(
        BedShapeFieldError::NotPercentage.message(),
        "Diameter can\u{2019}t be a percentage"
    );
}

#[test]
fn texture_and_model_suffixes_clear_before_validation() {
    assert!(bed_texture_suffix_valid("a.PNG"));
    assert!(bed_texture_suffix_valid("a.svg"));
    assert!(!bed_texture_suffix_valid("a.jpg"));
    assert!(!bed_texture_suffix_valid("png"));
    assert!(bed_model_suffix_valid("a.StL"));
    assert!(!bed_model_suffix_valid("a.obj"));

    let mut dialog = BedShapeDialog::new(&rectangle(200.0, 200.0), "old/logo.png", "old/bed.stl");
    assert_eq!(dialog.texture(), "old/logo.png");
    assert_eq!(dialog.model(), "old/bed.stl");

    assert_eq!(
        dialog.load_texture("bad/logo.jpg"),
        Err(BedShapeFileError::InvalidFormat)
    );
    assert_eq!(
        BedShapeFileError::InvalidFormat.message(),
        "Invalid file format."
    );
    assert_eq!(dialog.texture(), "");
    assert_eq!(dialog.load_texture("0123456789abcdef/logo.png"), Ok(()));
    assert_eq!(dialog.texture(), "0123456789abcdef/logo.png");

    assert_eq!(
        dialog.load_model("bad/bed.obj"),
        Err(BedShapeFileError::InvalidFormat)
    );
    assert_eq!(dialog.model(), "");
    assert_eq!(dialog.load_model("0123456789abcdef/bed.stl"), Ok(()));
    assert_eq!(dialog.model(), "0123456789abcdef/bed.stl");

    dialog.remove_texture();
    dialog.remove_model();
    assert_eq!(dialog.texture(), "");
    assert_eq!(dialog.model(), "");
    assert_eq!(
        dialog.load_model("bad/bed.obj"),
        Err(BedShapeFileError::InvalidFormat)
    );
    assert_eq!(dialog.model(), "");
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

#[test]
fn stl_contour_and_errors_match_load_stl() {
    let cube_bytes = ascii_stl("cube", &cube(0.0, 0.0, 10.0, 5.0));
    let contour = bed_stl_contour(&cube_bytes).unwrap();
    assert_eq!(contour.len(), 4);
    let area: f64 = contour
        .iter()
        .zip(contour.iter().cycle().skip(1))
        .take(4)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        / 2.0;
    assert!((area.abs() - 100.0).abs() < 1e-6);

    let mut dialog = BedShapeDialog::new(&[], "", "");
    dialog.set_page(BedShapePage::Custom);
    assert_eq!(dialog.load_stl("bed.STL", &cube_bytes), Ok(()));
    assert_eq!(dialog.shape().len(), 4);
    let before = dialog.shape().to_vec();
    assert_eq!(
        dialog.load_stl("bed.obj", &cube_bytes),
        Err(BedShapeFileError::InvalidFormat)
    );
    assert_eq!(dialog.shape(), before.as_slice());

    let malformed = ascii_stl("bad", &[]);
    assert_eq!(
        bed_stl_contour(&malformed),
        Err(BedShapeFileError::InvalidModel)
    );
    assert_eq!(
        BedShapeFileError::InvalidModel.message(),
        "Error: invalid model"
    );
    assert_eq!(
        dialog.load_stl("bad.stl", &malformed),
        Err(BedShapeFileError::InvalidModel)
    );
    assert_eq!(dialog.shape(), before.as_slice());

    let vertical = ascii_stl(
        "vertical_double",
        &[
            [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [0.0, 10.0, 0.0]],
            [[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]],
        ],
    );
    assert_eq!(
        bed_stl_contour(&vertical),
        Err(BedShapeFileError::NoGeometry)
    );
    assert_eq!(
        BedShapeFileError::NoGeometry.message(),
        "The selected file contains no geometry."
    );

    let mut disjoint = cube(0.0, 0.0, 10.0, 5.0);
    disjoint.extend(cube(30.0, 0.0, 10.0, 5.0));
    let disjoint = ascii_stl("disjoint", &disjoint);
    assert_eq!(
        bed_stl_contour(&disjoint),
        Err(BedShapeFileError::DisjointAreas)
    );
    assert_eq!(
        BedShapeFileError::DisjointAreas.message(),
        "The selected file contains several disjointed areas. This is not supported."
    );
    assert_eq!(
        dialog.load_stl("disjoint.stl", &disjoint),
        Err(BedShapeFileError::DisjointAreas)
    );
    assert_eq!(dialog.shape(), before.as_slice());
}
