//! TreeModelVolumes.cpp:111-134 vs TreeSupport.cpp:1174-1178: painted blocker facets
//! suppress overhangs in detect_overhangs() but are excluded from TreeModelVolumes::m_anti_overhang.

use std::{
    fmt::Write as _,
    io::{Cursor, Read, Write},
};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/auto-brim-exact-group-assignment/single-auto.3mf");

#[test]
fn organic_painted_blocker_excluded_from_tree_collision_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = painted_blocker_overhang_project();
    let case = NativeCase::slice(&runner, &project, "organic-painted-blocker-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn painted_blocker_overhang_project() -> Vec<u8> {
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
                config["support_style"] = "default".into();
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
                xml.replace_range(start..end, &two_tier_mesh());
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

/// Two-tier overhang attached to a vertical pillar:
/// - Upper shelf (`z=10..14`) underside painted with enforcer (`paint_supports="4"`).
/// - Thin lower shelf (`z=4.0..4.2`) directly beneath it with underside painted blocker (`"8"`).
///
/// Under organic (`default`) tree support, the painted blocker must suppress overhangs on the
/// lower shelf without entering `TreeModelVolumes::m_anti_overhang` and blocking branches from
/// landing on top of the lower shelf.
fn two_tier_mesh() -> String {
    let mut verts = Vec::with_capacity(24);
    let mut tris = Vec::with_capacity(36);
    push_box(
        &mut verts,
        &mut tris,
        [-6.0, 0.0, 0.0],
        [0.0, 12.0, 14.0],
        None,
    );
    push_box(
        &mut verts,
        &mut tris,
        [0.0, 0.0, 10.0],
        [12.0, 12.0, 14.0],
        Some("4"),
    );
    push_box(
        &mut verts,
        &mut tris,
        [0.0, 0.0, 4.0],
        [10.0, 12.0, 4.2],
        Some("8"),
    );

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

fn push_box(
    verts: &mut Vec<[f64; 3]>,
    tris: &mut Vec<([usize; 3], Option<&'static str>)>,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
    bottom_paint: Option<&'static str>,
) {
    let b = verts.len();
    verts.extend_from_slice(&[
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ]);
    tris.extend_from_slice(&[
        ([b, b + 2, b + 1], bottom_paint),
        ([b, b + 3, b + 2], bottom_paint),
        ([b + 4, b + 5, b + 6], None),
        ([b + 4, b + 6, b + 7], None),
        ([b, b + 1, b + 5], None),
        ([b, b + 5, b + 4], None),
        ([b + 2, b + 3, b + 7], None),
        ([b + 2, b + 7, b + 6], None),
        ([b + 3, b, b + 4], None),
        ([b + 3, b + 4, b + 7], None),
        ([b + 1, b + 2, b + 6], None),
        ([b + 1, b + 6, b + 5], None),
    ]);
}
