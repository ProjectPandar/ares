//! Simplify apply follows `keep_painting` (`GLGizmoSimplify.cpp:562-571`): off clears every
//! object volume's painting; on keeps the worked model part's exact four annotation maps through
//! `save_painting` / `restore_painting` (upstream probe), and leaves the new mesh unpainted when
//! `save_painting` returns nothing (non-model part or empty old mesh).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use ares_core::{ConfigOverrides, IndexedTriangleSet, PlaterSession, its_quadric_edge_collapse};
use quick_xml::{Reader, events::Event};

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");

fn read_member(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name(name).unwrap();
    let mut text = String::new();
    member.read_to_string(&mut text).unwrap();
    text
}

fn rewrite_member(bytes: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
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

fn with_all_painting() -> Vec<u8> {
    let mut bytes = PAINTED.to_vec();
    let names: Vec<String> = {
        let archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        archive
            .file_names()
            .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
            .map(str::to_owned)
            .collect()
    };
    for name in names {
        bytes = rewrite_member(&bytes, &name, |xml| {
            let start = xml.find("<triangle ").unwrap();
            let end = start + xml[start..].find("/>").unwrap();
            format!(
                "{} paint_supports=\"4\" paint_seam=\"4\" paint_fuzzy_skin=\"4\"{}",
                &xml[..end],
                &xml[end..]
            )
        });
    }
    bytes
}

fn with_non_model_part(bytes: &[u8]) -> Vec<u8> {
    rewrite_member(bytes, "Metadata/model_settings.config", |xml| {
        xml.replacen("subtype=\"normal_part\"", "subtype=\"negative_part\"", 1)
    })
}

fn simplify_volume(session: &PlaterSession, object: usize, volume_id: u32) -> IndexedTriangleSet {
    let volume = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == volume_id)
        .unwrap();
    let mut mesh = IndexedTriangleSet {
        vertices: volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect(),
        indices: volume.mesh().triangles().to_vec(),
    };
    its_quadric_edge_collapse(&mut mesh, 10, None, || Ok::<(), ()>(()), |_| {}).unwrap();
    mesh
}

fn object_volumes(session: &PlaterSession) -> (u32, Vec<u32>) {
    let object = &session.project().objects()[0];
    (
        object.id(),
        object.volumes().iter().map(|v| v.id()).collect(),
    )
}

fn paint_counts(session: &PlaterSession, object: u32, volumes: &[u32]) -> Vec<Vec<u32>> {
    volumes
        .iter()
        .map(|&volume| {
            session
                .painted_facets(object, volume)
                .unwrap()
                .counts
                .to_vec()
        })
        .collect()
}

fn saved_paint_attributes(session: &PlaterSession) -> Vec<String> {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    archive
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .map(|name| read_member(&saved, name))
        .collect()
}

fn empty_maps() -> BTreeMap<String, BTreeMap<usize, String>> {
    [
        "paint_color",
        "paint_supports",
        "paint_seam",
        "paint_fuzzy_skin",
    ]
    .into_iter()
    .map(|name| (name.to_owned(), BTreeMap::new()))
    .collect()
}

