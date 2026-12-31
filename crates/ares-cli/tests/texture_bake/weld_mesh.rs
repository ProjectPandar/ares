use super::common::*;

#[test]
fn weld_vertices_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, positions) = fixture();
    let mut more = positions;
    more.push([10.0, 0.0, 0.0]);
    more.push([5.0, 5.0, 5.0]);
    more.push([-0.0, 0.0, 0.0]);
    let input = positions_bytes(&more);
    for quant in [WELD_GRID_EXPORT, WELD_GRID_GEOMETRY, WELD_GRID_DECIMATION] {
        let expected = run_probe(
            &probe,
            &["weld".into(), format!("{:016x}", quant.to_bits())],
            &input,
        );
        let actual = weld_vertices(&more, quant);
        let mut bytes = Vec::new();
        push_u32(&mut bytes, actual.unique_count as u32);
        for id in &actual.vertex_id {
            push_i32(&mut bytes, *id);
        }
        assert_eq!(bytes, expected, "weld quant {quant}");
    }
    let _ = mesh;
}

#[test]
fn mesh_conversion_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    for excluded in [Vec::new(), vec![0, 1, 0, 1, 1]] {
        let input = indexed_bytes(&mesh, &excluded);
        let expected = run_probe(
            &probe,
            &["soup".into(), u8::from(!excluded.is_empty()).to_string()],
            &input,
        );
        let soup = to_soup(&mesh, &excluded);
        assert_eq!(
            soup_bytes(&soup),
            expected,
            "to_soup excluded={}",
            excluded.len()
        );
        let colors = vec![3, -1, 7, 0, 42];
        let input = soup_with_colors(&soup, Some(&colors));
        let expected = run_probe(&probe, &["indexed".into()], &input);
        let mut actual_colors = colors.clone();
        let indexed = to_indexed_triangle_set(&soup, Some(&mut actual_colors));
        let mut bytes = Vec::new();
        push_u32(&mut bytes, indexed.vertices.len() as u32);
        for v in &indexed.vertices {
            for value in v {
                push_f32(&mut bytes, *value);
            }
        }
        push_u32(&mut bytes, indexed.indices.len() as u32);
        for t in &indexed.indices {
            for value in t {
                push_i32(&mut bytes, *value as i32);
            }
        }
        push_u32(&mut bytes, actual_colors.len() as u32);
        for value in &actual_colors {
            push_i32(&mut bytes, *value);
        }
        assert_eq!(bytes, expected, "to_indexed_triangle_set");
    }
    let input = soup_bytes(&to_soup(&mesh, &[]));
    let expected = run_probe(&probe, &["indexed".into()], &input);
    let indexed = to_indexed_triangle_set(&to_soup(&mesh, &[]), None);
    let mut bytes = Vec::new();
    push_u32(&mut bytes, indexed.vertices.len() as u32);
    for v in &indexed.vertices {
        for value in v {
            push_f32(&mut bytes, *value);
        }
    }
    push_u32(&mut bytes, indexed.indices.len() as u32);
    for t in &indexed.indices {
        for value in t {
            push_i32(&mut bytes, *value as i32);
        }
    }
    push_u32(&mut bytes, 0);
    assert_eq!(bytes, expected, "to_indexed_triangle_set no colours");
}
