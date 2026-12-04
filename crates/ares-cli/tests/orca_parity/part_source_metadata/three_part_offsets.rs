use std::{fs, io::Cursor, io::Read, path::Path};

use ares_core::load_project;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    ModelSettings, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export,
};

const FIXTURE: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/three-independent-parts.3mf"
);
const AXES: [&str; 3] = ["source_offset_x", "source_offset_y", "source_offset_z"];
const CENTERS: [[&str; 3]; 3] = [["4", "-2", "4"], ["-3", "5", "1"], ["7", "3", "5"]];
const PARTIAL: [[&str; 3]; 3] = [["0", "-2", "8.5"], ["-3", "0.5", "1"], ["7", "0", "-1.25"]];
const ZERO: [[&str; 3]; 3] = [["0"; 3]; 3];

#[test]
fn fills_all_omitted_axes_from_three_local_centers() {
    compare([[None; 3]; 3], CENTERS);
}

#[test]
fn fills_only_the_missing_axes_across_three_parts() {
    compare(
        [
            [Some("0"), None, Some("8.5")],
            [None, Some("0.5"), None],
            [None, Some("0"), Some("-1.25")],
        ],
        PARTIAL,
    );
}

#[test]
fn retains_explicit_centers_for_three_parts() {
    compare(complete(CENTERS), CENTERS);
}

#[test]
fn retains_explicit_offsets_distinct_from_three_centers() {
    compare(complete(PARTIAL), PARTIAL);
}

#[test]
fn retains_explicit_zero_offsets_for_three_parts() {
    compare(complete(ZERO), ZERO);
}

fn complete(offsets: [[&str; 3]; 3]) -> [[Option<&str>; 3]; 3] {
    offsets.map(|part| part.map(Some))
}

fn compare(offsets: [[Option<&str>; 3]; 3], expected: [[&str; 3]; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("three-part source offsets require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = with_offsets(offsets);
    fs::write(work.join("input.3mf"), &input).unwrap();
    let geometry = world_parts(&input);
    let fields = expected_fields(expected);
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        fields,
        "Native three-part source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    for output in [&native, &ares] {
        assert_eq!(
            world_parts(output),
            geometry,
            "sliced three-part geometry in {work:?}"
        );
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty(),
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced three-part motion differs in {work:?}"
    );
    assert_eq!(
        source_fields(&ares),
        fields,
        "Ares three-part source fields in {work:?}"
    );
}

fn with_offsets(offsets: [[Option<&str>; 3]; 3]) -> Vec<u8> {
    rewrite_project(FIXTURE, |name, xml| {
        if name != SETTINGS {
            return xml.to_owned();
        }
        offsets
            .into_iter()
            .enumerate()
            .fold(xml.to_owned(), |settings, (index, part)| {
                let anchor = format!(
                    "<metadata key=\"source_file\" value=\"Part-{}.stl\" />",
                    index + 1
                );
                let values: String = AXES
                    .into_iter()
                    .zip(part)
                    .filter_map(|(key, value)| {
                        Some(format!("<metadata key=\"{key}\" value=\"{}\" />", value?))
                    })
                    .collect();
                assert_eq!(settings.matches(&anchor).count(), 1);
                settings.replacen(&anchor, &format!("{anchor}{values}"), 1)
            })
    })
}

fn source_fields(bytes: &[u8]) -> Vec<Vec<(String, String)>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(SETTINGS)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let config: ModelSettings = quick_xml::de::from_str(&xml).unwrap();
    let [object] = config.objects.as_slice() else {
        panic!("expected one saved object")
    };
    object
        .parts
        .iter()
        .map(|part| {
            let mut fields: Vec<_> = part
                .metadata
                .iter()
                .filter(|entry| entry.key.starts_with("source_"))
                .map(|entry| (entry.key.clone(), entry.value.clone()))
                .collect();
            fields.sort_unstable();
            fields
        })
        .collect()
}

fn expected_fields(offsets: [[&str; 3]; 3]) -> Vec<Vec<(String, String)>> {
    offsets
        .into_iter()
        .enumerate()
        .map(|(index, axes)| {
            let mut fields = vec![
                ("source_file".to_owned(), format!("Part-{}.stl", index + 1)),
                ("source_object_id".to_owned(), (3 + index).to_string()),
                ("source_volume_id".to_owned(), (8 + index).to_string()),
            ];
            fields.extend(
                AXES.into_iter()
                    .zip(axes)
                    .map(|(key, value)| (key.to_owned(), value.to_owned())),
            );
            fields.sort_unstable();
            fields
        })
        .collect()
}

#[derive(Debug, PartialEq)]
struct WorldMesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn world_parts(bytes: &[u8]) -> Vec<WorldMesh> {
    let project = load_project(bytes).unwrap();
    let [object] = project.objects() else {
        panic!("expected one object")
    };
    let [instance] = object.instances() else {
        panic!("expected one instance")
    };
    assert_eq!(object.volumes().len(), 3);
    object
        .volumes()
        .iter()
        .map(|part| {
            let mesh = part.mesh();
            let transform = part.transform().then(instance.transform());
            assert!(!mesh.vertices().is_empty() && !mesh.triangles().is_empty());
            WorldMesh {
                vertices: mesh
                    .vertices()
                    .iter()
                    .map(|vertex| {
                        let p = transform.transform_point(*vertex);
                        [p.x, p.y, p.z]
                    })
                    .collect(),
                triangles: mesh.triangles().to_vec(),
            }
        })
        .collect()
}
