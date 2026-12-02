use crate::{
    OrcaRunner,
    presets::VendorProfiles,
    runner::{self, CaseInputs, native_api_cli::NativeCase},
};
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::{Cursor, Write},
    path::PathBuf,
};

const PRINTER: &str = "Bambu Lab A2L 0.4 nozzle";
const LIMIT_COMMAND: &str = "M201 N1 Y";
const MASS_OBSERVATION: &str =
    "; layer mass [curr_accumulated_mass] [previous_layer_mass] [curr_layer_mass]";

#[derive(Clone, Copy)]
enum Preset {
    Stock,
    LowerForce,
    ZeroDefaults,
}

pub(super) fn a2l_project(
    runner: &OrcaRunner,
    label: &str,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> Vec<u8> {
    let resources = PathBuf::from(
        std::env::var_os("ARES_PARITY_PROFILE_RESOURCES_DIR").expect("pinned profile resources"),
    )
    .join("profiles");
    let profiles = VendorProfiles::load(&resources, "BBL").unwrap();
    let selection = crate::select_printer(&profiles, "BBL", PRINTER).unwrap();
    let machine = profiles.machine(PRINTER).unwrap();
    let template: Value = serde_json::from_slice(
        &fs::read(
            resources.join("BBL/machine/Bambu Lab A2L 0.4 nozzle template layer_change_gcode.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let template = template["layer_change_gcode"].as_str().unwrap();
    assert!(template.contains("M201 N1 Y[curr_y_acceleration_limit]"));
    assert_eq!(machine["machine_max_force_Y"], "29");
    assert_eq!(machine["machine_bed_mass_Y"], "2700");
    assert_eq!(machine["machine_max_printed_mass"], "2000");
    let mut process = profiles.process(&selection.process).unwrap();
    let mut filaments = [profiles.filament(&selection.filaments[0]).unwrap()];
    crate::normalize_process_defaults(&machine, &mut process);
    crate::normalize_filament_defaults(&mut filaments);
    let inputs = CaseInputs {
        label,
        machine: &machine,
        process: &process,
        filaments: &filaments,
    };
    let exported = runner
        .export_case(
            &inputs,
            &crate::smoke_overrides(),
            &runner::repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    // Export from STL supplies the geometry and project metadata. The parity
    // preset loader resolves inheritance but not script includes, and preset
    // import materializes an inherited Y limit instead of the A2L leaf value.
    let mut settings = runner::application::settings(&exported.project).unwrap();
    for key in [
        "machine_max_acceleration_y",
        "machine_max_force_Y",
        "machine_bed_mass_Y",
        "machine_max_printed_mass",
    ] {
        settings.insert(key.into(), machine[key].clone());
    }
    settings.insert("layer_change_gcode".into(), json!(template));
    edit(&mut settings);
    let mut source = zip::ZipArchive::new(Cursor::new(exported.project)).unwrap();
    let mut target = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let member = source.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            target
                .start_file(member.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            target
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            target.raw_copy_file(member).unwrap();
        }
    }
    target.finish().unwrap().into_inner()
}

fn slice(label: &str, preset: Preset, observe: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = a2l_project(&runner, label, |settings| {
        if !matches!(preset, Preset::Stock) {
            let template = settings["layer_change_gcode"].as_str().unwrap();
            settings.insert(
                "layer_change_gcode".into(),
                json!(format!("{template}\n{MASS_OBSERVATION}")),
            );
        }
        match preset {
            Preset::Stock => {}
            Preset::LowerForce => {
                settings.insert("machine_max_force_Y".into(), json!("20"));
            }
            Preset::ZeroDefaults => {
                for key in [
                    "machine_max_force_Y",
                    "machine_bed_mass_Y",
                    "machine_max_printed_mass",
                ] {
                    settings.insert(key.into(), json!("0"));
                }
            }
        }
    });
    let native = NativeCase::slice(&runner, &project, &format!("{label}-"));
    observe(&native.native);
    native.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

fn limits(gcode: &str) -> Vec<f64> {
    let limits: Vec<_> = gcode
        .lines()
        .filter_map(|line| line.strip_prefix(LIMIT_COMMAND))
        .map(|value| value.parse().unwrap())
        .collect();
    assert!(limits.len() >= 3, "expected limits in multiple layers");
    limits
}

fn check_masses(gcode: &str) {
    let masses: Vec<[f64; 3]> = gcode
        .lines()
        .filter_map(|line| line.strip_prefix("; layer mass "))
        .map(|line| {
            line.split_whitespace()
                .map(|field| field.parse().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap()
        })
        .collect();
    assert_eq!(masses.len(), limits(gcode).len());
    assert_eq!(masses[0], [0.0; 3]);
    assert!(masses.windows(2).all(|pair| pair[0][0] < pair[1][0]));
    assert!(
        masses[1..]
            .iter()
            .all(|[_, previous, alias]| { *previous > 0.0 && previous == alias })
    );
}

#[test]
fn stock_a2l_emits_its_configured_y_limit_at_layer_changes() {
    slice("a2l-stock-y-limit", Preset::Stock, |gcode| {
        assert!(limits(gcode).iter().all(|limit| *limit == 8000.0));
    });
}

#[test]
fn layer_change_lowers_y_limit_as_the_print_gains_mass() {
    slice("a2l-load-limited-y", Preset::LowerForce, |gcode| {
        let limits = limits(gcode);
        assert_eq!(limits[0], 8000.0);
        assert!(limits.windows(2).all(|pair| pair[0] >= pair[1]));
        assert!(limits[1] < limits[0] && limits[limits.len() - 1] < limits[1]);
        check_masses(gcode);
    });
}

#[test]
fn zero_force_and_bed_mass_keep_the_limit_but_expose_layer_mass() {
    slice("a2l-zero-mass-limits", Preset::ZeroDefaults, |gcode| {
        assert!(limits(gcode).iter().all(|limit| *limit == 8000.0));
        check_masses(gcode);
    });
}
