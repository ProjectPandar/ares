//! Shared fixtures and saved-3MF painting helpers for the simplify keep_painting tests.
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};

use ares_core::{ConfigOverrides, IndexedTriangleSet, PlaterSession, its_quadric_edge_collapse};
use quick_xml::{Reader, events::Event};

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");

pub(crate) fn read_member(bytes: &[u8], name: &str) -> String {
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

pub(crate) fn with_all_painting() -> Vec<u8> {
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

pub(crate) fn with_non_model_part(bytes: &[u8]) -> Vec<u8> {
    rewrite_member(bytes, "Metadata/model_settings.config", |xml| {
        xml.replacen("subtype=\"normal_part\"", "subtype=\"negative_part\"", 1)
    })
}

pub(crate) fn simplify_volume(
    session: &PlaterSession,
    object: usize,
    volume_id: u32,
) -> IndexedTriangleSet {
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

pub(crate) fn object_volumes(session: &PlaterSession) -> (u32, Vec<u32>) {
    let object = &session.project().objects()[0];
    (
        object.id(),
        object.volumes().iter().map(|v| v.id()).collect(),
    )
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

struct ModelMaps {
    models: BTreeMap<usize, BTreeMap<String, BTreeMap<usize, String>>>,
    current: Option<usize>,
    triangle: usize,
}

fn object_id(start: &quick_xml::events::BytesStart<'_>) -> usize {
    for attribute in start.attributes() {
        let attribute = attribute.unwrap();
        if attribute.key.as_ref() == b"id" {
            return String::from_utf8(attribute.value.as_ref().to_vec())
                .unwrap()
                .parse()
                .unwrap();
        }
    }
    panic!("object has no id");
}

fn record_triangle(start: &quick_xml::events::BytesStart<'_>, state: &mut ModelMaps) {
    let Some(id) = state.current else { return };
    let maps = state.models.entry(id).or_insert_with(empty_maps);
    for attribute in start.attributes() {
        let attribute = attribute.unwrap();
        let key = String::from_utf8(attribute.key.as_ref().to_vec()).unwrap();
        if let Some(map) = maps.get_mut(&key) {
            let value = String::from_utf8(attribute.value.as_ref().to_vec()).unwrap();
            map.insert(state.triangle, value);
        }
    }
    state.triangle += 1;
}

fn record_event(event: Event<'_>, state: &mut ModelMaps) {
    match event {
        Event::Start(start) | Event::Empty(start) if start.local_name().as_ref() == b"object" => {
            let id = object_id(&start);
            state.current = Some(id);
            state.triangle = 0;
            state.models.entry(id).or_insert_with(empty_maps);
        }
        Event::End(end) if end.local_name().as_ref() == b"object" => state.current = None,
        Event::Start(start) | Event::Empty(start) if start.local_name().as_ref() == b"triangle" => {
            record_triangle(&start, state);
        }
        _ => {}
    }
}

pub(crate) fn model_maps_by_object(
    session: &PlaterSession,
) -> BTreeMap<usize, BTreeMap<String, BTreeMap<usize, String>>> {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    let mut state = ModelMaps {
        models: BTreeMap::new(),
        current: None,
        triangle: 0,
    };
    for name in archive.file_names() {
        if !name.starts_with("3D/Objects/") || !name.ends_with(".model") {
            continue;
        }
        let xml = read_member(&saved, name);
        let mut reader = Reader::from_str(&xml);
        loop {
            let event = reader.read_event().unwrap();
            let eof = matches!(&event, Event::Eof);
            record_event(event, &mut state);
            if eof {
                break;
            }
        }
    }
    state.models
}
