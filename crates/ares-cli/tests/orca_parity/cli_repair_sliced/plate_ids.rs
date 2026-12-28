use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read as _, Write as _},
    path::{Path, PathBuf},
};

use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::{box_mesh, resaved_by_native, run, stock_presets};
use crate::{OrcaRunner, artifacts};

type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

fn open_box() -> Mesh {
    let (vertices, mut triangles) = box_mesh([0.0, 0.0, 0.0], [20.0, 20.0, 10.0]);
    triangles.pop();
    (vertices, triangles)
}

fn obj_bytes((vertices, triangles): Mesh) -> Vec<u8> {
    let mut text = String::from("o open_box\n");
    for [x, y, z] in vertices {
        text.push_str(&format!("v {x} {y} {z}\n"));
    }
    for [a, b, c] in triangles {
        text.push_str(&format!("f {} {} {}\n", a + 1, b + 1, c + 1));
    }
    text.into_bytes()
}

fn amf_bytes((vertices, triangles): Mesh) -> Vec<u8> {
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| {
            format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>{z}</z></coordinates></vertex>")
        })
        .collect::<String>();
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("<triangle><v1>{a}</v1><v2>{b}</v2><v3>{c}</v3></triangle>"))
        .collect::<String>();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices>{vertices}</vertices><volume>{triangles}</volume></mesh></object></amf>"
    )
    .into_bytes()
}

fn plain_3mf_bytes((vertices, triangles): Mesh) -> Vec<u8> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/export-stl-plain-raw/plain.3mf");
    let mut source = ZipArchive::new(Cursor::new(fs::read(base).unwrap())).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
        .collect::<String>();
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect::<String>();
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        out.start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let xml = splice(
                &splice(&xml, "vertices", &vertices),
                "triangles",
                &triangles,
            );
            out.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut out).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn splice(xml: &str, tag: &str, body: &str) -> String {
    let open = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
    let close = xml.find(&format!("</{tag}>")).unwrap();
    format!("{}{body}{}", &xml[..open], &xml[close..])
}

fn plate_ids(archive: &Path) -> Vec<u64> {
    let mut zip = ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
    let mut text = String::new();
    zip.by_name("Metadata/plate_1.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    value["bbox_objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|object| object["id"].as_u64().unwrap())
        .collect()
}

fn run_slice(root: &Path, bin: &Path, label: &str, inputs: &[&Path]) -> PathBuf {
    let mut argv: Vec<OsString> = [
        "--debug",
        "0",
        "--orient",
        "0",
        "--slice",
        "1",
        "--repair",
        "--outputdir",
        "out",
        "--export-3mf",
        "archive.3mf",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.extend(stock_presets());
    argv.extend(inputs.iter().map(|path| path.as_os_str().to_owned()));
    let result = run(bin, root, label, &argv);
    assert_eq!(
        result.status.code(),
        Some(0),
        "{label} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    root.join(label).join("cwd/out/archive.3mf")
}

#[test]
fn repaired_volume_print_object_ids_match_native_on_sliced_exports() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("repair-print-ids-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mesh = open_box();
    let dir = root.join("in");
    fs::create_dir_all(&dir).unwrap();
    let obj = dir.join("open.obj");
    let amf = dir.join("open.amf");
    let plain = dir.join("plain.3mf");
    let raw_saved = dir.join("raw.3mf");
    fs::write(&obj, obj_bytes(mesh.clone())).unwrap();
    fs::write(&amf, amf_bytes(mesh.clone())).unwrap();
    fs::write(&plain, plain_3mf_bytes(mesh.clone())).unwrap();
    fs::write(&raw_saved, plain_3mf_bytes(mesh)).unwrap();
    let saved = resaved_by_native(&runner, &root, &raw_saved);
    let cases: Vec<(&str, Vec<&Path>)> = vec![
        ("obj", vec![obj.as_path()]),
        ("amf", vec![amf.as_path()]),
        ("plain", vec![plain.as_path()]),
        ("saved", vec![saved.as_path()]),
        ("list", vec![obj.as_path(), amf.as_path()]),
    ];
    for (label, inputs) in cases {
        let case = root.join(label);
        fs::create_dir_all(&case).unwrap();
        let native = run_slice(&case, runner.bin(), "native", &inputs);
        let ares = run_slice(
            &case,
            Path::new(env!("CARGO_BIN_EXE_ares")),
            "ares",
            &inputs,
        );
        let expected = plate_ids(&native);
        assert!(!expected.is_empty(), "{label}: empty plate objects");
        assert_eq!(plate_ids(&ares), expected, "{label}: print object ids");
    }
}
