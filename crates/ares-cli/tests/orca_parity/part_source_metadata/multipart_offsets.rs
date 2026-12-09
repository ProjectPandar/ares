use std::{fs, io::Cursor, io::Read, io::Write, path::Path};

use ares_core::load_project;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    ModelSettings, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export,
};

const FIXTURE: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/two-independent-parts.3mf"
);
const AXES: [&str; 3] = ["source_offset_x", "source_offset_y", "source_offset_z"];
const CENTERS: [[&str; 3]; 2] = [["4", "-2", "4"], ["-3", "5", "1"]];
const PARTIAL: [[&str; 3]; 2] = [["0", "-2", "8.5"], ["-3", "0.5", "1"]];
const ZERO: [[&str; 3]; 2] = [["0"; 3]; 2];

#[test]
fn fills_all_omitted_axes_from_each_parts_own_center() {
    compare([[None; 3]; 2], CENTERS);
}

#[test]
fn fills_only_the_missing_axes_of_each_part() {
    compare(
        [[Some("0"), None, Some("8.5")], [None, Some("0.5"), None]],
        PARTIAL,
    );
}

#[test]
fn retains_explicit_centers_for_both_parts() {
    compare(complete(CENTERS), CENTERS);
}

#[test]
fn retains_explicit_offsets_distinct_from_each_center() {
    compare(complete(PARTIAL), PARTIAL);
}

#[test]
fn retains_explicit_zero_offsets_for_both_parts() {
    compare(complete(ZERO), ZERO);
}

fn complete(offsets: [[&str; 3]; 2]) -> [[Option<&str>; 3]; 2] {
    offsets.map(|axes| axes.map(Some))
}

fn compare(offsets: [[Option<&str>; 3]; 2], expected: [[&str; 3]; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("multipart source offsets require Native OrcaSlicer");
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
        "Native multipart source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    for output in [&native, &ares] {
        assert_eq!(
            world_parts(output),
            geometry,
            "sliced multipart geometry in {work:?}"
        );
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty(),
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced multipart motion differs in {work:?}"
    );
    assert_eq!(
        source_fields(&ares),
        fields,
        "Ares multipart source fields in {work:?}"
    );
}

fn with_offsets(offsets: [[Option<&str>; 3]; 2]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() != SETTINGS {
            writer.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut settings = String::new();
        entry.read_to_string(&mut settings).unwrap();
        for (index, part) in offsets.into_iter().enumerate() {
            let anchor = format!(
                "<metadata key=\"source_file\" value=\"Part-{}.stl\" />",
                index + 1
            );
            let metadata: String = AXES
                .into_iter()
                .zip(part)
                .filter_map(|(key, value)| {
                    Some(format!("<metadata key=\"{key}\" value=\"{}\" />", value?))
                })
                .collect();
            assert_eq!(settings.matches(&anchor).count(), 1);
            settings = settings.replacen(&anchor, &format!("{anchor}{metadata}"), 1);
        }
        writer
            .start_file(SETTINGS, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(settings.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn source_fields(bytes: &[u8]) -> [Vec<(String, String)>; 2] {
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
    let [first, second] = object.parts.as_slice() else {
        panic!("expected two saved parts")
    };
    [first, second].map(|part| {
        let mut fields: Vec<_> = part
            .metadata
            .iter()
            .filter(|entry| entry.key.starts_with("source_"))
            .map(|entry| (entry.key.clone(), entry.value.clone()))
            .collect();
        fields.sort_unstable();
        fields
    })
}

fn expected_fields(offsets: [[&str; 3]; 2]) -> [Vec<(String, String)>; 2] {
    std::array::from_fn(|index| {
        let mut fields = vec![
            ("source_file".to_owned(), format!("Part-{}.stl", index + 1)),
            ("source_object_id".to_owned(), (3 + index).to_string()),
            ("source_volume_id".to_owned(), (8 + index).to_string()),
        ];
        fields.extend(
            AXES.into_iter()
                .zip(offsets[index])
                .map(|(key, value)| (key.to_owned(), value.to_owned())),
        );
        fields.sort_unstable();
        fields
    })
}

#[derive(Debug, PartialEq)]
struct WorldMesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn world_parts(bytes: &[u8]) -> [WorldMesh; 2] {
    let project = load_project(bytes).unwrap();
    let [object] = project.objects() else {
        panic!("expected one object")
    };
    let [instance] = object.instances() else {
        panic!("expected one instance")
    };
    let [first, second] = object.volumes() else {
        panic!("expected two parts")
    };
    [first, second].map(|part| {
        let transform = part.transform().then(instance.transform());
        let mesh = part.mesh();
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
}
