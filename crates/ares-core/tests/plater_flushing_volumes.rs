use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, FlushingVolumes, GenerationMetadata, GuiProfileSliceRequest,
    Placement, PlaterSession, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const TWO_SLOTS: &[u8] =
    include_bytes!("../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");
const NOZZLES: usize = 2;

fn edit_settings(source: &[u8], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(member).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        edit(&mut settings);
        output
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&settings).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// A single-extruder multi-material J1 project (two nozzles) with one slot per colour. Each
/// nozzle's cell `from -> to` holds `100 * (nozzle + 1) + 10 * from + to`.
fn slots(colours: &[&str], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let count = colours.len();
    let per_slot = |value: &str| json!(vec![value; count]);
    edit_settings(TWO_TOOLS, |settings| {
        settings["single_extruder_multi_material"] = json!("1");
        settings["filament_colour"] = json!(colours);
        settings["filament_multi_colour"] = json!(colours);
        settings["filament_colour_type"] = per_slot("1");
        settings["filament_settings_id"] = per_slot("Snapmaker J1 PLA");
        settings["filament_density"] = per_slot("1.24");
        settings["filament_diameter"] = per_slot("1.75");
        settings["filament_ids"] = per_slot("OFSa39yP");
        settings["filament_is_support"] = per_slot("0");
        settings["filament_self_index"] =
            json!((1..=count).map(|slot| slot.to_string()).collect::<Vec<_>>());
        settings["filament_flow_ratio"] = per_slot("0.98");
        settings["flush_volumes_vector"] = json!(vec!["140"; 2 * count]);
        settings["flush_volumes_matrix"] = json!(
            (0..NOZZLES * count * count)
                .map(|cell| {
                    let (nozzle, from, to) =
                        (cell / (count * count), cell / count % count, cell % count);
                    if from == to {
                        0
                    } else {
                        100 * (nozzle + 1) + 10 * from + to
                    }
                    .to_string()
                })
                .collect::<Vec<_>>()
        );
        edit(settings);
    })
}

/// Slot 3 is a mixed filament of slots 1 and 2.
fn with_mixed_third(settings: &mut Value) {
    settings["filament_is_mixed"] = json!(["0", "0", "1"]);
    settings["filament_mixed_components"] = json!(["", "", "1,2"]);
    settings["filament_mixed_sublayer_ratios"] = json!(["", "", "1,1"]);
}

/// The minimum flush volume of each nozzle is its `nozzle_volume` when no long retraction applies.
fn nozzle_volumes(settings: &mut Value) {
    settings["nozzle_volume"] = json!(["5", "900"]);
    settings["enable_long_retraction_when_cut"] = json!("0");
}

fn matrix(session: &PlaterSession) -> Vec<f64> {
    session
        .project()
        .settings()
        .project
        .print
        .flush_volumes_matrix
        .0
        .clone()
}

fn data(session: &PlaterSession) -> FlushingVolumes {
    session
        .flushing_volumes(&ConfigOverrides::default())
        .unwrap()
}

fn flush(matrices: &[&[f64]], multipliers: &[f64]) -> FilamentSlotEdit {
    FilamentSlotEdit::Flush {
        matrices: matrices.iter().map(|matrix| matrix.to_vec()).collect(),
        multipliers: multipliers.to_vec(),
    }
}

fn saved_settings(archive: Vec<u8>) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    serde_json::from_value::<Vec<String>>(value.clone())
        .unwrap()
        .iter()
        .map(|value| value.parse().unwrap())
        .collect()
}

