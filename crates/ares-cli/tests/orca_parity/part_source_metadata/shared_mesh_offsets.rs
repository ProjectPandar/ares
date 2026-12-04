use std::{fs, io::Cursor, io::Read, path::Path};

use ares_core::load_project;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    ModelSettings, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export,
};

const FIXTURE: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/resolved-shared-mesh.3mf"
);
const AXES: [&str; 3] = ["source_offset_x", "source_offset_y", "source_offset_z"];
const PARTIAL: [[&str; 3]; 3] = [["4", "0", "4"], ["8.5", "0", "0"], ["7", "3", "-1.25"]];

#[test]
fn fills_omitted_offsets_only_on_fresh_meshes() {
    let input = rewrite_settings(|settings| {
        AXES.into_iter()
            .zip(["8.5", "0", "-1.25"])
            .fold(settings.to_owned(), |xml, (key, value)| {
                replace_once(&xml, &field(key, value), "")
            })
    });
    compare(&input, [["4", "-2", "4"], ["0", "0", "0"], ["7", "3", "5"]]);
}

#[test]
fn preserves_explicit_axes_on_fresh_and_reused_meshes() {
    compare(FIXTURE, PARTIAL);
}

#[test]
fn retains_equivalent_explicit_offsets_with_sharing() {
    let input = rewrite_settings(|settings| {
        [[0, 2], [1, 2], [0, 1]].into_iter().enumerate().fold(
            settings.to_owned(),
            |xml, (part, axes)| {
                let anchor = field("source_file", &format!("Part-{}.stl", part + 1));
                let added: String = axes
                    .into_iter()
                    .map(|i| field(AXES[i], PARTIAL[part][i]))
                    .collect();
                replace_once(&xml, &anchor, &format!("{anchor}{added}"))
            },
        )
    });
    compare(&input, PARTIAL);
}

#[test]
fn seeds_distinct_meshes_when_sharing_is_removed() {
    let input =
        rewrite_settings(|settings| replace_once(settings, &field("mesh_shared", "11"), ""));
    compare(
        &input,
        [["4", "0", "4"], ["8.5", "-2", "4"], ["7", "3", "-1.25"]],
    );
}

fn rewrite_settings(rewrite: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_project(FIXTURE, |name, xml| {
        if name == SETTINGS {
            rewrite(xml)
        } else {
            xml.to_owned()
        }
    })
}

fn field(key: &str, value: &str) -> String {
    format!("<metadata key=\"{key}\" value=\"{value}\" />")
}

fn replace_once(xml: &str, old: &str, new: &str) -> String {
    assert_eq!(xml.matches(old).count(), 1, "missing or duplicate {old}");
    xml.replacen(old, new, 1)
}

fn compare(input: &[u8], offsets: [[&str; 3]; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("shared-mesh source offsets require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("input.3mf"), input).unwrap();
    let expected = expected_fields(offsets);
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        expected,
        "Native shared-mesh source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    let geometry = world_parts(input);
    for output in [&native, &ares] {
        assert_eq!(
            world_parts(output),
            geometry,
            "sliced shared-mesh geometry in {work:?}"
        );
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty(),
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced shared-mesh motion differs in {work:?}"
    );
    assert_eq!(
        source_fields(&ares),
        expected,
        "Ares shared-mesh source fields in {work:?}"
    );
}

fn expected_fields(offsets: [[&str; 3]; 3]) -> Vec<Vec<(String, String)>> {
    offsets
        .into_iter()
        .enumerate()
        .map(|(i, offsets)| {
            let mut fields = vec![
                ("source_file".to_owned(), format!("Part-{}.stl", i + 1)),
                ("source_object_id".to_owned(), (3 + i).to_string()),
                ("source_volume_id".to_owned(), (8 + i).to_string()),
            ];
            fields.extend(
                AXES.into_iter()
                    .zip(offsets)
                    .map(|(key, value)| (key.to_owned(), value.to_owned())),
            );
            fields.sort_unstable();
            fields
        })
        .collect()
}

fn source_fields(bytes: &[u8]) -> Vec<Vec<(String, String)>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(SETTINGS)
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
