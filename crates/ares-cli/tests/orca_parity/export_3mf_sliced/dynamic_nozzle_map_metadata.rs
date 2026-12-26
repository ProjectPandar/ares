use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::{invoke, read_members};
use crate::{OrcaRunner, runner::repo_root};

fn height_varying_h2c_project(tower: bool) -> Vec<u8> {
    let source_bytes = fs::read(
        repo_root()
            .join("tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_four_pla.3mf"),
    )
    .unwrap();
    let mut source = zip::ZipArchive::new(Cursor::new(source_bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut member).unwrap();
            settings["compatible_process_expression_group"] = json!(vec![""; 4]);
            settings["pellet_flow_coefficient"] = json!(vec!["0.4157"; 4]);
            settings["enable_prime_tower"] = json!(if tower { "1" } else { "0" });
            output
                .start_file(&name, zip::write::SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else if name == "3D/3dmodel.model" {
            let mut text = String::new();
            member.read_to_string(&mut text).unwrap();
            let from = "1 0 0 0 1 0 0 0 1 127.4 154 5";
            assert_eq!(text.matches(from).count(), 1);
            output
                .start_file(&name, zip::write::SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(
                    text.replace(from, "1 0 0 0 1 0 0 0 0.5 127.4 154 2.5")
                        .as_bytes(),
                )
                .unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn export_slice_info_and_sequence(
    runner: &OrcaRunner,
    tag: &str,
    tower: bool,
    extra_args: &[&str],
) -> [(String, String); 2] {
    let root = runner.work_dir().join(tag);
    let input = root.join("input.3mf");
    fs::create_dir_all(&root).unwrap();
    fs::write(&input, height_varying_h2c_project(tower)).unwrap();
    let mut argv = extra_args.to_vec();
    argv.extend([
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        input.to_str().unwrap(),
    ]);
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("run");
        fs::create_dir_all(&cwd).unwrap();
        assert_eq!(
            invoke(bin, &cwd, &argv),
            Some(0),
            "{engine} export failed for {tag} in {}",
            cwd.display()
        );
        let members = read_members(&cwd.join("out.3mf"));
        let member = |name: &str| {
            let bytes = &members
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| panic!("{name} missing in {engine} export for {tag}"))
                .bytes;
            String::from_utf8(bytes.clone()).unwrap()
        };
        (
            member("Metadata/slice_info.config"),
            member("Metadata/filament_sequence.json"),
        )
    };
    [
        run(runner.bin(), "native"),
        run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares"),
    ]
}

#[test]
fn dynamic_nozzle_map_slice_info_and_filament_sequence_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, tower) in [("dyn-no-tower", false), ("dyn-tower", true)] {
        let [(native_info, native_seq), (ares_info, ares_seq)] = export_slice_info_and_sequence(
            &runner,
            tag,
            tower,
            &["--enable-filament-dynamic-map=1"],
        );
        assert!(
            native_info.contains(r#"<metadata key="enable_filament_dynamic_map" value="true"/>"#),
            "Native slice_info.config must enable dynamic map for {tag}"
        );
        assert!(
            native_info.contains("group_id=\"") && native_info.contains(','),
            "Native slice_info.config must carry multi-nozzle group_id for {tag}"
        );
        assert!(
            native_seq.contains("\"filament_sequence\"") && !native_seq.contains("\"sequence\""),
            "Native filament_sequence.json must use filament_sequence key for {tag}"
        );
        assert_eq!(ares_info, native_info, "slice_info.config for {tag}");
        assert_eq!(ares_seq, native_seq, "filament_sequence.json for {tag}");
    }
}

#[test]
fn static_h2c_control_keeps_sequence_key_and_false_flag() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [(native_info, native_seq), (ares_info, ares_seq)] =
        export_slice_info_and_sequence(&runner, "static-ctrl", false, &[]);
    assert!(
        native_info.contains(r#"<metadata key="enable_filament_dynamic_map" value="false"/>"#),
        "Native static H2C control must keep enable_filament_dynamic_map=false"
    );
    assert!(
        native_seq.contains("\"sequence\"") && !native_seq.contains("\"filament_sequence\""),
        "Native static H2C control must keep sequence key"
    );
    assert_eq!(ares_info, native_info, "static H2C slice_info.config");
    assert_eq!(ares_seq, native_seq, "static H2C filament_sequence.json");
}
