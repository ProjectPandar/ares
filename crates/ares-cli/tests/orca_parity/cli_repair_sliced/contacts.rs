use std::{ffi::OsString, fs, path::Path};

use ares_core::{
    CliPresetProject, CliProjectSliceRequest, CliUpwardMachine, ConfigOverrides,
    GenerationMetadata, SliceError, SlicedPlate, SlicerContext, UpwardMachineInput,
};

use super::{OrcaRunner, artifacts, gcode, resaved_by_native, run};

#[test]
fn cli_repair_contact_dome_matches_native() {
    compare("object-layer-profiles/dome.3mf");
}

#[test]
fn cli_repair_contact_tree_support_dome_matches_native() {
    compare("object-layer-profiles/tree-support-dome.3mf");
}

#[test]
fn cli_repair_contact_adaptive_scarf_matches_native() {
    compare("scarf-fitted-ramp-split/adaptive-scarf.3mf");
}

#[test]
fn cli_repair_contact_fixed_cap_matches_native() {
    compare("scarf-fitted-ramp-split/fixed-cap-ordinary-arcs.3mf");
}

#[test]
fn cli_repair_contact_linear_scarf_matches_native() {
    compare("scarf-fitted-ramp-split/fixed-scarf-linear.3mf");
}

#[test]
fn cli_repair_contact_fixed_scarf_matches_native() {
    compare("scarf-fitted-ramp-split/fixed-scarf.3mf");
}

fn compare(relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-contact-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity")
        .join(relative);
    let saved = resaved_by_native(&runner, &root, &fixture);
    let mut args = ["--repair", "--slice", "1", "--outputdir", "out"]
        .map(OsString::from)
        .to_vec();
    args.push(saved.as_os_str().to_owned());
    let native = run(runner.bin(), &root, "native", &args);
    assert!(native.status.success(), "{root:?}");
    let expected = gcode(&root.join("native/cwd"));
    assert!(!expected.is_empty());

    let cli = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    let api = slice_repaired(&fs::read(saved).unwrap());
    assert!(
        cli.status.success() && api.is_ok(),
        "CLI: {} API: {:?} at {root:?}",
        String::from_utf8_lossy(&cli.stderr),
        api.as_ref().err()
    );
    let api_dir = root.join("api");
    fs::create_dir_all(api_dir.join("out")).unwrap();
    fs::write(api_dir.join("out/plate_1.gcode"), api.unwrap()).unwrap();
    assert!(
        gcode(&root.join("ares/cwd")) == expected,
        "CLI G-code differs at {root:?}"
    );
    assert!(
        gcode(&api_dir) == expected,
        "API G-code differs at {root:?}"
    );
}

fn slice_repaired(input: &[u8]) -> Result<Vec<u8>, SliceError> {
    let context = SlicerContext::new(0).with_cli_load_placement(true);
    let mut project = CliPresetProject::admit(input.to_vec(), &context, "model.3mf")?;
    project.repair_volumes()?;
    slice_plate(project, context)
}

pub(super) fn slice_plate(
    mut project: CliPresetProject,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let plate = project.validate_plate_selection(1)?;
    let source = project.take_upward_source()?;
    let processed = project.slice_project(
        CliProjectSliceRequest {
            plate: Some(plate),
            overrides: &ConfigOverrides::default(),
            record_moves: false,
            orient: false,
            upward: CliUpwardMachine {
                source,
                input: UpwardMachineInput::FetchOriginal(None),
                report: &mut Vec::new(),
            },
            sliced_plate: &mut SlicedPlate::default(),
        },
        GenerationMetadata::default(),
        (None, None),
        context,
    )?;
    Ok(processed.gcode)
}
