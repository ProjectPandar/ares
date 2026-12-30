use serde_json::json;

use super::{Case, STL};
use crate::case_support::cli_no_check::gcode;

#[test]
fn inherited_single_nozzle_copy_mode_keeps_parent_hotend_rates() {
    let case = Case::new("namma-copy");
    case.add_vendor("Namma");
    let machine = case.write(
        "machine/My Namma ANA 300X 0.4 nozzle - COPY MODE.json",
        json!({
            "type": "machine",
            "inherits": "Namma ANA 300X 0.4 nozzle - COPY MODE",
            "printer_settings_id": "My Namma ANA 300X 0.4 nozzle - COPY MODE"
        }),
    );
    let process = case.write(
        "process/My Namma process.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @Namma ANA 300X 0.4 nozzle",
            "print_settings_id": "My Namma process"
        }),
    );
    let filament = case.write(
        "filament/My Namma filament.json",
        json!({
            "type": "filament",
            "inherits": "Namma N-ABS @Namma ANA 300X 0.4 nozzle",
            "filament_settings_id": ["My Namma filament"],
            "filament_id": "P709"
        }),
    );
    case.slice(&[machine, process], &[filament], STL);
    let native = gcode(&case.root.join("native/cwd"));
    let native = String::from_utf8(native).unwrap();
    assert!(
        native
            .lines()
            .any(|line| line == "; hotend_cooling_rate = 2,2"),
        "native keeps the parent's two hotend cooling rates; {:?}",
        case.root
    );
    assert!(
        native
            .lines()
            .any(|line| line == "; hotend_heating_rate = 2,2"),
        "native keeps the parent's two hotend heating rates; {:?}",
        case.root
    );
    assert!(
        native
            .lines()
            .any(|line| line == "; different_settings_to_system = ;;"),
        "native adds no printer difference over the inherited system config; {:?}",
        case.root
    );
}
