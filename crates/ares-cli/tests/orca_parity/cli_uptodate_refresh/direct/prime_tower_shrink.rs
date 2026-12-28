use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::{artifact_dir, gcodes_support::repack_file};
use crate::{
    golden::compare_ordered_bytes_generator_only,
    runner::{OrcaRunner, repo_root},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    ByLayer,
    TwoPlates,
    ByObject,
}

#[test]
fn same_bed_refresh_preserves_generated_prime_tower() {
    compare(false, Layout::ByLayer);
}

#[test]
fn smaller_bed_refresh_recenters_generated_prime_tower() {
    compare(true, Layout::ByLayer);
}

#[test]
fn smaller_bed_refresh_reuses_first_tower_anchor_for_second_plate() {
    compare(true, Layout::TwoPlates);
}

#[test]
fn same_bed_refresh_preserves_by_object_placement() {
    compare(false, Layout::ByObject);
}

#[test]
fn smaller_bed_refresh_recenters_by_object_plate_without_tower_footprint() {
    compare(true, Layout::ByObject);
}

fn compare(shrink: bool, layout: Layout) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    let source = fs::read(
        repo_root().join("tests/parity/validation/skirt_wipe_tower_flush/per-object-tower.3mf"),
    )
    .unwrap();
    let input = match layout {
        Layout::ByLayer => source,
        Layout::TwoPlates => duplicate_plate(&source),
        Layout::ByObject => by_object_plate(&source),
    };
    let model = root.join("model.3mf");
    if shrink {
        repack_file(&input, &model, |settings| {
            settings.insert(
                "printable_area".into(),
                json!(["0x0", "230x0", "230x230", "0x230"]),
            );
            for key in ["wipe_tower_x", "wipe_tower_y"] {
                assert_eq!(settings[key], json!(["150"]));
            }
        });
    } else {
        fs::write(&model, input).unwrap();
    }

    let two_plates = layout == Layout::TwoPlates;
    let selector = if two_plates { "0" } else { "1" };
    let run = |bin: &Path, target: &str| {
        let dir = root.join(target);
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::create_dir(dir.join("tmp")).unwrap();
        let argv = [
            "--uptodate",
            "--slice",
            selector,
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ];
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .args(argv)
                .arg(&model)
                .current_dir(&dir)
                .env("TMPDIR", dir.join("tmp")),
        );
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        assert!(output.status.success(), "{dir:?}: {}", output.status);
        let report: Value =
            serde_json::from_slice(&fs::read(dir.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], 0, "{dir:?}");
        assert_eq!(report["plate_index"], if two_plates { 0 } else { 1 });
        (1..=if two_plates { 2 } else { 1 })
            .map(|plate| fs::read(dir.join(format!("out/plate_{plate}.gcode"))).unwrap())
            .collect::<Vec<_>>()
    };
    let native = run(runner.bin(), "native");
    for gcode in &native {
        let text = std::str::from_utf8(gcode).unwrap();
        assert_eq!(
            text.contains(";TYPE:Prime tower\n"),
            layout != Layout::ByObject,
            "{root:?}"
        );
        if layout == Layout::ByObject {
            assert!(text.contains("; print_sequence = by object\n"), "{root:?}");
        }
    }
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    for (index, (expected, actual)) in native.iter().zip(&ares).enumerate() {
        compare_ordered_bytes_generator_only(expected, actual)
            .unwrap_or_else(|error| panic!("plate {}: {error}; {root:?}", index + 1));
    }
}

fn by_object_plate(source: &[u8]) -> Vec<u8> {
    edit_layout(source, |name, text| {
        if name == "3D/3dmodel.model" {
            assert_eq!(text.matches(" 110 116 5\"").count(), 1);
            assert_eq!(text.matches(" 110 104 5\"").count(), 1);
            text.replace(" 110 116 5\"", " 90 160 5\"")
                .replace(" 110 104 5\"", " 90 68 5\"")
        } else {
            assert_eq!(text.matches("  <plate>\n").count(), 1);
            text.replace(
                "  <plate>\n",
                "  <plate>\n    <metadata key=\"print_sequence\" value=\"by object\"/>\n",
            )
        }
    })
}

fn duplicate_plate(source: &[u8]) -> Vec<u8> {
    edit_layout(source, duplicate_plate_xml)
}

fn edit_layout(source: &[u8], edit: impl Fn(&str, &str) -> String) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if !matches!(
            name.as_str(),
            "3D/3dmodel.model" | "Metadata/model_settings.config"
        ) {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        output
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(edit(&name, &text).as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn duplicate_plate_xml(name: &str, text: &str) -> String {
    if name == "3D/3dmodel.model" {
        // A 230 mm saved bed has 276 mm plate stride; keep the local poses.
        let items: Vec<_> = text
            .lines()
            .filter(|line| line.trim_start().starts_with("<item "))
            .collect();
        assert_eq!(items.len(), 2);
        let duplicate = items
            .iter()
            .map(|item| {
                item.replace("p:UUID=\"0000000", "p:UUID=\"1000000")
                    .replace(" 110 ", " 386 ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        text.replace("</build>", &format!("{duplicate}\n  </build>"))
    } else {
        let (_, rest) = text.split_once("  <plate>").unwrap();
        let (plate, _) = rest.split_once("  </plate>").unwrap();
        let duplicate = plate
            .replace(
                "key=\"plater_id\" value=\"1\"",
                "key=\"plater_id\" value=\"2\"",
            )
            .replace(
                "key=\"instance_id\" value=\"0\"",
                "key=\"instance_id\" value=\"1\"",
            )
            .replace("\"45\"", "\"145\"")
            .replace("\"56\"", "\"156\"");
        text.replacen(
            "  </plate>",
            &format!("  </plate>\n  <plate>{duplicate}  </plate>"),
            1,
        )
    }
}
