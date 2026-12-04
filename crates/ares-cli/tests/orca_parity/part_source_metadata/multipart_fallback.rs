use std::{fs, io::BufReader, io::Cursor, path::Path};

use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    ModelSettings, OrcaRunner, SETTINGS, nonfinite::motion_commands,
    shared_mesh_resources::world_parts, sliced_cli::sliced_export,
};

const TWO: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/two-independent-parts.3mf"
);
const FOUR: &[u8] = include_bytes!(
    "../../../../../tests/parity/sliced-part-source-offsets/four-independent-parts.3mf"
);
const KEYS: [&str; 6] = [
    "source_file",
    "source_object_id",
    "source_volume_id",
    "source_offset_x",
    "source_offset_y",
    "source_offset_z",
];
const PARTIAL: [[Option<&str>; 3]; 2] = [[Some("0"), None, Some("8.5")], [None, Some("0.5"), None]];

#[test]
fn fills_both_parts_when_first_source_filename_is_absent() {
    compare(
        TWO,
        &[[None; 3], [Some("Part-2.stl"), Some("4"), Some("9")]],
        &PARTIAL,
        &[
            ["input.3mf", "0", "0", "0", "-2", "8.5"],
            ["Part-2.stl", "4", "9", "-3", "0.5", "1"],
        ],
    );
}

#[test]
fn fills_both_parts_when_second_source_filename_is_empty() {
    compare(
        TWO,
        &[
            [Some("Part-1.stl"), Some("3"), Some("8")],
            [Some(""), Some("-1"), Some("9")],
        ],
        &PARTIAL,
        &[
            ["Part-1.stl", "3", "8", "0", "-2", "8.5"],
            ["input.3mf", "0", "9", "-3", "0.5", "1"],
        ],
    );
}

#[test]
fn fills_four_parts_with_mixed_source_filenames() {
    compare(
        FOUR,
        &[
            [Some("Part-1.stl"), Some("3"), Some("8")],
            [Some(""), Some("-1"), None],
            [None; 3],
            [Some("Part-4.stl"), Some("6"), Some("11")],
        ],
        &[],
        &[
            ["Part-1.stl", "3", "8", "4", "-2", "4"],
            ["input.3mf", "0", "1", "-3", "0", "1"],
            ["input.3mf", "0", "2", "8.5", "3", "0"],
            ["Part-4.stl", "6", "11", "-8", "0.5", "-1.25"],
        ],
    );
}

fn compare(
    fixture: &[u8],
    sources: &[[Option<&str>; 3]],
    offsets: &[[Option<&str>; 3]],
    expected: &[[&str; 6]],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "multipart source filename fallback requires Native OrcaSlicer",
        );
        return;
    };
    let input = with_sources(fixture, sources, offsets);
    let geometry = world_parts(fixture);
    assert_eq!(world_parts(&input), geometry);
    assert_eq!(geometry.len(), expected.len());
    let work = runner.work_dir();
    fs::write(work.join("input.3mf"), &input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    for output in [&native, &ares] {
        assert_eq!(
            world_parts(output),
            geometry,
            "sliced world geometry in {work:?}"
        );
    }
    let motion = motion_commands(&native);
    assert!(
        !motion.is_empty() && motion_commands(&ares) == motion,
        "ordered motion in {work:?}"
    );
    let (native_fields, native_matrices) = part_records(&native);
    let (ares_fields, ares_matrices) = part_records(&ares);
    assert_eq!(
        ares_matrices, native_matrices,
        "saved part matrices in {work:?}"
    );
    assert_eq!(
        native_fields, expected,
        "Native multipart source fields in {work:?}"
    );
    assert_eq!(
        ares_fields, expected,
        "Ares multipart fallback source fields in {work:?}"
    );
}

fn with_sources(
    fixture: &[u8],
    sources: &[[Option<&str>; 3]],
    offsets: &[[Option<&str>; 3]],
) -> Vec<u8> {
    rewrite_project(fixture, |name, xml| {
        let mut output = xml.to_owned();
        if name != SETTINGS {
            return output;
        }
        for (index, ids) in sources.iter().enumerate() {
            let file = format!("Part-{}.stl", index + 1);
            let object = (index + 3).to_string();
            let volume = (index + 8).to_string();
            let original = metadata(
                &KEYS[..3],
                [Some(file.as_str()), Some(&object), Some(&volume)],
            );
            assert_eq!(output.matches(&original).count(), 1);
            let axes = offsets.get(index).copied().unwrap_or([None; 3]);
            let replacement = metadata(&KEYS, ids.iter().copied().chain(axes));
            output = output.replacen(&original, &replacement, 1);
        }
        output
    })
}

fn metadata<'a>(keys: &[&str], values: impl IntoIterator<Item = Option<&'a str>>) -> String {
    keys.iter()
        .zip(values)
        .filter_map(|(key, value)| Some(format!("<metadata key=\"{key}\" value=\"{}\" />", value?)))
        .collect()
}

type PartRecords = (Vec<[String; 6]>, Vec<[f64; 16]>);

fn part_records(bytes: &[u8]) -> PartRecords {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let reader = BufReader::new(archive.by_name(SETTINGS).unwrap());
    let config: ModelSettings = quick_xml::de::from_reader(reader).unwrap();
    let [object] = config.objects.as_slice() else {
        panic!("expected one saved object")
    };
    object
        .parts
        .iter()
        .map(|part| {
            let read = |key: &str| {
                let mut fields = part.metadata.iter().filter(|field| field.key == key);
                let value = &fields.next().unwrap().value;
                assert!(fields.next().is_none(), "duplicate {key}");
                value
            };
            let provenance = KEYS.map(|key| read(key).clone());
            let matrix: Vec<f64> = read("matrix")
                .split_ascii_whitespace()
                .map(|v| v.parse().unwrap())
                .collect();
            let matrix: [f64; 16] = matrix.try_into().unwrap();
            (provenance, matrix)
        })
        .unzip()
}
