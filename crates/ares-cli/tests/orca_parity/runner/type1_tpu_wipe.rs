use std::{
    fs,
    io::{Cursor, Write},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};

use crate::{
    OrcaRunner, golden,
    runner::{application, native_api_cli::NativeCase},
};

// Two synthetic 10 mm cubes on the stock H2C 0.8 mm Standard setup.
const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");

fn first_wipe(gcode: &str) -> [&str; 2] {
    const ENTRY: &str = "; CP_TOOLCHANGE_WIPE CT0 FL1\n";
    let (_, block) = gcode
        .split_once("; CP TOOLCHANGE START\n; toolchange #1\n")
        .unwrap();
    let (preamble, wipe) = block.split_once(ENTRY).unwrap();
    assert!(preamble.lines().any(|line| line == "T1"));
    let label = preamble.split_once('\n').unwrap().0;
    let start = preamble.rfind("\nG4 S0\n").unwrap() + 1;
    let mut end = preamble.len() + ENTRY.len();
    for line in wipe.split_inclusive('\n') {
        end += line.len();
        if line.starts_with("G1 ")
            && line
                .split_ascii_whitespace()
                .any(|word| word.starts_with(['X', 'Y']))
            && line
                .split_ascii_whitespace()
                .any(|word| word.starts_with('E'))
        {
            return [label, &block[start..end]];
        }
    }
    panic!("missing first XY wipe extrusion");
}

#[test]
fn h2c_type1_enters_the_new_head_wipe_directly_with_incoming_material_label() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, PROJECT, "h2c-tpu-wipe-entry-");
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            PROJECT,
            GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(case.root.join("ares.api.gcode"), &api).unwrap();
    let api = std::str::from_utf8(&api).unwrap();
    for gcode in [&case.native, api] {
        assert!(gcode.contains("; prime_tower_skip_points = 0\n"));
        assert!(gcode.contains("; filament_type = PLA;TPU\n"));
        assert!(gcode.contains("; filament_map = 1,2\n"));
        assert!(gcode.contains("; filament_nozzle_map = 0,1\n"));
    }
    let [expected_label, expected_entry] = first_wipe(&case.native);
    let [label, entry] = first_wipe(api);
    let label_difference = golden::first_difference(expected_label.as_bytes(), label.as_bytes())
        .map(|difference| difference.to_string());
    let entry_difference = golden::first_difference(expected_entry.as_bytes(), entry.as_bytes())
        .map(|difference| difference.to_string());
    assert!(
        label_difference.is_none() && entry_difference.is_none(),
        "Type1 material label: {label_difference:?}; new-head wipe entry: {entry_difference:?}; {:?}",
        case.root
    );
}

fn project_without_reverse_travel() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            assert_eq!(config["filament_ramming_travel_time"][1], "20");
            config["filament_ramming_travel_time"][1] = "0".into();
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn compare_reverse_travel(project: &[u8], case_name: &str, reverse: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, case_name);
    let native = &case.native;
    assert!(native.contains("; prime_tower_skip_points = 0\n"));
    assert!(native.contains("; filament_nozzle_map = 0,1\n"));
    let travel_time = if reverse { 20 } else { 0 };
    assert!(native.contains(&format!(
        "; filament_ramming_travel_time = 0,{travel_time}\n"
    )));
    let mut blocks = native
        .split("; NOZZLE_CHANGE_START OF1 NF0 ON1 NN0\n")
        .skip(1)
        .peekable();
    assert!(blocks.peek().is_some(), "missing outgoing TPU ramming");
    for block in blocks {
        let (ramming, _) = block
            .split_once("; NOZZLE_CHANGE_END OF1 NF0 ON1 NN0\n")
            .unwrap();
        let mut motion = ramming.lines().filter(|line| {
            line.starts_with("G1 ")
                && line
                    .split_ascii_whitespace()
                    .any(|word| word.starts_with(['X', 'Y']))
        });
        assert!(
            motion.by_ref().any(|line| line
                .split_ascii_whitespace()
                .any(|word| word.starts_with('E'))),
            "ramming must still extrude"
        );
        let last_is_travel = motion.next_back().is_some_and(|line| {
            !line
                .split_ascii_whitespace()
                .any(|word| word.starts_with('E'))
        });
        assert_eq!(last_is_travel, reverse, "outgoing TPU ramming tail");
    }
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn h2c_type1_times_the_old_head_reverse_travel() {
    compare_reverse_travel(PROJECT, "h2c-tpu-reverse-travel-", true);
}

#[test]
fn h2c_type1_omits_old_head_reverse_travel_at_zero_configured_time() {
    compare_reverse_travel(
        &project_without_reverse_travel(),
        "h2c-tpu-zero-reverse-travel-",
        false,
    );
}
