use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, MeshBooleanOperation, MeshBooleanRequest, PaintChannel, PlaterSession,
    Point3d, Transform3d,
};

pub(super) const PAINTED: &[u8] =
    include_bytes!("../../../../tests/parity/painted-beam/painted-split-beam-on.3mf");

pub(super) fn rewrite_member(bytes: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let member_name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == name {
            data = edit(&String::from_utf8(data).unwrap()).into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(member_name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn overlay_vertices(bytes: &[u8], pairs: &[(&str, &str)]) -> Vec<u8> {
    rewrite_member(bytes, "3D/Objects/overlay-box.stl_2.model", |xml| {
        let mut out = xml.to_owned();
        for &(from, to) in pairs {
            assert!(out.contains(from), "missing {from}");
            out = out.replace(from, to);
        }
        out
    })
}

/// Overlay box moved +10 in x: [15,25] x [5,15] x [0,6] crosses the base [0,20]^2 x [0,10].
pub(super) fn crossing() -> Vec<u8> {
    let shifted = overlay_vertices(
        PAINTED,
        &[
            (
                "<vertex x=\"15\" y=\"5\" z=\"0\"/>",
                "<vertex x=\"25\" y=\"5\" z=\"0\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"15\" z=\"0\"/>",
                "<vertex x=\"25\" y=\"15\" z=\"0\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"15\" z=\"6\"/>",
                "<vertex x=\"25\" y=\"15\" z=\"6\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"5\" z=\"6\"/>",
                "<vertex x=\"25\" y=\"5\" z=\"6\"/>",
            ),
        ],
    );
    overlay_vertices(
        &shifted,
        &[
            (
                "<vertex x=\"5\" y=\"5\" z=\"0\"/>",
                "<vertex x=\"15\" y=\"5\" z=\"0\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"15\" z=\"0\"/>",
                "<vertex x=\"15\" y=\"15\" z=\"0\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"5\" z=\"6\"/>",
                "<vertex x=\"15\" y=\"5\" z=\"6\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"15\" z=\"6\"/>",
                "<vertex x=\"15\" y=\"15\" z=\"6\"/>",
            ),
        ],
    )
}

pub(super) fn with_item(bytes: &[u8], transform: &str, auto_drop: bool) -> Vec<u8> {
    let auto = if auto_drop { "1" } else { "0" };
    rewrite_member(bytes, "3D/3dmodel.model", |xml| {
        let out = xml.replace(
            "transform=\"1 0 0 0 1 0 0 0 1 110 110 0\"",
            &format!("transform=\"{transform}\""),
        );
        out.replace("auto_drop=\"1\"", &format!("auto_drop=\"{auto}\""))
    })
}

pub(super) fn negative_tool(bytes: &[u8]) -> Vec<u8> {
    rewrite_member(bytes, "Metadata/model_settings.config", |xml| {
        xml.replace(
            "<part id=\"2\" subtype=\"normal_part\">",
            "<part id=\"2\" subtype=\"negative_part\">",
        )
    })
}

pub(super) fn negative_source(bytes: &[u8]) -> Vec<u8> {
    rewrite_member(bytes, "Metadata/model_settings.config", |xml| {
        xml.replace(
            "<part id=\"1\" subtype=\"normal_part\">",
            "<part id=\"1\" subtype=\"negative_part\">",
        )
    })
}

pub(super) fn transformed_source() -> Vec<u8> {
    // Rows: [0, 0.5, 0, 10], [1, 0, 0, 0], [0, 0, 1, 0]: rotation, mirror and y scale.
    let component = "0 1 0 0.5 0 0 0 0 1 10 0 0";
    let matrix = "0 0.5 0 10 1 0 0 0 0 0 1 0 0 0 0 1";
    let bytes = rewrite_member(&crossing(), "3D/3dmodel.model", |xml| {
        xml.replace(
            "p:path=\"/3D/Objects/base-box.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            &format!("p:path=\"/3D/Objects/base-box.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"{component}\""),
        )
    });
    rewrite_member(&bytes, "Metadata/model_settings.config", |xml| {
        xml.replace(
            "<part id=\"1\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"base-box.stl\"/>\n      <metadata key=\"extruder\" value=\"1\"/>\n      <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>",
            &format!("<part id=\"1\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"base-box.stl\"/>\n      <metadata key=\"extruder\" value=\"1\"/>\n      <metadata key=\"matrix\" value=\"{matrix}\"/>"),
        )
    })
}

pub(super) fn tool_below() -> Vec<u8> {
    let bytes = overlay_vertices(
        PAINTED,
        &[
            (
                "<vertex x=\"15\" y=\"5\" z=\"0\"/>",
                "<vertex x=\"20\" y=\"0\" z=\"-5\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"5\" z=\"0\"/>",
                "<vertex x=\"0\" y=\"0\" z=\"-5\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"15\" z=\"0\"/>",
                "<vertex x=\"20\" y=\"20\" z=\"-5\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"15\" z=\"0\"/>",
                "<vertex x=\"0\" y=\"20\" z=\"-5\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"15\" z=\"6\"/>",
                "<vertex x=\"20\" y=\"20\" z=\"3\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"5\" z=\"6\"/>",
                "<vertex x=\"0\" y=\"0\" z=\"3\"/>",
            ),
            (
                "<vertex x=\"15\" y=\"5\" z=\"6\"/>",
                "<vertex x=\"20\" y=\"0\" z=\"3\"/>",
            ),
            (
                "<vertex x=\"5\" y=\"15\" z=\"6\"/>",
                "<vertex x=\"0\" y=\"20\" z=\"3\"/>",
            ),
        ],
    );
    with_item(&bytes, "1 0 0 0 1 0 0 0 1 110 110 0", true)
}

pub(super) fn open_mesh() -> Vec<u8> {
    rewrite_member(&crossing(), "3D/Objects/base-box.stl_1.model", |xml| {
        xml.replace(
            "     <triangle v1=\"4\" v2=\"0\" v3=\"2\" paint_color=\"8\"/>\n",
            "",
        )
    })
}

pub(super) fn disjoint() -> Vec<u8> {
    overlay_vertices(
        &crossing(),
        &[
            ("<vertex x=\"25\"", "<vertex x=\"125\""),
            ("<vertex x=\"15\"", "<vertex x=\"115\""),
        ],
    )
}

pub(super) fn request(
    operation: MeshBooleanOperation,
    delete_input: bool,
    keep_painting: bool,
) -> MeshBooleanRequest {
    MeshBooleanRequest {
        object: 0,
        source: 0,
        tool: 1,
        operation,
        delete_input,
        keep_painting,
    }
}

pub(super) fn translation(transform: Transform3d) -> [f64; 3] {
    let m = transform.to_column_major();
    [m[12], m[13], m[14]]
}

pub(super) fn linear_is_identity(transform: Transform3d) -> bool {
    let m = transform.to_column_major();
    m[0] == 1.0
        && m[1] == 0.0
        && m[2] == 0.0
        && m[3] == 0.0
        && m[4] == 0.0
        && m[5] == 1.0
        && m[6] == 0.0
        && m[7] == 0.0
        && m[8] == 0.0
        && m[9] == 0.0
        && m[10] == 1.0
        && m[11] == 0.0
}

pub(super) fn placed_vertices(session: &PlaterSession, volume: usize) -> Vec<[f64; 3]> {
    let item = &session.project().objects()[0].volumes()[volume];
    let transform = item.transform();
    item.mesh()
        .vertices()
        .iter()
        .map(|&point| {
            let p = transform.transform_point(Point3d::new(point.x, point.y, point.z));
            [p.x, p.y, p.z]
        })
        .collect()
}

pub(super) fn volume_of(session: &PlaterSession, volume: usize) -> f64 {
    let triangles = session.project().objects()[0].volumes()[volume]
        .mesh()
        .triangles()
        .to_vec();
    let vertices = placed_vertices(session, volume);
    let mut sum = 0.0;
    for &[a, b, c] in &triangles {
        let (p, q, r) = (
            vertices[a as usize],
            vertices[b as usize],
            vertices[c as usize],
        );
        sum += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
            + p[2] * (q[0] * r[1] - q[1] * r[0]);
    }
    sum / 6.0
}

fn section_area(vertices: &[[f64; 3]], triangles: &[[u32; 3]], z: f64) -> f64 {
    let mut area = 0.0;
    for &[ia, ib, ic] in triangles {
        let p = [
            vertices[ia as usize],
            vertices[ib as usize],
            vertices[ic as usize],
        ];
        let n = [
            (p[1][1] - p[0][1]) * (p[2][2] - p[0][2]) - (p[1][2] - p[0][2]) * (p[2][1] - p[0][1]),
            (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]) - (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]),
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]),
        ];
        let d = [p[0][2] - z, p[1][2] - z, p[2][2] - z];
        let mut points = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            if d[i] == 0.0 {
                points.push([p[i][0], p[i][1]]);
            } else if (d[i] < 0.0 && d[j] > 0.0) || (d[i] > 0.0 && d[j] < 0.0) {
                let u = d[i] / (d[i] - d[j]);
                points.push([
                    p[i][0] + (p[j][0] - p[i][0]) * u,
                    p[i][1] + (p[j][1] - p[i][1]) * u,
                ]);
            }
        }
        if points.len() < 2 {
            continue;
        }
        let (mut a, mut b) = (points[0], points[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx * (-n[1]) + dy * n[0] < 0.0 {
            std::mem::swap(&mut a, &mut b);
        }
        area += 0.5 * (a[0] * b[1] - a[1] * b[0]);
    }
    area.abs()
}

pub(super) fn sections_of(session: &PlaterSession, volume: usize) -> [f64; 3] {
    let vertices = placed_vertices(session, volume);
    let triangles = session.project().objects()[0].volumes()[volume]
        .mesh()
        .triangles()
        .to_vec();
    let lo = vertices.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
    let hi = vertices.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
    [0.31, 0.53, 0.77].map(|f| section_area(&vertices, &triangles, lo + (hi - lo) * f))
}

pub(super) fn painted_area(session: &PlaterSession, object: u32, volume: u32) -> f64 {
    let facets = session
        .painted_facets(object, volume, PaintChannel::Color)
        .unwrap();
    facets
        .positions
        .as_chunks::<9>()
        .0
        .iter()
        .map(|t| {
            let a = [t[0] as f64, t[1] as f64, t[2] as f64];
            let b = [t[3] as f64, t[4] as f64, t[5] as f64];
            let c = [t[6] as f64, t[7] as f64, t[8] as f64];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt()
        })
        .sum()
}

pub(super) fn saved(session: &PlaterSession) -> Vec<u8> {
    session.save_project(&ConfigOverrides::default()).unwrap()
}

pub(super) fn nearest(actual: [f64; 3], expected: [f64; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (a - e).abs() < 2e-2)
}
