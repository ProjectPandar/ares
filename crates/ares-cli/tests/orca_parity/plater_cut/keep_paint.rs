//! `CutUtils.cpp:293-305` painting preservation and `GLGizmoCut.cpp:3513-3611`
//! cut identity rules.

use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::process::Command;

use ares_core::{
    ConfigOverrides, CutFrame, CutGroove, CutPlug, CutPlugShape, CutPlugStyle, PlaterSession,
    paint_summary,
};
use serde_json::{Value, json};
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::native_environment;
use crate::runner::repo_root;

use super::super::super::plater_archive::rewrite_archive;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const TWO_INSTANCES: &str = "tests/parity/planar-cut/clone-two-instance.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";
const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-z-two-objects.3mf";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

fn paint_triangles(text: &str) -> String {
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

fn painted(input: &[u8]) -> Vec<u8> {
    rewrite_archive(input, |name, text| {
        (name.starts_with("3D/Objects/") && name.ends_with(".model")).then(|| paint_triangles(text))
    })
}

fn with_cut_information(input: &[u8], objects: &[(u64, u64, u64)]) -> Vec<u8> {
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

struct Probe {
    binary: PathBuf,
    resources: PathBuf,
}

impl Probe {
    fn from_env() -> Option<Self> {
        let binary = native_environment::binary("ARES_ORCA_CUT_GROOVE_BIN")?;
        let package = binary.ancestors().nth(2).unwrap();
        let resources = package.join("share/cut-groove/resources");
        assert!(
            resources.is_dir(),
            "missing cut-groove resources {resources:?}"
        );
        Some(Self { binary, resources })
    }

    fn run(&self, input: &[u8], request: Value) -> (Value, Vec<u8>) {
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

fn request(operation: &str, bed_z: f64) -> Value {
    json!({
        "name": "test",
        "operation": operation,
        "bed_z": bed_z,
    })
}

fn object_paint(archive: &[u8]) -> Value {
    let session = PlaterSession::load(archive.to_vec()).unwrap();
    paint_summary(session.project(), &[]).unwrap()["objects"].clone()
}

fn assert_paint_matches(input: &[u8], cut: impl FnOnce(&mut PlaterSession), probe_request: Value) {
    let probe = Probe::from_env().unwrap();
    let (_, native) = probe.run(input, probe_request);
    let native_paint = object_paint(&native);

    let mut session = PlaterSession::load(input.to_vec()).unwrap();
    cut(&mut session);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let ares_paint = object_paint(&saved);
    assert_eq!(ares_paint, native_paint);
}

fn plane_request(keep_paint: bool, keep_as_parts: bool) -> Value {
    let mut value = request("plane", 5.0);
    value["keep_upper"] = json!(true);
    value["keep_lower"] = json!(true);
    value["keep_as_parts"] = json!(keep_as_parts);
    value["keep_paint"] = json!(keep_paint);
    value["place_on_cut_upper"] = json!(!keep_as_parts);
    value["place_on_cut_lower"] = json!(false);
    value
}

#[test]
fn cut_keeps_all_facet_paint_on_both_halves_and_parts() {
    let input = painted(&read(PRISM));
    assert_paint_matches(
        &input,
        |session| {
            session.cut((0, 0), 5.0, [true, true]).unwrap();
        },
        plane_request(true, false),
    );
    assert_paint_matches(
        &input,
        |session| {
            session.cut_to_parts((0, 0), 5.0).unwrap();
        },
        plane_request(true, true),
    );
}

#[test]
fn cut_keeps_facet_paint_on_painted_multi_volume_and_multi_instance() {
    let multi_instance = painted(&read(TWO_INSTANCES));
    assert_paint_matches(
        &multi_instance,
        |session| {
            session.cut((0, 0), 5.0, [true, true]).unwrap();
        },
        plane_request(true, false),
    );
    let multi_volume = painted(&read(MULTIVOLUME));
    assert_paint_matches(
        &multi_volume,
        |session| {
            session.cut((0, 0), 5.0, [true, true]).unwrap();
        },
        plane_request(true, false),
    );
}

fn cut_entries(archive: &[u8]) -> Vec<(u64, u64, u64)> {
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

fn probe_identities(receipt: &Value) -> Vec<(u64, u64, u64)> {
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

fn identities_match(keep_id: bool, probe: Vec<(u64, u64, u64)>, ares: Vec<(u64, u64, u64)>) {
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

#[test]
fn cut_identity_updates_and_invalidation_follow_original() {
    let probe = Probe::from_env().unwrap();
    let plain = read(PRISM);

    // Fresh plain cut: InvalidateCutInfo keeps the source invalid identity.
    let (native, _) = probe.run(&plain, plane_request(false, false));
    let mut fresh = PlaterSession::load(plain.clone()).unwrap();
    fresh.cut((0, 0), 5.0, [true, true]).unwrap();
    let fresh_saved = fresh.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(false, probe_identities(&native), cut_entries(&fresh_saved));

    // Re-cut keep both preserves the id and increments the checksum.
    let recut = with_cut_information(&plain, &[(7, 1, 0)]);
    let (native, _) = probe.run(&recut, plane_request(false, false));
    let mut session = PlaterSession::load(recut.clone()).unwrap();
    session.cut((0, 0), 5.0, [true, true]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));

    // Keep only upper from a re-cut leaves the existing identity unchanged.
    let mut only_upper = plane_request(false, false);
    only_upper["keep_lower"] = json!(false);
    let (native, _) = probe.run(&recut, only_upper);
    let mut session = PlaterSession::load(recut).unwrap();
    session.cut((0, 0), 5.0, [true, false]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));
}

#[test]
fn cut_identity_connector_dowel_and_groove_re_cut_rules() {
    let probe = Probe::from_env().unwrap();
    let plain = read(PRISM);
    let recut = with_cut_information(&plain, &[(7, 1, 0)]);

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut connector_request = request("plane", 5.0);
        connector_request["has_connectors"] = json!(true);
        connector_request["connectors_cnt_delta"] = json!(1);
        connector_request["keep_paint"] = json!(false);
        let (native, _) = probe.run(input, connector_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_plug(
                (0, 0),
                5.0,
                CutPlug {
                    style: CutPlugStyle::Prism,
                    shape: CutPlugShape::Circle,
                    center: [135.5, 136.0],
                    radius: 2.0,
                    depth: 2.0,
                    radius_tolerance: 0.1,
                    height_tolerance: 0.1,
                    z_angle: 0.0,
                },
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        identities_match(keep_id, probe_identities(&native), cut_entries(&saved));
    }

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut dowel_request = request("plane", 5.0);
        dowel_request["has_connectors"] = json!(true);
        dowel_request["connectors_cnt_delta"] = json!(1);
        dowel_request["dowels_count"] = json!(1);
        let (native, _) = probe.run(input, dowel_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_dowel(
                (0, 0),
                5.0,
                ares_core::CutDowel {
                    center: [135.5, 136.0],
                    radius: 2.0,
                    depth_per_side: 2.0,
                    radius_tolerance: 0.1,
                    height_tolerance: 0.1,
                    shape: ares_core::CutDowelShape::Circle,
                    z_angle: 0.0,
                },
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let probe_entries = probe_identities(&native);
        let ares_entries = cut_entries(&saved);
        assert_eq!(probe_entries.len(), 2);
        assert_eq!(ares_entries.len(), 3);
        assert!(ares_entries.iter().all(|entry| *entry == ares_entries[0]));
        assert!(probe_entries.iter().all(|entry| *entry == probe_entries[0]));
        let (probe_id, probe_sum, probe_conn) = probe_entries[0];
        let (ares_id, ares_sum, ares_conn) = ares_entries[0];
        if keep_id {
            assert_eq!(ares_id, probe_id);
        } else {
            assert_ne!(ares_id, 0);
        }
        assert_eq!((ares_sum, ares_conn), (probe_sum, probe_conn));
    }

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut groove_request = request("groove", 5.0);
        groove_request["groove"] = json!({
            "depth": 1.0, "width": 4.0, "flaps_angle_degrees": 60.0,
            "angle_degrees": 0.0, "depth_tolerance": 0.1, "width_tolerance": 0.1,
            "count": 1, "gap": 10.0,
        });
        groove_request["inverse_zoom"] = json!(1.0);
        let (native, _) = probe.run(input, groove_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_groove(
                (0, 0),
                CutFrame {
                    center: [135.5, 136.0, 5.0],
                    rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
                CutGroove {
                    depth: 1.0,
                    width: 4.0,
                    flap_angle_degrees: 60.0,
                    groove_angle_degrees: 0.0,
                    depth_tolerance: 0.1,
                    width_tolerance: 0.1,
                    count: 1,
                    gap: 10.0,
                },
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        identities_match(keep_id, probe_identities(&native), cut_entries(&saved));
    }
}

#[test]
fn cut_identity_synchronizes_related_objects() {
    let probe = Probe::from_env().unwrap();
    let input = with_cut_information(&read(TWO_OBJECTS), &[(7, 1, 0), (7, 1, 0)]);
    let mut request = plane_request(false, false);
    request["bed_z"] = json!(-5.0);
    let (native, _) = probe.run(&input, request);
    let mut session = PlaterSession::load(input).unwrap();
    session.cut((0, 0), -5.0, [true, true]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));
}
