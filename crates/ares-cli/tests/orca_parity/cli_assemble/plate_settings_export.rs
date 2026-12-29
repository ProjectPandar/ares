//! Saved and assembled 3MF export must keep every stored plate setting
//! (`bbs_3mf.cpp:4641-4694,8438-8534`).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::OrcaRunner;

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const ONE_PLATE: &str = "standalone-thin-gap-fill/frame-and-block.3mf";
const TWO_PLATES: &str = "custom-gcode-overview/two-plates.3mf";

fn fixture(rel: &str) -> Vec<u8> {
    fs::read(parity_fixture(rel)).unwrap()
}

fn setting_cases() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        ("bed_type", vec![("bed_type", "High Temp Plate")]),
        ("print_sequence", vec![("print_sequence", "by object")]),
        (
            "first_layer_print_sequence",
            vec![("first_layer_print_sequence", "2 1")],
        ),
        (
            "other_layers_print_sequence",
            vec![
                ("other_layers_print_sequence", "1 2 2 1"),
                ("other_layers_print_sequence_nums", "1"),
            ],
        ),
        ("spiral_mode", vec![("spiral_mode", "true")]),
        ("skirt_start_angle", vec![("skirt_start_angle", "12.5")]),
        ("filament_map_mode", vec![("filament_map_mode", "Manual")]),
        ("filament_maps", vec![("filament_maps", "2 1")]),
        (
            "filament_volume_maps",
            vec![("filament_volume_maps", "0 1")],
        ),
        (
            "plater_name",
            vec![("plater_name", "Plate A & B <C> \"D\"")],
        ),
        ("locked", vec![("locked", "true")]),
    ]
}

fn all_settings() -> Vec<(&'static str, &'static str)> {
    let mut settings = Vec::new();
    for (_, entries) in setting_cases() {
        settings.extend(entries);
    }
    settings
}