fn model_maps_by_object(
    session: &PlaterSession,
) -> BTreeMap<usize, BTreeMap<String, BTreeMap<usize, String>>> {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    let mut models: BTreeMap<usize, BTreeMap<String, BTreeMap<usize, String>>> = BTreeMap::new();
    for name in archive.file_names() {
        if !name.starts_with("3D/Objects/") || !name.ends_with(".model") {
            continue;
        }
        let xml = read_member(&saved, name);
        let mut reader = Reader::from_str(&xml);
        let mut current: Option<usize> = None;
        let mut triangle = 0usize;
        loop {
            match reader.read_event().unwrap() {
                Event::Start(start) | Event::Empty(start)
                    if start.local_name().as_ref() == b"object" =>
                {
                    let id = start
                        .attributes()
                        .find(|attribute| {
                            attribute
                                .as_ref()
                                .is_ok_and(|attribute| attribute.key.as_ref() == b"id")
                        })
                        .unwrap()
                        .unwrap();
                    current = Some(
                        String::from_utf8(id.value.as_ref().to_vec())
                            .unwrap()
                            .parse()
                            .unwrap(),
                    );
                    triangle = 0;
                    models.entry(current.unwrap()).or_insert_with(empty_maps);
                }
                Event::End(end) if end.local_name().as_ref() == b"object" => current = None,
                Event::Start(start) | Event::Empty(start)
                    if start.local_name().as_ref() == b"triangle" =>
                {
                    let Some(id) = current else { continue };
                    let maps = models.entry(id).or_insert_with(empty_maps);
                    for attribute in start.attributes() {
                        let attribute = attribute.unwrap();
                        let key = String::from_utf8(attribute.key.as_ref().to_vec()).unwrap();
                        if let Some(map) = maps.get_mut(&key) {
                            let value =
                                String::from_utf8(attribute.value.as_ref().to_vec()).unwrap();
                            map.insert(triangle, value);
                        }
                    }
                    triangle += 1;
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    models
}

fn probe_maps(
    probe: &Path,
    fixture: &[u8],
    simplified: &IndexedTriangleSet,
) -> BTreeMap<String, BTreeMap<usize, String>> {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("input.3mf");
    let raw = temp.path().join("new.raw");
    let output = temp.path().join("maps.json");
    let data = temp.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(&input, fixture).unwrap();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(simplified.vertices.len() as u32).to_le_bytes());
    for vertex in &simplified.vertices {
        for value in vertex {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&(simplified.indices.len() as u32).to_le_bytes());
    for triangle in &simplified.indices {
        for value in triangle {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    fs::write(&raw, bytes).unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("OrcaSlicer/resources");
    let status = Command::new(probe)
        .args(["simplify-with-keep-painting"])
        .arg(&input)
        .arg(&raw)
        .arg(&output)
        .arg(resources)
        .arg(&data)
        .status()
        .unwrap();
    assert!(status.success(), "probe failed in {:?}", temp.path());
    let json: serde_json::Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    ["supported", "seam", "mmu", "fuzzy"]
        .into_iter()
        .map(|name| {
            let map = json[name]
                .as_object()
                .unwrap()
                .iter()
                .map(|(triangle, codes)| {
                    (
                        triangle.parse::<usize>().unwrap(),
                        codes.as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            (name.to_owned(), map)
        })
        .collect()
}

fn assert_maps_match(
    ares: &BTreeMap<String, BTreeMap<usize, String>>,
    probe: &BTreeMap<String, BTreeMap<usize, String>>,
) {
    for (ares_name, probe_name) in [
        ("paint_supports", "supported"),
        ("paint_seam", "seam"),
        ("paint_color", "mmu"),
        ("paint_fuzzy_skin", "fuzzy"),
    ] {
        assert_eq!(ares[ares_name], probe[probe_name], "{ares_name}");
    }
}

#[test]
fn simplify_clears_painting_when_keep_painting_is_off() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    assert!(
        paint_counts(&session, object, &volumes)
            .iter()
            .flatten()
            .any(|&c| c > 0)
    );
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified, false)
        .unwrap();
    assert!(removed);
    for counts in paint_counts(&session, object, &volumes) {
        assert!(counts.iter().all(|&count| count == 0), "{counts:?}");
    }
    for model in saved_paint_attributes(&session) {
        for attribute in [
            "paint_color=",
            "paint_supports=",
            "paint_seam=",
            "paint_fuzzy_skin=",
        ] {
            assert!(!model.contains(attribute), "{attribute}");
        }
    }
}

#[test]
fn simplify_keep_painting_matches_upstream_probe_exact_maps() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified.clone(), true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().any(|map| !map.is_empty()));
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
    let Some(probe) = std::env::var_os("ARES_SIMPLIFY_PAINT_BIN").map(PathBuf::from) else {
        eprintln!("SKIPPED: ARES_SIMPLIFY_PAINT_BIN absent; probe map comparison not executed");
        return;
    };
    let probe = probe_maps(&probe, &with_all_painting(), &simplified);
    assert_maps_match(worked, &probe);
}

#[test]
fn simplify_keep_painting_non_model_part_leaves_new_mesh_unpainted() {
    let fixture = with_non_model_part(&with_all_painting());
    let mut session = PlaterSession::load(fixture.clone()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified.clone(), true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().all(|map| map.is_empty()), "{worked:?}");
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
    if let Some(probe) = std::env::var_os("ARES_SIMPLIFY_PAINT_BIN").map(PathBuf::from) {
        let probe = probe_maps(&probe, &fixture, &simplified);
        assert_maps_match(worked, &probe);
    }
}
