use std::{fs, io::Cursor, io::Read, path::Path, process::Command};

use quick_xml::{Reader, events::Event};
use zip::ZipArchive;

use super::{CANONICAL, Fields, OrcaRunner, SETTINGS, fixture_with_source, source_fields, stages};

#[test]
fn preserves_canonical_unsliced_part_sources() {
    compare("canonical", CANONICAL, CANONICAL);
}

#[test]
fn exports_the_last_unsliced_part_source_values() {
    let last = [
        ("source_file", "Final.stl"),
        ("source_object_id", "7"),
        ("source_volume_id", "8"),
        ("source_offset_x", "0.75"),
        ("source_offset_y", "-0.125"),
        ("source_offset_z", "1.25"),
    ];
    compare("duplicate-last", &[CANONICAL, &last].concat(), &last);
}

#[test]
fn exports_unsliced_source_ids_with_decimal_prefixes() {
    let input = replace(
        CANONICAL,
        &[
            ("source_object_id", " +02suffix"),
            ("source_volume_id", " +03suffix"),
        ],
    );
    compare("integer-prefix", &input, CANONICAL);
}

#[test]
fn exports_unsliced_source_offsets_with_decimal_prefixes() {
    let input = replace(
        CANONICAL,
        &[
            ("source_offset_x", " -0.25mm"),
            ("source_offset_y", "+0.5mm"),
        ],
    );
    let expected = replace(
        CANONICAL,
        &[("source_offset_x", "-0.25"), ("source_offset_y", "0.5")],
    );
    compare("decimal-prefix", &input, &expected);
}

#[test]
fn exports_an_unsliced_source_offset_with_an_overflowing_prefix() {
    let input = replace(CANONICAL, &[("source_offset_x", "1e999abc")]);
    let expected = replace(CANONICAL, &[("source_offset_x", "inf")]);
    compare("overflow-prefix", &input, &expected);
}

#[test]
fn exports_the_unsliced_part_source_basename() {
    let input = replace(
        CANONICAL,
        &[("source_file", "private/folder/Source A & B.stl")],
    );
    compare("filename-basename", &input, CANONICAL);
}

#[test]
fn exports_the_input_filename_when_the_last_source_is_empty() {
    let input = [CANONICAL, &[("source_file", "")]].concat();
    let expected = replace(CANONICAL, &[("source_file", "input.3mf")]);
    compare("empty-last-filename", &input, &expected);
}

#[test]
fn keeps_an_active_unsliced_part_source_unit_flag() {
    let fields = [CANONICAL, &[("source_in_inches", "1")]].concat();
    compare("active-inches", &fields, &fields);
}

#[test]
fn omits_inactive_unsliced_part_source_unit_flags() {
    let flags = [("source_in_inches", "0"), ("source_in_meters", "true")];
    compare("inactive-flags", &[CANONICAL, &flags].concat(), CANONICAL);
}

fn replace<'a>(fields: Fields<'a>, edits: Fields<'a>) -> Vec<(&'a str, &'a str)> {
    let mut fields = fields.to_vec();
    for &(key, wire) in edits {
        fields.iter_mut().find(|entry| entry.0 == key).unwrap().1 = wire;
    }
    fields
}

fn compare(case: &str, fields: Fields<'_>, expected: Fields<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("unsliced part sources require Native OrcaSlicer");
        return;
    };
    let root = runner.work_dir().join(case);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("input.3mf"), fixture_with_source(fields)).unwrap();
    let mut expected: Vec<_> = expected
        .iter()
        .map(|&(key, wire)| (key.to_owned(), wire.to_owned()))
        .collect();
    expected.sort_unstable();

    let native = round_trip(&root.join("native"), &expected, |work, args| {
        stages::run(
            runner.bin(),
            args.map(str::to_owned),
            stages::Stage::Export,
            work,
        )
        .unwrap();
    });
    let ares = round_trip(&root.join("ares"), &expected, run_ares);
    assert!(ares == native, "saved model geometry differs in {root:?}");
}

pub(super) fn run_ares(work: &Path, args: [&str; 5]) {
    let result = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .output()
        .unwrap();
    let output = work.join(args[3]);
    fs::write(output.with_extension("stdout"), &result.stdout).unwrap();
    fs::write(output.with_extension("stderr"), &result.stderr).unwrap();
    assert!(
        result.status.success(),
        "Ares unsliced export failed for {output:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn round_trip(
    work: &Path,
    expected: &[(String, String)],
    run: impl Fn(&Path, [&str; 5]),
) -> Geometry {
    fs::create_dir(work).unwrap();
    let save = |input: &str, output: &str| {
        run(work, ["--arrange", "0", "--export-3mf", output, input]);
        let bytes = fs::read(work.join(output)).unwrap();
        (source_fields(&bytes), geometry(&bytes))
    };
    let (saved_fields, saved) = save("../input.3mf", "saved.3mf");
    let (resaved_fields, resaved) = save("saved.3mf", "resaved.3mf");
    assert_eq!(saved_fields, expected, "source fields on save in {work:?}");
    assert_eq!(
        resaved_fields, expected,
        "source fields on resave in {work:?}"
    );
    assert!(
        saved == resaved,
        "model geometry changed on resave in {work:?}"
    );
    saved
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Geometry {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    build: Vec<Vec<f64>>,
    components: Vec<Vec<f64>>,
    pub(super) matrices: Vec<Vec<f64>>,
}

pub(super) fn geometry(bytes: &[u8]) -> Geometry {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut geometry = Geometry::default();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        assert!(
            !member.name().ends_with(".gcode"),
            "unsliced export emitted G-code"
        );
        if member.name().ends_with(".model") || member.name() == SETTINGS {
            let mut xml = Vec::new();
            member.read_to_end(&mut xml).unwrap();
            collect_geometry(&xml, &mut geometry);
        }
    }
    assert!(!geometry.vertices.is_empty() && !geometry.triangles.is_empty());
    assert_eq!(geometry.build.len(), 1);
    assert_eq!(geometry.matrices.len(), 1);
    geometry
}

fn collect_geometry(xml: &[u8], geometry: &mut Geometry) {
    let mut reader = Reader::from_reader(xml);
    loop {
        let start = match reader.read_event().unwrap() {
            Event::Start(start) | Event::Empty(start) => start,
            Event::Eof => return,
            _ => continue,
        };
        let attr = |key: &str| {
            let attr = start.try_get_attribute(key).unwrap().unwrap();
            std::str::from_utf8(attr.value.as_ref()).unwrap().to_owned()
        };
        let numbers = |key: &str| {
            attr(key)
                .split_ascii_whitespace()
                .map(|value| value.parse().unwrap())
                .collect()
        };
        match start.local_name().as_ref() {
            b"vertex" => geometry
                .vertices
                .push(["x", "y", "z"].map(|key| attr(key).parse().unwrap())),
            b"triangle" => geometry
                .triangles
                .push(["v1", "v2", "v3"].map(|key| attr(key).parse().unwrap())),
            b"item" => geometry.build.push(numbers("transform")),
            b"component" => geometry.components.push(numbers("transform")),
            b"metadata"
                if start
                    .try_get_attribute("key")
                    .unwrap()
                    .is_some_and(|key| key.value.as_ref() == b"matrix") =>
            {
                geometry.matrices.push(numbers("value"));
            }
            _ => {}
        }
    }
}
