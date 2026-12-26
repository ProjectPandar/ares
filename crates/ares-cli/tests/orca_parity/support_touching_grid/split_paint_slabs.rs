//! TriangleMeshSlicer.cpp:2282-2286 & TriangleMesh.cpp:648-687: face-order edge IDs in slice_mesh_slabs.

use std::{
    fmt::Write as _,
    io::{Cursor, Read, Write},
};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/auto-brim-exact-group-assignment/single-auto.3mf");

#[test]
fn split_paint_supports_tree_slim_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = split_overhang_project();
    let case = NativeCase::slice(&runner, &project, "split-paint-supports-tree-slim-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn split_overhang_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match file.name() {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                config["enable_support"] = "1".into();
                config["support_type"] = "tree(manual)".into();
                config["support_style"] = "tree_slim".into();
                config["brim_type"] = "no_brim".into();
                bytes = serde_json::to_vec(&config).unwrap();
            }
            "3D/3dmodel.model" => {
                bytes = String::from_utf8(bytes)
                    .unwrap()
                    .replace("0 0 50 110 110 0", "0 0 1 110 110 0")
                    .into_bytes();
            }
            "3D/Objects/cube10.stl_1.model" => {
                let mut xml = String::from_utf8(bytes).unwrap();
                let start = xml.find("<mesh>").unwrap();
                let end = xml.find("</mesh>").unwrap() + "</mesh>".len();
                xml.replace_range(start..end, &overhang_mesh());
                bytes = xml.into_bytes();
            }
            _ => {}
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Sloped overhang shelf attached to a solid pillar. The two underside overhang
/// triangles share diagonal edge (u=8, w=9) split at midpoint m=(6,6,5.0) by
/// `paint_supports="401"`, with T0 referencing high vertex 11 and T1 referencing
/// low vertex 0 so face-order vs vertex-sorted edge IDs invert at m.
fn overhang_mesh() -> String {
    // Vertices:
    //  0: (12,  0, 4.5)  low-id underside corner B
    //  1: (-8,  0, 0.0)  pillar base
    //  2: ( 0,  0, 0.0)
    //  3: ( 0, 12, 0.0)
    //  4: (-8, 12, 0.0)
    //  5: (-8,  0, 10.0) pillar top
    //  6: (-8, 12, 10.0)
    //  7: (12,  0, 10.0) shelf top
    //  8: ( 0,  0, 4.0)  shared diagonal u
    //  9: (12, 12, 6.0)  shared diagonal w
    // 10: (12, 12, 10.0) shelf top
    // 11: ( 0, 12, 5.5)  high-id underside corner D
    let verts = [
        [12.0, 0.0, 5.7],
        [-8.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, 12.0, 0.0],
        [-8.0, 12.0, 0.0],
        [-8.0, 0.0, 10.0],
        [-8.0, 12.0, 10.0],
        [12.0, 0.0, 10.0],
        [0.0, 0.0, 4.0],
        [12.0, 12.0, 6.0],
        [12.0, 12.0, 10.0],
        [0.0, 12.0, 4.3],
    ];
    let tris: [([usize; 3], Option<&str>); 20] = [
        // Underside overhang pair (shared edge 8-9 is side 1, split by "401").
        ([11, 9, 8], Some("401")),
        ([0, 8, 9], Some("401")),
        // Pillar bottom (z=0, normal -z).
        ([1, 3, 2], None),
        ([1, 4, 3], None),
        // Top face (z=10, normal +z).
        ([5, 7, 10], None),
        ([5, 10, 6], None),
        // Left face (x=-8, normal -x).
        ([1, 5, 6], None),
        ([1, 6, 4], None),
        // Right face (x=12, normal +x).
        ([0, 9, 10], None),
        ([0, 10, 7], None),
        // Front face (y=0, normal -y).
        ([1, 2, 8], None),
        ([1, 8, 5], None),
        ([5, 8, 0], None),
        ([5, 0, 7], None),
        // Back face (y=12, normal +y).
        ([3, 4, 6], None),
        ([3, 6, 11], None),
        ([11, 6, 10], None),
        ([11, 10, 9], None),
        // Inner vertical step (x=0, normal +x).
        ([2, 3, 11], None),
        ([2, 11, 8], None),
    ];

    let mut mesh = String::from("<mesh><vertices>");
    for [x, y, z] in verts {
        write!(mesh, "<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>").unwrap();
    }
    mesh.push_str("</vertices><triangles>");
    for ([a, b, c], paint) in tris {
        let attr = paint.map_or(String::new(), |code| format!(" paint_supports=\"{code}\""));
        write!(mesh, "<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{attr}/>").unwrap();
    }
    mesh.push_str("</triangles></mesh>");
    mesh
}
