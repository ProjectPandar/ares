use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn stl_mesh(stl: &[u8]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let facets = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut index = |point: [f32; 3]| {
        if let Some(position) = vertices.iter().position(|prior| *prior == point) {
            position as u32
        } else {
            vertices.push(point);
            (vertices.len() - 1) as u32
        }
    };
    for facet in 0..facets {
        let start = 84 + facet * 50 + 12;
        let points = std::array::from_fn::<_, 3, _>(|corner| {
            let base = start + corner * 12;
            std::array::from_fn::<_, 3, _>(|axis| {
                f32::from_le_bytes(
                    stl[base + axis * 4..base + axis * 4 + 4]
                        .try_into()
                        .unwrap(),
                )
            })
        });
        triangles.push(points.map(&mut index));
    }
    (vertices, triangles)
}

fn hole_model() -> String {
    let stl = fs::read(parity_fixture("cli-info/cube10-open.stl")).unwrap();
    let (vertices, triangles) = stl_mesh(&stl);
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
        .collect::<String>();
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect::<String>();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources><object id=\"2\" type=\"model\"><mesh><vertices>{vertices}</vertices><triangles>{triangles}</triangles></mesh></object></resources></model>"
    )
}

fn saved_broken() -> Vec<u8> {
    let source = fs::read(parity_fixture("saved-painted/pshared.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        match name.as_str() {
            "3D/3dmodel.model" => {
                let text = String::from_utf8(bytes).unwrap();
                let start = text
                    .rfind("<component p:path=\"/3D/Objects/cube10.stl_1.model\"")
                    .unwrap();
                let end = text[start..].find("/>").unwrap() + start + 2;
                let replacement = "<component p:path=\"/3D/Objects/hole.model\" objectid=\"2\" p:UUID=\"00a1b2c3-0000-4000-8000-000000000001\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>";
                bytes = format!("{}{}{}", &text[..start], replacement, &text[end..]).into_bytes();
            }
            "3D/_rels/3dmodel.model.rels" => {
                let text = String::from_utf8(bytes).unwrap();
                bytes = text
                    .replace(
                        "</Relationships>",
                        " <Relationship Target=\"/3D/Objects/hole.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n</Relationships>",
                    )
                    .into_bytes();
            }
            _ => {}
        }
        out.start_file(&name, options).unwrap();
        out.write_all(&bytes).unwrap();
        if name == "3D/_rels/3dmodel.model.rels" {
            out.start_file("3D/Objects/hole.model", options).unwrap();
            out.write_all(hole_model().as_bytes()).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn assembled_ground_face_point_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-ground-stl-")
        .tempdir()
        .unwrap();
    let input = saved_broken();
    for (label, args) in [
        (
            "assemble-ground",
            vec![
                "--assemble",
                "--ground-face-point",
                "5,5,5",
                "--export-stl",
                "in.3mf",
            ],
        ),
        (
            "ground-assemble",
            vec![
                "--ground-face-point",
                "5,5,5",
                "--assemble",
                "--export-stl",
                "in.3mf",
            ],
        ),
        ("assemble", vec!["--assemble", "--export-stl", "in.3mf"]),
    ] {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("in.3mf"), &input).unwrap();
        }
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_eq!(native.code, Some(0), "{label}: native");
        assert_eq!(ares.code, Some(0), "{label}: ares {}", ares.stderr);
        let native_stl = native_dir.join("out/stl/obj_1_Assembly.stl");
        let ares_stl = ares_dir.join("out/stl/obj_1_Assembly.stl");
        assert_eq!(
            fs::read(&ares_stl).unwrap(),
            fs::read(&native_stl).unwrap(),
            "{label}: STL bytes"
        );
    }
}