fn patch_plate_metadata(input: &[u8], metadata: &[(&str, &str)]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            let xml = String::from_utf8(bytes).unwrap();
            bytes = patch_plates(&xml, metadata).into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn patch_plates(xml: &str, metadata: &[(&str, &str)]) -> String {
    let mut output = String::new();
    let mut rest = xml;
    while let Some(open) = rest.find("<plate>") {
        output.push_str(&rest[..open + "<plate>".len()]);
        rest = &rest[open + "<plate>".len()..];
        let close = rest.find("</plate>").unwrap();
        let block = &rest[..close];
        let mut filtered = String::new();
        for line in block.split_inclusive('\n') {
            let replaced = metadata
                .iter()
                .any(|(key, _)| line.contains(&format!("key=\"{key}\"")));
            if !replaced {
                filtered.push_str(line);
            }
        }
        let filtered = filtered.trim_end_matches([' ', '\t', '\n']);
        output.push_str(filtered);
        output.push('\n');
        for (key, value) in metadata {
            output.push_str(&format!(
                "    <metadata key=\"{key}\" value=\"{}\"/>\n",
                quick_xml::escape::escape(*value)
            ));
        }
        output.push_str("  </plate>");
        rest = &rest[close + "</plate>".len()..];
    }
    output.push_str(rest);
    output
}

fn exported_plate_metadata(path: &Path) -> Vec<BTreeMap<String, Vec<String>>> {
    let mut archive = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = Vec::new();
    archive
        .by_name(MODEL_SETTINGS)
        .unwrap()
        .read_to_end(&mut xml)
        .unwrap();
    let mut reader = Reader::from_reader(xml.as_slice());
    let mut plates = Vec::new();
    let mut current: Option<BTreeMap<String, Vec<String>>> = None;
    let mut in_instance = false;
    loop {
        match reader.read_event().unwrap() {
            Event::Start(start) if start.local_name().as_ref() == b"plate" => {
                current = Some(BTreeMap::new());
            }
            Event::Start(start) if start.local_name().as_ref() == b"model_instance" => {
                in_instance = true;
            }
            Event::End(end) if end.local_name().as_ref() == b"model_instance" => {
                in_instance = false;
            }
            Event::Empty(start) | Event::Start(start)
                if !in_instance && start.local_name().as_ref() == b"metadata" =>
            {
                let Some(plate) = current.as_mut() else {
                    continue;
                };
                let text = |start: &BytesStart<'_>, key: &str| {
                    let attr = start.try_get_attribute(key).unwrap().unwrap();
                    let raw = std::str::from_utf8(attr.value.as_ref()).unwrap();
                    quick_xml::escape::unescape(raw).unwrap().into_owned()
                };
                plate
                    .entry(text(&start, "key"))
                    .or_default()
                    .push(text(&start, "value"));
            }
            Event::End(end) if end.local_name().as_ref() == b"plate" => {
                plates.push(current.take().unwrap());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    plates
}

fn run_export(
    runner: &OrcaRunner,
    label: &str,
    input: &[u8],
    args: &[&str],
) -> (Vec<BTreeMap<String, Vec<String>>>, PathBuf) {
    let root = runner.work_dir().join(label);
    let _ = fs::remove_dir_all(&root);
    let native = root.join("native");
    let ares = root.join("ares");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    let mut full_args = args.to_vec();
    full_args.push("input.3mf");
    let native_result = run_native(runner, &native, &full_args);
    assert_eq!(
        native_result.code,
        Some(0),
        "{label}: Native failed: {}",
        native_result.stderr
    );
    let ares_result = run_ares(&ares, None, &full_args);
    assert_eq!(
        ares_result.code,
        Some(0),
        "{label}: Ares failed: {}",
        ares_result.stderr
    );
    let native_meta = exported_plate_metadata(&native.join("out/out.3mf"));
    let ares_meta = exported_plate_metadata(&ares.join("out/out.3mf"));
    assert_eq!(ares_meta, native_meta, "{label}: plate metadata");
    (native_meta, ares.join("out/out.3mf"))
}

fn assert_plate_values(
    metadata: &[BTreeMap<String, Vec<String>>],
    entries: &[(&str, &str)],
    label: &str,
) {
    for (index, plate) in metadata.iter().enumerate() {
        for (key, value) in entries {
            assert_eq!(
                plate.get(*key).map(|values| values.as_slice()),
                Some(&[(*value).to_owned()][..]),
                "{label}: plate {index} metadata {key}"
            );
        }
    }
}

#[test]
fn saved_export_keeps_print_sequence_on_one_and_several_plates() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped("saved export plate settings require Native");
    };
    let entries = [("print_sequence", "by object")];
    for (name, fixture_path, plates) in [("one", ONE_PLATE, 1), ("several", TWO_PLATES, 2)] {
        let input = patch_plate_metadata(&fixture(fixture_path), &entries);
        for (route, args) in [
            ("plain", vec!["--export-3mf", "out.3mf"]),
            ("slice0", vec!["--slice", "0", "--export-3mf", "out.3mf"]),
            ("arrange", vec!["--arrange", "1", "--export-3mf", "out.3mf"]),
        ] {
            let label = format!("saved-print-sequence-{name}-{route}");
            let (metadata, _) = run_export(&runner, &label, &input, &args);
            assert!(!metadata.is_empty(), "{label}: plate count");
            if route != "arrange" {
                assert_eq!(metadata.len(), plates, "{label}: plate count");
            }
            assert_plate_values(&metadata, &entries, &label);
        }
    }
}

#[test]
fn assemble_export_preserves_each_plate_setting() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped("assemble export plate settings require Native");
    };
    let base = fixture(ONE_PLATE);
    for (setting, entries) in setting_cases() {
        let input = patch_plate_metadata(&base, &entries);
        for (route, args) in [
            ("assemble", vec!["--assemble", "--export-3mf", "out.3mf"]),
            (
                "assemble-arrange",
                vec!["--assemble", "--arrange", "1", "--export-3mf", "out.3mf"],
            ),
        ] {
            let label = format!("assemble-{setting}-{route}");
            let (metadata, _) = run_export(&runner, &label, &input, &args);
            assert_eq!(metadata.len(), 1, "{label}: plate count");
            assert_plate_values(&metadata, &entries, &label);
        }
    }
}

