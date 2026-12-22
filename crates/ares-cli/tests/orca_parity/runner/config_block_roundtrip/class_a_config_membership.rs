use super::super::{OrcaRunner, application};
use super::project_catalog_supply::{native, produce};
use serde_json::json;

const H2C_SINGLE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_one_filament.3mf"
);
const ENDER3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const SPIRAL_OFF: &[u8] =
    include_bytes!("../../../../../../tests/parity/arachne-alternate-extra-wall/spiral-off.3mf");

const EXPRESSION: &str = "; compatible_process_expression_group = ";
const FLOW: &str = "; pellet_flow_coefficient = ";

#[test]
fn resolved_h2c_single_config_membership_matches_native_complete_output() {
    check("resolved-h2c-single", H2C_SINGLE, true);
}

#[test]
fn unresolved_ender3_config_membership_omission_matches_native_complete_output() {
    check("unresolved-ender3", ENDER3, false);
}

#[test]
fn unresolved_spiral_off_config_membership_omission_matches_native_complete_output() {
    check("unresolved-spiral-off", SPIRAL_OFF, false);
}

fn check(label: &str, input: &[u8], resolved: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = runner.work.join("input.3mf");
    std::fs::write(&project, input).unwrap();
    let supply = produce(&runner);
    let references = (0..2)
        .map(|index| {
            native(
                &runner,
                &project,
                Some(&supply.join("native")),
                &format!("native-{index}"),
            )
        })
        .collect::<Vec<_>>();
    let normalized = references
        .iter()
        .map(|bytes| {
            crate::golden::normalize_one_generator_line(bytes, crate::golden::GeneratorKind::Orca)
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        normalized[0], normalized[1],
        "Native repeat; {:?}",
        runner.work
    );
    let native_text = std::str::from_utf8(&references[0]).unwrap();
    if resolved {
        assert!(native_text.contains(EXPRESSION), "Native expression group");
        assert!(native_text.contains(FLOW), "Native pellet flow coefficient");
    } else {
        assert!(
            !native_text.contains(EXPRESSION),
            "Native expression omission"
        );
        assert!(!native_text.contains(FLOW), "Native pellet omission");
    }

    let catalog_json = std::fs::read_to_string(supply.join("catalog.json")).unwrap();
    let selection_json = json!({"from_project": true}).to_string();
    let overrides = ares_core::ConfigOverrides::default();
    let result = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::slice_with_profiles_validated(
            input,
            ares_core::ProfileSliceRequest {
                filename: "project.3mf",
                catalog_json: &catalog_json,
                selection_json: &selection_json,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            },
            ares_core::GenerationMetadata::deterministic(2026, 12, 22, 0, 0, 0),
            ares_core::SlicerContext::new(0),
        ));
    let api = result.unwrap_or_else(|error| panic!("API {label}: {error}; {:?}", runner.work));
    std::fs::write(runner.work.join("ares.api.gcode"), &api).unwrap();
    let api_text = std::str::from_utf8(&api).unwrap();
    if resolved {
        assert!(api_text.contains(EXPRESSION), "Ares API expression group");
        assert!(api_text.contains(FLOW), "Ares API pellet flow coefficient");
    } else {
        assert!(
            !api_text.contains(EXPRESSION),
            "Ares API expression omission"
        );
        assert!(!api_text.contains(FLOW), "Ares API pellet omission");
    }
    crate::golden::compare_ordered_bytes_generator_only(&references[0], &api)
        .unwrap_or_else(|error| panic!("API {label} complete output: {error}; {:?}", runner.work));

    let output = runner.work.join("ares.cli.gcode");
    let cli = application::cli_command()
        .arg("slice")
        .arg("--project-preset-catalog")
        .arg(supply.join("catalog.json"))
        .arg("-o")
        .arg(&output)
        .arg(&project)
        .output()
        .unwrap();
    std::fs::write(runner.work.join("cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI {label}: {:?}", runner.work);
    let cli_bytes = std::fs::read(output).unwrap();
    let cli_text = std::str::from_utf8(&cli_bytes).unwrap();
    if resolved {
        assert!(cli_text.contains(EXPRESSION), "Ares CLI expression group");
        assert!(cli_text.contains(FLOW), "Ares CLI pellet flow coefficient");
    } else {
        assert!(
            !cli_text.contains(EXPRESSION),
            "Ares CLI expression omission"
        );
        assert!(!cli_text.contains(FLOW), "Ares CLI pellet omission");
    }
    crate::golden::compare_ordered_bytes_generator_only(&references[0], &cli_bytes)
        .unwrap_or_else(|error| panic!("CLI {label} complete output: {error}; {:?}", runner.work));
}