#[test]
fn the_dialog_shows_each_nozzles_physical_matrix_beside_its_recalculated_defaults() {
    let project = slots(&["#CF3020", "#00C1AE", "#123456"], |settings| {
        with_mixed_third(settings);
        nozzle_volumes(settings);
        settings["flush_multiplier"] = json!(["0.5"]);
    });
    let session = PlaterSession::load(project).unwrap();
    // Add gives slot 2 the first palette colour, #00C1AE, and computes its transitions as
    // `CalcFlushingVolumes` does for every pair.
    let mut reference = PlaterSession::load(slots(&["#CF3020"], |settings| {
        nozzle_volumes(settings);
        settings["flush_multiplier"] = json!(["1", "1"]);
    }))
    .unwrap();
    reference
        .edit_filament_slots(FilamentSlotEdit::Add)
        .unwrap();
    let recalculated = matrix(&reference);

    let dialog = data(&session);
    // The mixed slot has no row or column (`physical_filament_config_indices`).
    assert_eq!(dialog.colours, ["#CF3020", "#00C1AE"]);
    assert_eq!(dialog.nozzles.len(), NOZZLES);
    for (nozzle, table) in dialog.nozzles.iter().enumerate() {
        let base = 100.0 * (nozzle as f64 + 1.0);
        assert_eq!(table.matrix, [0.0, base + 1.0, base + 10.0, 0.0]);
        let offset = nozzle * 4;
        assert_eq!(table.defaults, recalculated[offset..offset + 4]);
        assert_ne!(table.defaults, [0.0; 4]);
        assert_eq!(table.max_volume, 20000);
    }
    // `flush_multiplier` is resized to the nozzle count with 1.
    assert_eq!(dialog.nozzles[0].multiplier, 0.5);
    assert_eq!(dialog.nozzles[1].multiplier, 1.0);
    // The smaller of the nozzle's volume and the standard dataset's least volume, 26.
    assert_eq!(dialog.nozzles[0].min_volume, 5);
    assert_eq!(dialog.nozzles[1].min_volume, 26);
    assert!(dialog.modified);
    assert_eq!(dialog.stored.flush_multiplier, [0.5]);
    assert_eq!(dialog.stored.flush_volumes_matrix, matrix(&session));

    // A matrix that equals the defaults under multiplier 1 is not modified.
    let defaults = data(&reference);
    assert!(!defaults.modified);
    for table in &defaults.nozzles {
        assert_eq!(table.matrix, table.defaults);
    }
}

#[test]
fn ok_clamps_each_nozzle_by_its_multiplier_and_keeps_the_mixed_slots_cells() {
    let project = slots(&["#CF3020", "#307CC0", "#123456"], with_mixed_third);
    let mut session = PlaterSession::load(project).unwrap();
    let fixture = matrix(&session);
    let before_edit = session.snapshot();
    let view = session
        .edit_filament_slots(flush(
            &[&[0.0, 30000.0, 250.4, 0.0], &[0.0, 7.0, 8.0, 0.0]],
            &[2.0, 0.0],
        ))
        .unwrap();
    assert!(view.edited);

    let edited = matrix(&session);
    let cell = |nozzle: usize, from: usize, to: usize| nozzle * 9 + from * 3 + to;
    let mut expected = fixture.clone();
    // storeData clamps a cell to max / multiplier: 20000 / 2 on nozzle 1, no limit for 0.
    expected[cell(0, 0, 1)] = 10000.0;
    expected[cell(0, 1, 0)] = 250.4;
    expected[cell(1, 0, 1)] = 7.0;
    expected[cell(1, 1, 0)] = 8.0;
    assert_eq!(edited, expected);
    let multipliers = &session
        .project()
        .settings()
        .project
        .print
        .flush_multiplier
        .0;
    assert_eq!(
        multipliers.iter().map(|value| value.0).collect::<Vec<_>>(),
        [2.0, 0.0]
    );

    let dialog = data(&session);
    assert_eq!(dialog.nozzles[0].matrix, [0.0, 10000.0, 250.4, 0.0]);
    assert_eq!(dialog.nozzles[1].multiplier, 0.0);
    assert!(dialog.modified);

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let settings = saved_settings(saved.clone());
    assert_eq!(numbers(&settings["flush_volumes_matrix"]), expected);
    assert_eq!(numbers(&settings["flush_multiplier"]), [2.0, 0.0]);
    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(data(&reopened), dialog);

    // Unlike upstream, the edit takes its own undo snapshot (web-flushing-volumes-dialog.md).
    session.load_snapshot(&before_edit);
    assert_eq!(matrix(&session), fixture);
    assert!(!session.filament_slots().edited);
    assert_eq!(data(&session).nozzles[0].multiplier, 0.3);
}

#[test]
fn a_recolour_after_a_flush_edit_recomputes_only_the_recoloured_slots_transitions() {
    let mut session =
        PlaterSession::load(slots(&["#CF3020", "#307CC0", "#123456"], |_| {})).unwrap();
    let edited = [0.0, 500.0, 500.0, 500.0, 0.0, 500.0, 500.0, 500.0, 0.0];
    session
        .edit_filament_slots(flush(&[&edited, &edited], &[1.0, 1.0]))
        .unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Colour {
            slot: 1,
            colours: vec!["#00C1AE".to_owned()],
            gradient: false,
        })
        .unwrap();
    for table in data(&session).nozzles {
        for (from, to) in [(1, 2), (2, 1)] {
            assert_eq!(table.matrix[from * 3 + to], 500.0);
        }
        for (from, to) in [(0, 1), (0, 2), (1, 0), (2, 0)] {
            assert_eq!(table.matrix[from * 3 + to], table.defaults[from * 3 + to]);
            assert_ne!(table.matrix[from * 3 + to], 500.0);
        }
    }
}

