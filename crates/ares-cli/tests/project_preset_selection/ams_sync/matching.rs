use super::{Checks, fixtures::*};
use serde_json::json;

#[test]
fn first_compatible_base_wins_and_only_compatible_user_overrides_survive() {
    let mut checks = Checks::default();
    let incompatible = "User Incompatible PLA";
    let user_root = "User Root";
    let profiles = [
        filament("A PLA", "PLA", "pla"),
        filament(PLA, "PLA", "pla"),
        filament(PETG, "PETG", "petg"),
    ];
    let users = [
        user(USER, PLA, json!({})),
        user(incompatible, PLA, json!({"compatible_printers":["Other"]})),
        user(
            user_root,
            "",
            json!({"filament_id":"user-root","filament_type":["ABS"]}),
        ),
    ];
    let mut unchanged = tray(5, "abs", "ABS", "#ABABAB");
    unchanged.1["filament_changed"] = json!(false);
    let trays = vec![
        tray(0, "pla", "PLA", "#111111"),
        tray(1, "pla", "PLA", "#222222"),
        tray(2, "pla", "PLA", "#333333"),
        tray(3, "pla", "PLA", "#444444"),
        tray(4, "user-root", "ABS", "#555555"),
        unchanged,
    ];
    checks.compare(
        "base-and-user-overrides",
        &catalog_with(&profiles, &users),
        &request(
            SINGLE,
            state(&[PETG, USER, incompatible, PLA, PLA, PETG], 1),
            trays,
            overwrite(),
        ),
    );
    checks.finish();
}

#[test]
fn generic_prefix_and_longest_whole_word_match_drive_ordered_notices() {
    let mut checks = Checks::default();
    let mut wrong_process = filament("Unavailable Nylon", "NYLON", "nylon");
    wrong_process["compatible_prints"] = json!(["Other Process"]);
    let profiles = [
        filament(PLA, "PLA", "pla"),
        filament("Generic PETG Alpha", "PETG", "petg"),
        filament("Generic PA", "PA", "pa"),
        filament("Generic PA-CF", "PA-CF", "pa-cf"),
        filament("Generic ASA", "ASA", "asa"),
        wrong_process,
    ];
    let trays = vec![
        tray(17, "missing", "", "#777777"),
        tray(2, "missing", "PETG", "#111111"),
        tray(3, "missing", "super PA-cf Sparkle", "#222222"),
        tray(4, "missing", "XASA", "#333333"),
        tray(5, "nylon", "NYLON", "#444444"),
        tray(6, "missing", "RUBBER", "#555555"),
        tray(7, "missing", "asa Sparkle", "#666666"),
    ];
    checks.compare(
        "generic-and-unknown-notices",
        &catalog_with(&profiles, &[]),
        &request(SINGLE, state(&[PLA, PLA, PLA, PLA], 1), trays, overwrite()),
    );
    checks.finish();
}

#[test]
fn first_system_fallback_can_be_hidden_and_a_tray_without_fallback_is_skipped() {
    let mut checks = Checks::default();
    let first = filament("A Random Material", "PETG", "petg");
    let mut bad = filament("Unavailable", "NYLON", "nylon");
    bad["compatible_printers"] = json!(["Other"]);
    let trays = vec![
        tray(0, "nylon", "NYLON", "#111111"),
        tray(9, "missing", "FOAM", "#222222"),
    ];
    checks.compare(
        "first-system-fallback",
        &catalog_with(&[bad.clone(), first], &[]),
        &request(SINGLE, state(&[], 1), trays.clone(), overwrite()),
    );
    checks.compare(
        "no-fallback-skips",
        &catalog_with(&[bad], &[]),
        &request(SINGLE, state(&[], 1), trays, overwrite()),
    );
    checks.finish();
}
