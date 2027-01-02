//! Multi-extruder `nozzle_count_dialog` index bounds (`MultiNozzleSync.cpp:251-260,340-341`).

use ares_core::{NozzleCountPrinter, NozzleVolumeType, PlaterSession};

const SINGLE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

#[test]
fn nozzle_count_dialog_handles_third_extruder_without_underflow() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    let printer = NozzleCountPrinter::from_config_json(
        r#"{
            "nozzle_diameter": ["0.4", "0.4", "0.4"],
            "extruder_max_nozzle_count": ["2", "2", "3"],
            "extruder_type": ["Direct Drive", "Direct Drive", "Direct Drive"],
            "extruder_variant_list": [
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard"
            ]
        }"#,
    )
    .unwrap();
    let volume_types = [
        NozzleVolumeType::Standard,
        NozzleVolumeType::Standard,
        NozzleVolumeType::Standard,
    ];
    session.seed_nozzle_stats(Some(printer), &volume_types);

    let dialog = session
        .nozzle_count_dialog(2, &volume_types)
        .expect("extruder 2 opens a dialog");
    assert_eq!(dialog.extruder, 2);
    assert_eq!(dialog.max, 3);
    assert!(
        dialog.force_no_zero,
        "upstream signed 1 - 2 = -1 yields total 0, setting force_no_zero"
    );
}

#[test]
fn nozzle_stats_seed_uses_printer_default_volume_type() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    let printer = NozzleCountPrinter::from_config_json(
        r#"{
            "nozzle_diameter": ["0.4"],
            "extruder_max_nozzle_count": ["2"],
            "default_nozzle_volume_type": ["High Flow"]
        }"#,
    )
    .unwrap();
    session.seed_nozzle_stats(Some(printer), &[NozzleVolumeType::Standard]);
    let high_flow = session
        .nozzle_count_state(&[NozzleVolumeType::HighFlow])
        .expect("stats were seeded");
    assert_eq!(high_flow.badges, vec![Some(2)]);
}
