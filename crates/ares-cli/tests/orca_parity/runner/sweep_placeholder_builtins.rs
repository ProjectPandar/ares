#![cfg(target_os = "linux")]

//! `PlaceholderParser` `filament_change(expr)` (`PlaceholderParser.cpp:1871-1879,2484`;
//! spec: `docs/architecture/placeholder-filament-change-builtin.md`) and
//! `regex_replace(subject, /pattern/, replacement)` (`PlaceholderParser.cpp:785-802,1882-1886,2489-2490`;
//! spec: `docs/architecture/placeholder-regex-replace-builtin.md`) builtins.

use std::{ffi::OsString, fs, path::Path};

use super::placeholder_deferred_misuse::{DEFERRED_MESSAGE, assert_rejection_matches_native};
use crate::runner::{OrcaRunner, repo_root, sweep_cli_support::compare_cli};

fn run_custom_start_gcode_case(prefix: &str, start_prefix: &str, second_filament: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let parity = repo_root().join("tests/parity");
    let profiles = parity.join("direct-stl-process-compatibility");

    let mut machine: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(profiles.join("machine.json")).unwrap()).unwrap();
    let machine_map = machine.as_object_mut().unwrap();
    let original_start = machine_map["machine_start_gcode"][0]
        .as_str()
        .unwrap()
        .to_owned();
    machine_map.insert(
        "machine_start_gcode".into(),
        serde_json::json!([format!("{start_prefix}\n{original_start}")]),
    );
    let machine_path = root.join("machine.json");
    fs::write(
        &machine_path,
        serde_json::to_string_pretty(&machine).unwrap(),
    )
    .unwrap();

    let mut process: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(profiles.join("process.json")).unwrap()).unwrap();
    process
        .as_object_mut()
        .unwrap()
        .insert("enable_prime_tower".into(), serde_json::json!("0"));
    let process_path = root.join("process.json");
    fs::write(
        &process_path,
        serde_json::to_string_pretty(&process).unwrap(),
    )
    .unwrap();

    let filaments_arg: OsString = if second_filament {
        let second = repo_root()
            .join("OrcaSlicer/resources/profiles/Prusa/filament/Generic ABS @Prusa CORE One.json");
        format!(
            "{};{}",
            profiles.join("filament.json").display(),
            second.display()
        )
        .into()
    } else {
        profiles.join("filament.json").into_os_string()
    };

    let argv: Vec<OsString> = vec![
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine_path.display(), process_path.display()).into(),
        "--load-filaments".into(),
        filaments_arg,
        parity.join("cube10.stl").into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn filament_change_switches_active_filament_and_respects_inactive_branch() {
    let start_prefix = concat!(
        "; fc_before=[filament_type] temp=[nozzle_temperature] dens=[filament_density]\n",
        "; fc_switch={filament_change(1)}after=[filament_type] temp=[nozzle_temperature] dens=[filament_density]\n",
        "; fc_block={filament_change(0); 0} after_block=[filament_type]\n",
        "; fc_inactive={false ? filament_change(1) : 0} still=[filament_type]\n",
        "; fc_trunc={filament_change(1.9)}after_trunc=[filament_type]\n",
        "; fc_reset={filament_change(0)}final=[filament_type]",
    );
    run_custom_start_gcode_case("sweep-placeholder-fc-", start_prefix, true);
}

#[test]
fn filament_change_rejects_deferred_argument_like_native() {
    assert_rejection_matches_native(
        "placeholder-builtins/filament-change-deferred",
        "; FC={filament_change(total_weight)}",
        DEFERRED_MESSAGE,
    );
}

#[test]
fn regex_replace_matches_native_for_basic_captures_nesting_division_and_deferred_output() {
    let start_prefix = concat!(
        "; rr_basic={regex_replace(\"hello 123 world 456\", /[0-9]+/, \"N\")}\n",
        "; rr_cap={regex_replace(\"ab12cd34\", /([a-z]+)([0-9]+)/, \"[$2-$1:$&-$$]\")}\n",
        "; rr_nest={regex_replace(regex_replace(\"a1b\", /[0-9]/, \"2\"), /2/, 6 / 2)}\n",
        "; rr_inactive={false ? regex_replace(123, /1/, \"x\") : \"ok\"}\n",
        "; rr_deferred={regex_replace(\"W=X\", /X/, total_weight)}",
    );
    run_custom_start_gcode_case("sweep-placeholder-rr-", start_prefix, false);
}

#[test]
fn regex_replace_rejects_non_string_subject_like_native() {
    assert_rejection_matches_native(
        "placeholder-builtins/regex-replace-non-string",
        "; RR={regex_replace(123, /1/, \"x\")}",
        "regex_replace() first parameter must be a string.",
    );
}

#[test]
fn regex_replace_rejects_deferred_subject_like_native() {
    assert_rejection_matches_native(
        "placeholder-builtins/regex-replace-deferred-subject",
        "; RR={regex_replace(total_weight, /x/, \"y\")}",
        DEFERRED_MESSAGE,
    );
}

#[test]
fn regex_replace_propagates_deferred_mark_to_subsequent_arithmetic() {
    assert_rejection_matches_native(
        "placeholder-builtins/regex-replace-deferred-result",
        "; RR={regex_replace(\"X\", /X/, total_weight) - 1}",
        DEFERRED_MESSAGE,
    );
}
