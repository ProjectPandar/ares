use std::{fs, io::Cursor, io::Read, path::Path};

use ares_core::load_project;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    ModelSettings, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export,
};

const FIXTURE: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/four-independent-parts.3mf"
);
const AXES: [&str; 3] = ["source_offset_x", "source_offset_y", "source_offset_z"];
const EXPECTED: [[&str; 3]; 4] = [
    ["4", "-2", "4"],
    ["-3", "0", "1"],
    ["8.5", "3", "0"],
    ["-8", "0.5", "-1.25"],
];

#[test]
fn fills_omitted_and_partial_offsets_on_four_parts() {
    compare(FIXTURE);
}

#[test]
fn retains_equivalent_explicit_offsets_on_four_parts() {
    let input = rewrite_project(FIXTURE, |name, xml| {
        if name != SETTINGS {
            return xml.to_owned();
        }
        let missing: [&[usize]; 4] = [&[0, 1, 2], &[0, 2], &[1], &[0]];
        missing
            .into_iter()
            .enumerate()
            .fold(xml.to_owned(), |settings, (part, axes)| {
                let anchor = format!(
                    "<metadata key=\"source_file\" value=\"Part-{}.stl\" />",
                    part + 1
                );
                assert_eq!(settings.matches(&anchor).count(), 1);
                let fields: String = axes
                    .iter()
                    .map(|&axis| {
                        let (key, value) = (AXES[axis], EXPECTED[part][axis]);
                        format!("<metadata key=\"{key}\" value=\"{value}\" />")
                    })
                    .collect();
                settings.replacen(&anchor, &format!("{anchor}{fields}"), 1)
            })
    });
    compare(&input);
}

fn compare(input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("four-part source offsets require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("input.3mf"), input).unwrap();
    let expected = expected_fields();
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        expected,
        "Native four-part source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    let geometry = world_parts(input);
    for output in [&native, &ares] {
        assert_eq!(
            world_parts(output),
            geometry,
            "sliced four-part geometry in {work:?}"
        );
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty(),
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced four-part motion differs in {work:?}"
    );
    assert_eq!(
        source_fields(&ares),
        expected,
        "Ares four-part source fields in {work:?}"
    );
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
                .filter(|field| field.key.starts_with("source_"))
                .map(|field| (field.key.clone(), field.value.clone()))
                .collect();
            fields.sort_unstable();
            fields
        })
        .collect()
}

fn expected_fields() -> Vec<Vec<(String, String)>> {
    EXPECTED
        .into_iter()
        .enumerate()
        .map(|(index, offsets)| {
            let mut fields = vec![
                ("source_file".to_owned(), format!("Part-{}.stl", index + 1)),
                ("source_object_id".to_owned(), (3 + index).to_string()),
                ("source_volume_id".to_owned(), (8 + index).to_string()),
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
    assert_eq!(object.volumes().len(), 4);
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
                        let point = transform.transform_point(*vertex);
                        [point.x, point.y, point.z]
                    })
                    .collect(),
                triangles: mesh.triangles().to_vec(),
            }
        })
        .collect()
}
