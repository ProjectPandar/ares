//! boost/polygon/voronoi_builder.hpp:70-95 & MultiMaterialSegmentation.cpp:785-851,1666:
//! zero-length painted contour segments must emit all three Boost site events rather than
//! a single `SINGLE_POINT` site event.

use std::{
    fmt::Write as _,
    io::{Cursor, Read, Write},
};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../tests/parity/auto-brim-object-adhesion/no_brim-pla.3mf");

#[test]
fn painted_zero_length_contour_segment_voronoi_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = zero_length_painted_prism_project();
    let case = NativeCase::slice(&runner, &project, "painted-zero-len-voronoi-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn zero_length_painted_prism_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let second_component = regex::Regex::new(r#"<component[^>]*second\.model[^>]*/>"#).unwrap();
    let second_rel = regex::Regex::new(r#"<Relationship[^>]*second\.model[^>]*/>"#).unwrap();
    let second_part = regex::Regex::new(r#"<part id="3"[^>]*>.*?</part>"#).unwrap();

    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let name = file.name().to_owned();
        if name == "3D/Objects/second.model" {
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                for (key, value) in [
                    ("top_shell_layers", "0"),
                    ("bottom_shell_layers", "0"),
                    ("sparse_infill_density", "0%"),
                    ("enable_prime_tower", "0"),
                    ("seam_position", "nearest"),
                    ("layer_height", "0.2"),
                    ("initial_layer_print_height", "0.2"),
                ] {
                    config[key] = value.into();
                }
                bytes = serde_json::to_vec(&config).unwrap();
            }
            "3D/3dmodel.model" => {
                let xml = String::from_utf8(bytes).unwrap();
                let xml = second_component.replace_all(&xml, "").replace(
                    "1 0 0 0 1 0 0 0 50 110 110 0",
                    "1 0 0 0 1 0 0 0 1 110 110 0",
                );
                bytes = xml.into_bytes();
            }
            "3D/_rels/3dmodel.model.rels" => {
                let xml = String::from_utf8(bytes).unwrap();
                bytes = second_rel.replace_all(&xml, "").into_owned().into_bytes();
            }
            "Metadata/model_settings.config" => {
                let xml = String::from_utf8(bytes).unwrap();
                bytes = second_part.replace_all(&xml, "").into_owned().into_bytes();
            }
            "3D/Objects/cube10.stl_1.model" => {
                let mut xml = String::from_utf8(bytes).unwrap();
                let start = xml.find("<mesh>").unwrap();
                let end = xml.find("</mesh>").unwrap() + "</mesh>".len();
                xml.replace_range(start..end, &painted_prism_mesh());
                bytes = xml.into_bytes();
            }
            _ => {}
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Extruded 2-layer painted prism whose edge 13 meets edge 14 at a 14.4° angle with two
/// sub-0.005 mm painted slivers (colors 1 and 3) touching vertex 14. Both slivers project
/// onto edge 14's start vertex as zero-length `PaintedLine`s, so `colorize_line` emits a
/// zero-length `ColoredLine` into `voronoi::build`.
fn painted_prism_mesh() -> String {
    const RING: [(i64, i64, u8); 29] = [
        (11376621, -6188266, 3),
        (11376621, -5948492, 2),
        (11376621, 1792351, 2),
        (11202338, 1832104, 3),
        (8778430, 2261719, 3),
        (8067767, 2359169, 2),
        (6088853, 2630532, 3),
        (4633194, 2781525, 2),
        (3175224, 2932759, 3),
        (538888, 3129696, 3),
        (453360, 1015909, 2),
        (408514, -92436, 3),
        (371982, -720963, 3),
        (346248, -1163697, 3),
        (376496, -1181270, 2),
        (582923, -1384796, 2),
        (651964, -1591612, 2),
        (583634, -1798408, 2),
        (378991, -2001994, 2),
        (294783, -2050984, 2),
        (152815, -4496144, 1),
        (85885, -5648898, 2),
        (-4080, -7198381, 2),
        (806902, -7207944, 2),
        (1222925, -7212850, 2),
        (1294016, -7213688, 2),
        (9891970, -7315081, 3),
        (10213578, -7318874, 3),
        (10431313, -7107212, 2),
    ];
    let n = RING.len();
    let height = 0.4_f64;
    let mut verts: Vec<[f64; 3]> = Vec::with_capacity(2 * n + 6);
    for &(x, y, _) in &RING {
        verts.push([x as f64 / 1e6, y as f64 / 1e6, 0.0]);
    }
    for &(x, y, _) in &RING {
        verts.push([x as f64 / 1e6, y as f64 / 1e6, height]);
    }
    let bottom_center = verts.len();
    verts.push([5.0, -3.0, 0.0]);
    let top_center = verts.len();
    verts.push([5.0, -3.0, height]);

    let mut tris: Vec<(usize, usize, usize, Option<&'static str>)> = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        tris.push((bottom_center, j, i, None));
        tris.push((top_center, n + i, n + j, None));
    }

    let color_hex = |color: u8| match color {
        1 => "4",
        2 => "8",
        3 => "0C",
        _ => unreachable!(),
    };
    for i in 0..n {
        let j = (i + 1) % n;
        if i != 13 {
            let paint = Some(color_hex(RING[i].2));
            tris.push((i, j, n + j, paint));
            tris.push((i, n + j, n + i, paint));
            continue;
        }
        let (p0, p1) = (verts[i], verts[j]);
        let lerp = |t: f64, z: f64| [p0[0] + t * (p1[0] - p0[0]), p0[1] + t * (p1[1] - p0[1]), z];
        let a0 = verts.len();
        verts.push(lerp(0.85, 0.0));
        let a1 = verts.len();
        verts.push(lerp(0.85, height));
        let b0 = verts.len();
        verts.push(lerp(0.92, 0.0));
        let b1 = verts.len();
        verts.push(lerp(0.92, height));
        for (u0, v0, u1, v1, paint) in [
            (i, a0, n + i, a1, "0C"),
            (a0, b0, a1, b1, "4"),
            (b0, j, b1, n + j, "0C"),
        ] {
            tris.push((u0, v0, v1, Some(paint)));
            tris.push((u0, v1, u1, Some(paint)));
        }
    }

    let mut xml = String::from("<mesh><vertices>");
    for [x, y, z] in verts {
        let _ = write!(xml, "<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>");
    }
    xml.push_str("</vertices><triangles>");
    for (v1, v2, v3, paint) in tris {
        match paint {
            Some(code) => {
                let _ = write!(
                    xml,
                    "<triangle v1=\"{v1}\" v2=\"{v2}\" v3=\"{v3}\" paint_color=\"{code}\"/>"
                );
            }
            None => {
                let _ = write!(xml, "<triangle v1=\"{v1}\" v2=\"{v2}\" v3=\"{v3}\"/>");
            }
        }
    }
    xml.push_str("</triangles></mesh>");
    xml
}
