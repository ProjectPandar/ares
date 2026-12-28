//! GCode/SeamPlacer.cpp:1802-1807: central_enforcer alignment shortcut across aligned modes.

use std::{
    f64::consts::TAU,
    fmt::Write as _,
    io::{Cursor, Read, Write},
};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/auto-brim-exact-group-assignment/single-auto.3mf");

#[test]
fn paint_seam_enforcer_aligned_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for position in ["aligned", "aligned_back"] {
        let project = painted_cylinder_project(position);
        let case = NativeCase::slice(
            &runner,
            &project,
            &format!("paint-seam-enforcer-{position}-"),
        );
        case.compare(ares_core::GenerationMetadata::deterministic(
            1980, 1, 1, 0, 0, 0,
        ));
    }
}

fn painted_cylinder_project(seam_position: &str) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match file.name() {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                config["seam_position"] = seam_position.into();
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
                xml.replace_range(start..end, &cylinder_mesh());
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

fn cylinder_mesh() -> String {
    const SIDES: usize = 24;
    const RINGS: usize = 2;
    const RADIUS: f64 = 10.0;
    const HEIGHT: f64 = 4.0;

    let mut verts = Vec::with_capacity((RINGS + 1) * SIDES + 2);
    for ring in 0..=RINGS {
        let z = HEIGHT * (ring as f64) / (RINGS as f64);
        for side in 0..SIDES {
            let angle = TAU * (side as f64) / (SIDES as f64);
            verts.push([RADIUS * angle.cos(), RADIUS * angle.sin(), z]);
        }
    }
    let bot_center = verts.len();
    verts.push([0.0, 0.0, 0.0]);
    let top_center = verts.len();
    verts.push([0.0, 0.0, HEIGHT]);

    let mut mesh = String::from("<mesh><vertices>");
    for [x, y, z] in &verts {
        write!(mesh, "<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>").unwrap();
    }
    mesh.push_str("</vertices><triangles>");
    for ring in 0..RINGS {
        let lo = ring * SIDES;
        let hi = (ring + 1) * SIDES;
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            for tri @ [a, b, c] in [
                [lo + side, lo + next, hi + next],
                [lo + side, hi + next, hi + side],
            ] {
                let attr = side_paint_attr(&verts, tri);
                write!(mesh, "<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{attr}/>").unwrap();
            }
        }
    }
    let top_ring = RINGS * SIDES;
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        write!(
            mesh,
            "<triangle v1=\"{bot_center}\" v2=\"{next}\" v3=\"{side}\"/>"
        )
        .unwrap();
        write!(
            mesh,
            "<triangle v1=\"{top_center}\" v2=\"{}\" v3=\"{}\"/>",
            top_ring + side,
            top_ring + next
        )
        .unwrap();
    }
    mesh.push_str("</triangles></mesh>");
    mesh
}

fn side_paint_attr(verts: &[[f64; 3]], [a, b, c]: [usize; 3]) -> &'static str {
    let cx = (verts[a][0] + verts[b][0] + verts[c][0]) / 3.0;
    let cy = (verts[a][1] + verts[b][1] + verts[c][1]) / 3.0;
    if cx > 7.0 && cy.abs() < 4.0 {
        " paint_seam=\"4\""
    } else {
        ""
    }
}
