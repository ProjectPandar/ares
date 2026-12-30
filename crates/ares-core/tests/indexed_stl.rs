use ares_core::{load_indexed_stl, load_model};

const ASCII_STL: &[u8] = b"solid pyramid\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 10 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 10 0\nvertex 0 0 10\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 0 10\nvertex 10 0 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 10 0 0\nvertex 0 0 10\nvertex 0 10 0\nendloop\nendfacet\nendsolid pyramid";

#[test]
fn indexed_stl_matches_model_geometry_without_corner_expansion() {
    let indexed = load_indexed_stl(ASCII_STL).unwrap();
    let model = load_model(ASCII_STL).unwrap();
    assert_eq!(indexed.triangles.len(), model.triangles().len());
    assert!(indexed.vertices.len() < model.triangles().len() * 3);
    for (face, source) in indexed.triangles.iter().zip(model.triangles()) {
        for (index, point) in face.iter().zip(source.vertices()) {
            assert_eq!(
                indexed.vertices[*index as usize],
                [point.x, point.y, point.z]
            );
        }
    }
    assert_eq!(indexed.splittable, model.is_splittable());
}