#[test]
fn a_flush_edit_the_dialog_cannot_produce_is_rejected_without_change() {
    let project = slots(&["#CF3020", "#307CC0", "#123456"], with_mixed_third);
    let mut session = PlaterSession::load(project).unwrap();
    let view = session.filament_slots();
    let before = data(&session);
    let cells = [0.0, 1.0, 2.0, 0.0];
    for edit in [
        flush(&[], &[]),
        flush(&[&cells], &[1.0, 1.0]),
        flush(&[&cells, &cells, &cells], &[1.0, 1.0, 1.0]),
        flush(&[&cells, &[0.0; 9]], &[1.0, 1.0]),
        flush(&[&cells, &[0.0, f64::NAN, 1.0, 0.0]], &[1.0, 1.0]),
        flush(&[&cells, &[0.0, f64::INFINITY, 1.0, 0.0]], &[1.0, 1.0]),
        flush(&[&cells, &cells], &[1.0, 3.5]),
        flush(&[&cells, &cells], &[-0.1, 1.0]),
        flush(&[&cells, &cells], &[f64::NAN, 1.0]),
    ] {
        assert!(
            session.edit_filament_slots(edit.clone()).is_err(),
            "{edit:?}"
        );
        assert_eq!(session.filament_slots(), view);
        assert_eq!(data(&session), before);
    }
}

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "printer.json": {
                "type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system",
                "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon",
                "printer_variant": "0.4", "single_extruder_multi_material": "1",
                "nozzle_diameter": [0.4], "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system",
                "instantiation": "true", "enable_prime_tower": "0"
            },
            "pla.json": {
                "type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true"
            }
        }
    }], "imports": []})
    .to_string()
}

fn gcode_value(gcode: &[u8], key: &str) -> Option<String> {
    let marker = format!("; {key} = ");
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(&marker).map(str::to_owned))
}

fn gcode_numbers(gcode: &[u8], key: &str) -> Vec<f64> {
    gcode_value(gcode, key)
        .unwrap()
        .split(',')
        .map(|value| value.parse().unwrap())
        .collect()
}

#[tokio::test]
async fn the_dialog_edits_the_selected_presets_matrix_that_the_gcode_and_saved_project_follow() {
    let project = edit_settings(TWO_SLOTS, |settings| {
        settings["filament_settings_id"] = json!(["Acme PLA", "Acme PLA"]);
        settings["inherits_group"] = json!(["", "", "", ""]);
        settings["enable_prime_tower"] = json!("0");
    });
    let catalog = catalog();
    // The selection's palette and flush data, as the web sends them with every slice and save. They
    // differ from the project's own 205/229 and 0.3.
    let overrides = ConfigOverrides::from_json(
        br##"{"filament_colour":["#CF3020","#307CC0"],
              "filament_multi_colour":["#CF3020","#307CC0"],
              "filament_colour_type":["1","1"],
              "flush_volumes_matrix":["0","300","400","0"],
              "flush_multiplier":["0.5"]}"##,
    )
    .unwrap();
    let request = ProfileSliceRequest {
        filename: "two-slots.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let mut session = PlaterSession::load_with_profiles(project, GuiProfileSliceRequest(request))
        .await
        .unwrap();
    let dialog = session
        .flushing_volumes_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    assert_eq!(dialog.colours, ["#CF3020", "#307CC0"]);
    assert_eq!(dialog.nozzles.len(), 1);
    assert_eq!(dialog.nozzles[0].matrix, [0.0, 300.0, 400.0, 0.0]);
    assert_eq!(dialog.nozzles[0].multiplier, 0.5);

    session
        .edit_filament_slots(flush(&[&[0.0, 150.0, 160.0, 0.0]], &[2.0]))
        .unwrap();
    let dialog = session
        .flushing_volumes_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    assert_eq!(dialog.nozzles[0].matrix, [0.0, 150.0, 160.0, 0.0]);
    assert_eq!(dialog.stored.flush_volumes_matrix, [0.0, 150.0, 160.0, 0.0]);
    assert_eq!(dialog.stored.flush_multiplier, [2.0]);

    let metadata = GenerationMetadata::default();
    let gcode =
        slice_plater_with_profiles(&session, request, false, metadata, SlicerContext::new(0))
            .await
            .unwrap()
            .gcode;
    // The G-code writes the matrix times the multiplier (GCode.cpp:8275-8293).
    assert_eq!(
        gcode_numbers(&gcode, "flush_volumes_matrix"),
        [0.0, 300.0, 320.0, 0.0]
    );
    assert_eq!(gcode_numbers(&gcode, "flush_multiplier"), [2.0]);

    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    let settings = saved_settings(saved);
    assert_eq!(
        numbers(&settings["flush_volumes_matrix"]),
        [0.0, 150.0, 160.0, 0.0]
    );
    assert_eq!(numbers(&settings["flush_multiplier"]), [2.0]);
}
