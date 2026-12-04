use std::{collections::BTreeMap, fs, io::Cursor, io::Read, path::Path};

use ares_core::load_project;
use quick_xml::{Reader, XmlVersion, events::Event};
use serde::Deserialize;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export};

const FIXTURE: &[u8] =
    include_bytes!("../../../../../tests/parity/sliced-shared-mesh/owner-reuse.3mf");
const SOLE: &[u8] = include_bytes!("../../../../../tests/parity/sliced-shared-mesh/sole-owner.3mf");
const MAIN: &str = "3D/3dmodel.model";
const RELS: &str = "3D/_rels/3dmodel.model.rels";
const SOURCES: [[&str; 7]; 2] = [
    ["Test Part 1", "Part-1.stl", "3", "8", "4", "0", "4"],
    ["Test Part 2", "Part-2.stl", "4", "9", "8.5", "0", "0"],
];

type Attributes = BTreeMap<String, String>;

#[test]
fn reuses_one_mesh_resource_for_two_saved_parts() {
    compare(FIXTURE, graph("2", &["1"], &["1", "1"]), 51);
}

#[test]
fn retains_two_separately_loaded_identical_meshes() {
    let input = rewrite_project(FIXTURE, |name, xml| {
        let marker = "<metadata key=\"mesh_shared\" value=\"11\" />";
        if name == SETTINGS {
            assert_eq!(xml.matches(marker).count(), 1);
            xml.replacen(marker, "", 1)
        } else {
            xml.to_owned()
        }
    });
    compare(&input, graph("3", &["1", "2"], &["1", "2"]), 51);
}

#[test]
fn retains_one_resource_for_a_sole_part() {
    compare(SOLE, graph("2", &["1"], &["1"]), 37);
}