#[test]
fn assemble_arrange_export_preserves_all_settings_on_two_plates() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped(
            "assemble arrange export settings require Native",
        );
    };
    let entries = vec![
        ("bed_type", "High Temp Plate"),
        ("print_sequence", "by object"),
        ("first_layer_print_sequence", "1"),
        ("other_layers_print_sequence", "1 2 1"),
        ("other_layers_print_sequence_nums", "1"),
        ("spiral_mode", "true"),
        ("skirt_start_angle", "12.5"),
        ("filament_map_mode", "Manual"),
        ("filament_maps", "1"),
        ("filament_volume_maps", "0"),
        ("plater_name", "Plate A & B <C> \"D\""),
        ("locked", "true"),
    ];
    let input = patch_plate_metadata(&fixture(TWO_PLATES), &entries);
    for (route, args) in [
        ("plain", vec!["--export-3mf", "out.3mf"]),
        ("arrange", vec!["--arrange", "1", "--export-3mf", "out.3mf"]),
        (
            "assemble-arrange",
            vec!["--assemble", "--arrange", "1", "--export-3mf", "out.3mf"],
        ),
    ] {
        let label = format!("two-plates-all-settings-{route}");
        let (metadata, _) = run_export(&runner, &label, &input, &args);
        assert!(!metadata.is_empty(), "{label}: plate count");
        if route == "plain" {
            assert_eq!(metadata.len(), 2, "{label}: plate count");
        }
        assert_plate_values(&metadata, &entries, &label);
    }
}

#[test]
fn plate_skirt_start_angle_words_export_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped(
            "plate skirt start angle export requires Native",
        );
    };
    let base = fixture(ONE_PLATE);
    for (label, value) in [
        ("plus", "+12.5"),
        ("blank", " 12.5"),
        ("trailing-blank", "12.5 "),
        ("suffix", "12.5abc"),
        ("min", "-180"),
        ("max", "180"),
        ("over-max", "180.0001"),
        ("empty", ""),
    ] {
        let input = patch_plate_metadata(&base, &[("skirt_start_angle", value)]);
        let (metadata, _) = run_export(
            &runner,
            &format!("plate-skirt-angle-{label}"),
            &input,
            &["--export-3mf", "out.3mf"],
        );
        assert_eq!(metadata.len(), 1, "{label}: plate count");
    }
}

fn native_reread_plate_metadata(
    runner: &OrcaRunner,
    label: &str,
    ares_export: &Path,
) -> Vec<BTreeMap<String, Vec<String>>> {
    let root = runner.work_dir().join(format!("{label}-reread"));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("native");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(ares_export, dir.join("input.3mf")).unwrap();
    let result = run_native(runner, &dir, &["--export-3mf", "out.3mf", "input.3mf"]);
    assert_eq!(
        result.code,
        Some(0),
        "{label}: Native failed rereading Ares export: {}",
        result.stderr
    );
    exported_plate_metadata(&dir.join("out/out.3mf"))
}

#[test]
fn native_round_trip_reads_ares_plate_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped("plate settings round trip requires Native");
    };
    let entries = all_settings();
    let input = patch_plate_metadata(&fixture(ONE_PLATE), &entries);
    for (route, args) in [
        ("plain", vec!["--export-3mf", "out.3mf"]),
        ("assemble", vec!["--assemble", "--export-3mf", "out.3mf"]),
    ] {
        let label = format!("round-trip-{route}");
        let (expected, ares_export) = run_export(&runner, &label, &input, &args);
        assert_eq!(expected.len(), 1);
        assert_plate_values(&expected, &entries, &label);
        let reread = native_reread_plate_metadata(&runner, &label, &ares_export);
        assert_eq!(reread, expected, "{label}: Native reread plate metadata");
    }
}
