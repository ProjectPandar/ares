#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::export_3mf_sliced::invoke;
use crate::{OrcaRunner, artifacts, golden::compare_ordered_bytes_generator_only};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const SINGLE: &[u8] = include_bytes!("../../../../tests/parity/planar-cut/clone-single.3mf");
const TWO_PARTS: &[u8] =
    include_bytes!("../../../../tests/parity/saved-part-options/multipart.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const GCODE: &str = "Metadata/plate_1.gcode";

fn metadata(entries: &[(&str, &str)]) -> String {
    entries
        .iter()
        .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
        .collect()
}

fn fixture(entries: &[(&str, &str)]) -> Vec<u8> {
    rewrite(SINGLE, |mut xml| {
        let marker = r#"<metadata key="name" value="cut-prism.stl"/>"#;
        let metadata = metadata(entries);
        let first = xml.find(marker).unwrap();
        xml.insert_str(first + marker.len(), &metadata);
        let second = xml[first + marker.len()..].find(marker).unwrap() + first + marker.len();
        xml.insert_str(second + marker.len(), &metadata);
        xml
    })
}

fn rewrite(archive: &[u8], edit: impl Fn(String) -> String) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            bytes = edit(String::from_utf8(bytes).unwrap()).into_bytes();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn member(archive: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut file = zip.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    Some(bytes)
}

fn compare(label: &str, input: &[u8], slice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("model-config-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv: Vec<&str> = if slice {
        vec!["--slice", "0", "--export-3mf", "out.3mf", "input.3mf"]
    } else {
        vec!["--export-3mf", "out.3mf", "input.3mf"]
    };
    let export = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let code = invoke(bin, &cwd, &argv);
        (code, fs::read(cwd.join("out.3mf")).ok())
    };
    let (native_code, native_archive) = export(runner.bin(), "native");
    let (ares_code, ares_archive) = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native_code, Some(0), "{label}: Native failed: {root:?}");
    assert_eq!(ares_code, native_code, "{label}: exit: {root:?}");
    let native_archive = native_archive.unwrap();
    let ares_archive = ares_archive.unwrap();
    assert_eq!(
        member(&ares_archive, MODEL_SETTINGS).unwrap(),
        member(&native_archive, MODEL_SETTINGS).unwrap(),
        "{label}: model_settings.config differs: {root:?}"
    );
    if slice {
        let native_gcode = member(&native_archive, GCODE).expect("native G-code");
        let ares_gcode = member(&ares_archive, GCODE).expect("ares G-code");
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|error| panic!("{label}: G-code differs: {error}: {root:?}"));
    }
}

#[test]
fn known_extra_object_and_part_keys_roundtrip_like_native() {
    let input = fixture(&[
        ("timelapse_type", "0"),
        ("nozzle_diameter", "0.4"),
        ("travel_speed", "120"),
    ]);
    compare("known-export", &input, false);
    compare("known-slice-export", &input, true);
}

#[test]
fn unknown_object_and_part_keys_are_ignored_like_native() {
    let input = fixture(&[("unknown_key_x", "5")]);
    compare("unknown-export", &input, false);
    compare("unknown-slice-export", &input, true);
}

/// `bbs_3mf.cpp:2387-2388`: an object's only part loses its extruder, no other option.
#[test]
fn single_part_extruder_is_erased_while_an_unowned_key_stays_like_native() {
    let part = r#"<part id="1" subtype="normal_part">"#;
    let entries = metadata(&[("extruder", "3"), ("travel_speed", "120")]);
    let input = rewrite(SINGLE, |xml| {
        assert!(xml.contains(part));
        xml.replace(part, &format!("{part}{entries}"))
    });
    compare("single-part-export", &input, false);
    compare("single-part-slice-export", &input, true);
}

/// `bbs_3mf.cpp:2396-2399`: extruder 0 is erased, one above the filament count becomes 1.
#[test]
fn part_extruders_outside_the_filament_range_are_normalized_like_native() {
    let input = rewrite(TWO_PARTS, |xml| {
        let first = r#"<metadata key="name" value="base-box.stl"/>"#;
        let second = r#"<metadata key="name" value="overlay-box.stl"/>
      <metadata key="extruder" value="1"/>"#;
        assert!(xml.contains(first) && xml.contains(second));
        xml.replace(first, &format!("{first}{}", metadata(&[("extruder", "0")])))
            .replace(second, &second.replace(r#"value="1""#, r#"value="9""#))
    });
    compare("part-extruders-export", &input, false);
    compare("part-extruders-slice-export", &input, true);
}

/// Parts that share a mesh have the same id; each one keeps its own options.
#[test]
fn parts_with_a_shared_mesh_keep_their_own_keys_like_native() {
    let input = rewrite(TWO_PARTS, |xml| {
        let first = r#"<metadata key="name" value="base-box.stl"/>"#;
        let second = r#"<metadata key="name" value="overlay-box.stl"/>"#;
        let part = r#"<part id="2""#;
        assert!([first, second, part].iter().all(|text| xml.contains(text)));
        let own = metadata(&[
            ("travel_speed", "120"),
            ("top_shell_layers", "4"),
            ("timelapse_type", "1"),
        ]);
        xml.replace(part, r#"<part id="1""#)
            .replace(first, &format!("{first}{own}"))
            .replace(
                second,
                &format!("{second}{}", metadata(&[("travel_speed", "80")])),
            )
    });
    compare("shared-mesh-export", &input, false);
    compare("shared-mesh-slice-export", &input, true);
}