fn compare(input: &[u8], expected: ResourceGraph, print_id: u32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("shared mesh resources require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    let geometry = world_parts(input);
    for output in [&native, &ares] {
        assert_eq!(world_parts(output), geometry, "world geometry in {work:?}");
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty() && motion_commands(&ares) == motion,
        "ordered motion in {work:?}"
    );
    let (native_graph, native_parts) = inspect(&native, print_id);
    let (ares_graph, ares_parts) = inspect(&ares, print_id);
    let fields = &SOURCES[..expected.components.len()];
    assert_eq!(native_parts.source, fields, "Native provenance in {work:?}");
    assert_eq!(ares_parts, native_parts, "saved part records in {work:?}");
    assert_eq!(
        native_graph, expected,
        "Native shared mesh resource graph in {work:?}"
    );
    assert_eq!(
        ares_graph, expected,
        "Ares shared mesh resource graph in {work:?}"
    );
}

#[derive(Debug, PartialEq)]
pub(super) struct ResourceGraph {
    parent: String,
    definitions: Vec<String>,
    components: Vec<String>,
}

pub(super) fn graph(parent: &str, definitions: &[&str], components: &[&str]) -> ResourceGraph {
    ResourceGraph {
        parent: parent.to_owned(),
        definitions: definitions.iter().map(|s| (*s).to_owned()).collect(),
        components: components.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct PartRecords {
    source: Vec<[String; 7]>,
    pub(super) matrices: Vec<Vec<f64>>,
    transforms: Vec<Vec<f64>>,
}

pub(super) fn inspect(bytes: &[u8], print_id: u32) -> (ResourceGraph, PartRecords) {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let model = member(&mut zip, MAIN);
    let [object]: [Attributes; 1] = elements(&model, "object").try_into().unwrap();
    let [item]: [Attributes; 1] = elements(&model, "item").try_into().unwrap();
    assert_eq!(item["objectid"], object["id"]);
    let components = elements(&model, "component");
    assert!(!components.is_empty());
    let [relationship]: [Attributes; 1] = elements(&member(&mut zip, RELS), "Relationship")
        .try_into()
        .unwrap();
    let path = &relationship["Target"];
    let [split]: [&str; 1] = zip
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert_eq!(path.strip_prefix('/'), Some(split));
    assert!(
        components
            .iter()
            .all(|component| &component["p:path"] == path)
    );
    let ids: Vec<_> = components
        .iter()
        .map(|component| component["objectid"].clone())
        .collect();
    let split_xml = member(&mut zip, &path[1..]);
    let definitions: Vec<_> = elements(&split_xml, "object")
        .into_iter()
        .map(|object| object["id"].clone())
        .collect();
    assert_eq!(elements(&split_xml, "mesh").len(), definitions.len());
    assert!(
        ids.iter().all(|id| definitions.contains(id))
            && definitions.iter().all(|id| ids.contains(id))
    );
    let config = member(&mut zip, SETTINGS);
    let [settings_obj]: [Attributes; 1] = elements(&config, "object").try_into().unwrap();
    let plate_objects: Vec<_> = elements(&config, "metadata")
        .into_iter()
        .filter(|m| m["key"] == "object_id")
        .collect();
    let [plate_object]: [Attributes; 1] = plate_objects.try_into().unwrap();
    assert_eq!(settings_obj["id"], object["id"]);
    assert_eq!(plate_object["value"], object["id"]);
    assert!(
        elements(&config, "assemble_item")
            .iter()
            .all(|item| item["object_id"] == object["id"])
    );
    let plate: serde_json::Value =
        serde_json::from_slice(&member(&mut zip, "Metadata/plate_1.json")).unwrap();
    let [bbox] = plate["bbox_objects"].as_array().unwrap().as_slice() else {
        panic!("expected one print object")
    };
    assert_eq!(bbox["id"], print_id);
    let gcode = zip
        .file_names()
        .filter(|name| name.ends_with(".gcode"))
        .collect::<Vec<_>>();
    assert_eq!(gcode, ["Metadata/plate_1.gcode"]);
    let (source, matrices) = parts(&config, &ids);
    let transforms = components
        .iter()
        .map(|c| numbers(&c["transform"]))
        .collect();
    (
        ResourceGraph {
            parent: object["id"].clone(),
            definitions,
            components: ids,
        },
        PartRecords {
            source,
            matrices,
            transforms,
        },
    )
}

#[derive(Deserialize)]
struct Settings {
    object: SettingsObject,
}

#[derive(Deserialize)]
struct SettingsObject {
    #[serde(rename = "part")]
    parts: Vec<SettingsPart>,
}

#[derive(Deserialize)]
struct SettingsPart {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@subtype")]
    subtype: String,
    metadata: Vec<super::Metadata>,
}

fn parts(config: &[u8], ids: &[String]) -> (Vec<[String; 7]>, Vec<Vec<f64>>) {
    let config: Settings = quick_xml::de::from_reader(config).unwrap();
    assert_eq!(config.object.parts.len(), ids.len());
    config
        .object
        .parts
        .into_iter()
        .zip(ids)
        .map(|(part, id)| {
            assert_eq!(&part.id, id);
            assert_eq!(part.subtype, "normal_part");
            let pairs = part.metadata.len();
            let fields: Attributes = part
                .metadata
                .into_iter()
                .map(|m| (m.key, m.value))
                .collect();
            assert_eq!(pairs, fields.len());
            assert!(!fields.contains_key("mesh_shared"));
            let values = [
                "name",
                "source_file",
                "source_object_id",
                "source_volume_id",
                "source_offset_x",
                "source_offset_y",
                "source_offset_z",
            ]
            .map(|key| fields[key].clone());
            (values, numbers(&fields["matrix"]))
        })
        .unzip()
}

fn numbers(raw: &str) -> Vec<f64> {
    raw.split_ascii_whitespace()
        .map(|number| number.parse().unwrap())
        .collect()
}

fn member(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    zip.by_name(name).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

fn elements(bytes: &[u8], tag: &str) -> Vec<Attributes> {
    let mut reader = Reader::from_reader(bytes);
    let mut result = Vec::new();
    loop {
        match reader.read_event().unwrap() {
            Event::Start(node) | Event::Empty(node)
                if node.local_name().as_ref() == tag.as_bytes() =>
            {
                result.push(
                    node.attributes()
                        .map(|a| {
                            let a = a.unwrap();
                            let key = std::str::from_utf8(a.key.as_ref()).unwrap().to_owned();
                            let value = a
                                .decoded_and_normalized_value(
                                    XmlVersion::Implicit1_0,
                                    reader.decoder(),
                                )
                                .unwrap()
                                .into_owned();
                            (key, value)
                        })
                        .collect(),
                );
            }
            Event::Eof => return result,
            _ => {}
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct WorldMesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

pub(super) fn world_parts(bytes: &[u8]) -> Vec<WorldMesh> {
    let project = load_project(bytes).unwrap();
    let [object] = project.objects() else {
        panic!("expected one object")
    };
    let [instance] = object.instances() else {
        panic!("expected one instance")
    };
    object
        .volumes()
        .iter()
        .map(|volume| {
            let mesh = volume.mesh();
            let transform = volume.transform().then(instance.transform());
            assert!(!mesh.vertices().is_empty() && !mesh.triangles().is_empty());
            WorldMesh {
                vertices: mesh
                    .vertices()
                    .iter()
                    .map(|p| {
                        let p = transform.transform_point(*p);
                        [p.x, p.y, p.z]
                    })
                    .collect(),
                triangles: mesh.triangles().to_vec(),
            }
        })
        .collect()
}
