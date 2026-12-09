use std::{fs, io::Cursor, io::Read, io::Write};

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    Fields, OrcaRunner, fixture_with_source, native_save, source_fields, unsliced_cli::run_ares,
};

#[path = "implicit_offsets/sliced_cli.rs"]
mod sliced_cli;

const MAIN_MODEL: &str = "3D/3dmodel.model";
const CHILD_MODEL: &str = "3D/Objects/part-11.model";
const AXES: [&str; 3] = ["source_offset_x", "source_offset_y", "source_offset_z"];
const SOURCE: Fields<'static> = &[
    ("source_file", "Witness.stl"),
    ("source_object_id", "2"),
    ("source_volume_id", "3"),
];
const CENTERED: [i32; 3] = [0, 0, -3];
const STOCK: [i32; 3] = [0, 0, 0];
const SHIFTED: [i32; 3] = [4, -2, 1];

#[test]
fn fills_omitted_source_axes_from_the_stock_mesh() {
    compare(STOCK, [None; 3], ["0", "0", "3"]);
}

#[test]
fn fills_omitted_source_axes_from_the_shifted_mesh() {
    compare(SHIFTED, [None; 3], ["4", "-2", "4"]);
}

#[test]
fn fills_only_the_omitted_source_axis() {
    compare(SHIFTED, [Some("0"), Some("0.5"), None], ["0", "0.5", "4"]);
}

#[test]
fn retains_complete_source_offsets_on_the_stock_mesh() {
    compare(STOCK, [Some("0"), Some("0"), Some("3")], ["0", "0", "3"]);
}

#[test]
fn retains_complete_source_offsets_on_the_shifted_mesh() {
    compare(
        SHIFTED,
        [Some("4"), Some("-2"), Some("4")],
        ["4", "-2", "4"],
    );
}

#[test]
fn retains_complete_source_offsets_distinct_from_the_local_center() {
    compare(
        SHIFTED,
        [Some("0"), Some("0.5"), Some("4")],
        ["0", "0.5", "4"],
    );
}

#[test]
fn retains_explicit_zero_source_offsets_on_the_shifted_mesh() {
    compare(SHIFTED, [Some("0"); 3], ["0"; 3]);
}

#[test]
fn fills_omitted_source_axes_with_zero_for_a_centered_mesh() {
    compare(CENTERED, [None; 3], ["0"; 3]);
}

