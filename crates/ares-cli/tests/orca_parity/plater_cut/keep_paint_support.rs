//! Shared fixtures for the KeepPaint and cut identity tests.
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::process::Command;

use ares_core::{ConfigOverrides, PlaterSession, paint_summary};
use serde_json::{Value, json};
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::native_environment;
use crate::runner::repo_root;

use super::super::super::plater_archive::rewrite_archive;

pub(super) const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
pub(super) const TWO_INSTANCES: &str = "tests/parity/planar-cut/clone-two-instance.3mf";
pub(super) const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";
pub(super) const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-z-two-objects.3mf";

pub(super) fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

pub(super) fn paint_triangles(text: &str) -> String {
    const ATTRIBUTES: [&str; 4] = [
        " paint_supports=\"8\"",
        " paint_seam=\"4\"",
        " paint_color=\"8\"",
        " paint_fuzzy_skin=\"4\"",
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut ordinal = 0;
    while let Some(start) = rest.find("<triangle ") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find("/>") else {
            out.push_str(after);
            return out;
        };
        if ordinal < ATTRIBUTES.len() {
            out.push_str(&after[..end]);
            out.push_str(ATTRIBUTES[ordinal]);
            out.push_str("/>");
        } else {
            out.push_str(&after[..end + 2]);
        }
        ordinal += 1;
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

pub(super) fn painted(input: &[u8]) -> Vec<u8> {
    rewrite_archive(input, |name, text| {
        (name.starts_with("3D/Objects/") && name.ends_with(".model")).then(|| paint_triangles(text))
    })
}

pub(super) fn with_cut_information(input: &[u8], objects: &[(u64, u64, u64)]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let options = SimpleFileOptions::DEFAULT.compression_method(entry.compression());
        if entry
            .name()
            .eq_ignore_ascii_case("Metadata/cut_information.xml")
        {
            continue;
        }
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n");
    for (index, (id, checksum, connectors)) in objects.iter().enumerate() {
        xml.push_str(&format!(
            " <object id=\"{}\">\n  <cut_id id=\"{id}\" check_sum=\"{checksum}\" connectors_cnt=\"{connectors}\"/>\n </object>\n",
            index + 1
        ));
    }
    xml.push_str("</objects>");
    writer
        .start_file("Metadata/cut_information.xml", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

pub(super) struct Probe {
    binary: PathBuf,
    resources: PathBuf,
}

impl Probe {
    pub(super) fn from_env() -> Option<Self> {
        let binary = native_environment::binary("ARES_ORCA_CUT_PLANE_BIN")?;
        let package = binary.ancestors().nth(2).unwrap();
        let resources = package.join("share/cut-plane/resources");
        assert!(
            resources.is_dir(),
            "missing cut-plane resources {resources:?}"
        );
        Some(Self { binary, resources })
    }

    pub(super) fn run(&self, input: &[u8], request: Value) -> (Value, Vec<u8>) {
        let root = tempfile::Builder::new()
            .prefix("cut-keep-probe-")
            .tempdir()
            .unwrap();
        let input_path = root.path().join("input.3mf");
        let request_path = root.path().join("request.json");
        let output_path = root.path().join("output.3mf");
        let receipt_path = root.path().join("receipt.json");
        let data = root.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(&input_path, input).unwrap();
        std::fs::write(&request_path, serde_json::to_vec(&request).unwrap()).unwrap();
        let output = Command::new(&self.binary)
            .arg(&request_path)
            .arg(&input_path)
            .arg(&self.resources)
            .arg(&data)
            .arg(&output_path)
            .arg(&receipt_path)
            .output()
            .unwrap();
        let receipt: Value =
            serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
        assert!(
            output.status.success(),
            "cut probe failed: {:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(receipt["ok"], true, "cut probe receipt: {receipt}");
        (receipt, std::fs::read(&output_path).unwrap())
    }
}

pub(super) fn request(operation: &str, bed_z: f64) -> Value {
    json!({
        "operation": operation,
        "plane": { "center": [135.5, 136.0, bed_z], "rotation_degrees": [0.0, 0.0, 0.0] },
        "upper": { "keep": true, "place_on_cut": true, "flip": false },
        "lower": { "keep": true, "place_on_cut": false, "flip": false },
        "to_parts": false,
        "keep_paint": false,
        "snap": { "space": 0.3, "bulge": 0.15 },
    })
}

pub(super) fn object_paint(archive: &[u8]) -> Value {
    let session = PlaterSession::load(archive.to_vec()).unwrap();
    paint_summary(session.project(), &[]).unwrap()["objects"].clone()
}

pub(super) fn assert_paint_matches(
    input: &[u8],
    cut: impl FnOnce(&mut PlaterSession),
    probe_request: Value,
) {
    let probe = Probe::from_env().unwrap();
    let (_, native) = probe.run(input, probe_request);
    let native_paint = object_paint(&native);

    let mut session = PlaterSession::load(input.to_vec()).unwrap();
    cut(&mut session);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let ares_paint = object_paint(&saved);
    assert_eq!(ares_paint, native_paint);
}

pub(super) fn plane_request(keep_paint: bool, keep_as_parts: bool) -> Value {
    plane_request_at([135.5, 136.0, 5.0], keep_paint, keep_as_parts)
}

pub(super) fn plane_request_at(center: [f64; 3], keep_paint: bool, keep_as_parts: bool) -> Value {
    let mut value = request("plane", center[2]);
    value["plane"]["center"] = json!(center);
    value["to_parts"] = json!(keep_as_parts);
    value["keep_paint"] = json!(keep_paint);
    value["upper"]["place_on_cut"] = json!(!keep_as_parts);
    value
}

pub(super) fn cut_entries(archive: &[u8]) -> Vec<(u64, u64, u64)> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let Ok(mut file) = zip.by_name("Metadata/cut_information.xml") else {
        return Vec::new();
    };
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    let mut entries = Vec::new();
    for fragment in text.split("<cut_id ").skip(1) {
        let parse = |key: &str| -> u64 {
            let start = fragment.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
            fragment[start..start + fragment[start..].find('"').unwrap()]
                .parse()
                .unwrap()
        };
        entries.push((parse("id"), parse("check_sum"), parse("connectors_cnt")));
    }
    entries
}

pub(super) fn probe_identities(receipt: &Value) -> Vec<(u64, u64, u64)> {
    let entries = receipt["objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|object| {
            let id = object["cut_id"].as_u64().unwrap();
            let checksum = object["cut_checksum"].as_u64().unwrap();
            let connectors = object["cut_connectors_count"].as_u64().unwrap();
            if id == 0 {
                (0, 1, 0)
            } else {
                (id, checksum, connectors)
            }
        })
        .collect::<Vec<_>>();
    if entries.iter().all(|&(id, _, _)| id == 0) {
        return Vec::new();
    }
    entries
}

pub(super) fn identities_match(
    keep_id: bool,
    probe: Vec<(u64, u64, u64)>,
    ares: Vec<(u64, u64, u64)>,
) {
    assert_eq!(probe.len(), ares.len());
    for ((pid, psum, pconn), (aid, asum, aconn)) in probe.iter().zip(&ares) {
        if *pid == 0 {
            assert_eq!((*aid, *asum, *aconn), (0, 1, 0));
        } else {
            if keep_id {
                assert_eq!(aid, pid);
            } else {
                assert_ne!(*aid, 0);
            }
            assert_eq!((*asum, *aconn), (*psum, *pconn));
        }
    }
}
