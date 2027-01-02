#[test]
fn glu_tessellator_triangulates_a_square_and_ignores_empty_input() {
    let square = vec![
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
    ];
    let triangles = ares_cad::tessellation::tessellate(&[square], 3.5, false);
    assert_eq!(triangles.len(), 6);
    assert!(triangles.iter().all(|vertex| vertex[2] == 3.5));
    assert!(ares_cad::tessellation::tessellate(&[], 0.0, false).is_empty());
}