fn compare(shift: [i32; 3], offsets: [Option<&str>; 3], expected: [&str; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "implicit part source offsets require Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let (input, geom) = offset_fixture(shift, offsets);
    fs::write(work.join("input.3mf"), input).unwrap();

    let native = native_save(&runner, "input.3mf", "native.3mf");
    let native_resaved = native_save(&runner, "native.3mf", "native-resaved.3mf");
    let fields = expected_fields(expected);
    for bytes in [&native, &native_resaved] {
        assert_eq!(world_mesh(bytes), geom, "Native geometry in {work:?}");
        assert_eq!(
            source_fields(bytes),
            fields,
            "Native source fields in {work:?}"
        );
    }

    run_ares(
        work,
        ["--arrange", "0", "--export-3mf", "ares.3mf", "input.3mf"],
    );
    run_ares(
        work,
        [
            "--arrange",
            "0",
            "--export-3mf",
            "ares-resaved.3mf",
            "ares.3mf",
        ],
    );
    let ares = fs::read(work.join("ares.3mf")).unwrap();
    let ares_resaved = fs::read(work.join("ares-resaved.3mf")).unwrap();
    for bytes in [&ares, &ares_resaved] {
        assert_eq!(world_mesh(bytes), geom, "Ares geometry in {work:?}");
    }
    assert_eq!(
        (source_fields(&ares), source_fields(&ares_resaved)),
        (fields.clone(), fields),
        "Ares source fields on save and resave in {work:?}"
    );
}

fn offset_fixture(shift: [i32; 3], offsets: [Option<&str>; 3]) -> (Vec<u8>, WorldMesh) {
    let mut fields = SOURCE.to_vec();
    fields.extend(
        AXES.into_iter()
            .zip(offsets)
            .filter_map(|(key, value)| Some((key, value?))),
    );
    let stock = fixture_with_source(&fields);
    let input = shifted_fixture(&stock, shift);
    let geom = world_mesh(&stock);
    assert_eq!(
        world_mesh(&input),
        geom,
        "fixture world-space geometry changed"
    );
    (input, geom)
}

fn expected_fields(expected: [&str; 3]) -> Vec<(String, String)> {
    let mut fields: Vec<_> = SOURCE
        .iter()
        .copied()
        .chain(AXES.into_iter().zip(expected))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    fields.sort_unstable();
    fields
}

fn shifted_fixture(bytes: &[u8], shift: [i32; 3]) -> Vec<u8> {
    const COMPONENT: &str = "<component objectid=\"11\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"";
    if shift == STOCK {
        return bytes.to_vec();
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let [x, y, z] = shift.map(|distance| -distance);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name != MAIN_MODEL && name != CHILD_MODEL {
            writer.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let xml = if name == MAIN_MODEL {
            assert_eq!(xml.matches(COMPONENT).count(), 1);
            let transform =
                format!("<component objectid=\"11\" transform=\"1 0 0 0 1 0 0 0 1 {x} {y} {z}\"");
            xml.replace(COMPONENT, &transform)
        } else {
            shift_vertices(&xml, shift)
        };
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn shift_vertices(xml: &str, shift: [i32; 3]) -> String {
    let (prefix, rest) = xml.split_once("<vertices>").unwrap();
    let (vertices, suffix) = rest.split_once("</vertices>").unwrap();
    let shifted = vertices
        .split_inclusive('>')
        .map(|vertex| {
            let values: Vec<_> = vertex.split('"').skip(1).step_by(2).collect();
            let [x, y, z] = values.as_slice() else {
                panic!("unexpected fixture vertex: {vertex}")
            };
            let [x, y, z] = [x, y, z].map(|value| value.parse::<i32>().unwrap());
            let [dx, dy, dz] = shift;
            format!(
                "<vertex x=\"{}\" y=\"{}\" z=\"{}\" />",
                x + dx,
                y + dy,
                z + dz
            )
        })
        .collect::<String>();
    format!("{prefix}<vertices>{shifted}</vertices>{suffix}")
}

#[derive(Debug, Default, PartialEq)]
struct WorldMesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn world_mesh(bytes: &[u8]) -> WorldMesh {
    let zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert!(!zip.file_names().any(|name| name.ends_with(".gcode")));
    decode_world_mesh(zip)
}

fn decode_world_mesh(mut zip: ZipArchive<Cursor<&[u8]>>) -> WorldMesh {
    let mut mesh = WorldMesh::default();
    let mut translations = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        if !entry.name().ends_with(".model") {
            continue;
        }
        let mut xml = Vec::new();
        entry.read_to_end(&mut xml).unwrap();
        scan_model(&xml, &mut mesh, &mut translations);
    }
    let [a, b] = translations.as_slice() else {
        panic!("expected one component and build item")
    };
    assert!(!mesh.vertices.is_empty() && !mesh.triangles.is_empty());
    for vertex in &mut mesh.vertices {
        for axis in 0..3 {
            vertex[axis] += a[axis] + b[axis];
        }
    }
    mesh
}

fn scan_model(xml: &[u8], mesh: &mut WorldMesh, translations: &mut Vec<[f64; 3]>) {
    let mut reader = Reader::from_reader(xml);
    loop {
        let node = match reader.read_event().unwrap() {
            Event::Start(node) | Event::Empty(node) => node,
            Event::Eof => break,
            _ => continue,
        };
        match node.local_name().as_ref() {
            b"vertex" => mesh
                .vertices
                .push(["x", "y", "z"].map(|key| attr(&node, key).parse().unwrap())),
            b"triangle" => mesh
                .triangles
                .push(["v1", "v2", "v3"].map(|key| attr(&node, key).parse().unwrap())),
            b"component" | b"item" => translations.push(translation(&node)),
            _ => {}
        }
    }
}

fn translation(node: &BytesStart<'_>) -> [f64; 3] {
    let transform = attr(node, "transform");
    let values: Vec<f64> = transform
        .split_ascii_whitespace()
        .map(|value| value.parse().unwrap())
        .collect();
    let [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, x, y, z] = values.as_slice() else {
        panic!("expected translation, got {transform}");
    };
    [*x, *y, *z]
}

fn attr(node: &BytesStart<'_>, key: &str) -> String {
    let attribute = node.try_get_attribute(key).unwrap().unwrap();
    String::from_utf8(attribute.value.into_owned()).unwrap()
}
