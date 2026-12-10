use std::path::Path;

use super::{ALL, FIRST, OrcaRunner, SETTINGS, Value, fs, json, paired, root};
use crate::case_support::export_3mf_sliced_rejection::rewrite_project;

const ENDER_3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[test]
fn rotation_fits_a_long_prism_on_the_narrow_saved_plate() {
    compare("narrow-enabled", true, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_uses_the_last_true_flag_on_the_narrow_saved_plate() {
    compare(
        "narrow-last-on",
        true,
        "1",
        &["--allow-rotations=0", "--allow-rotations"],
    );
}

#[test]
fn rotation_changes_arrangement_on_a_fitting_saved_plate() {
    compare("fits-enabled", false, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_defaults_off_on_a_fitting_saved_plate() {
    compare("fits-default", false, "1", &[]);
}

#[test]
fn rotation_uses_the_last_off_flag_on_a_fitting_saved_plate() {
    compare(
        "fits-last-off",
        false,
        "1",
        &["--allow-rotations", "--allow-rotations=OFF"],
    );
}

#[test]
fn rotation_does_not_arrange_a_fixed_saved_plate() {
    compare("fits-fixed", false, "0", &["--allow-rotations"]);
}

#[test]
fn embedded_all_plate_arrange_forces_saved_plate_rebuild() {
    compare_embedded_all("embedded-arrange-on", &["--arrange", "1"], FIRST);
}

#[test]
fn embedded_all_plate_arrange_off_preserves_saved_plates() {
    compare_embedded_all("embedded-arrange-off", &["--arrange", "0"], ALL);
}

#[test]
fn embedded_all_plate_arrange_omitted_preserves_saved_plates() {
    compare_embedded_all("embedded-arrange-omitted", &[], ALL);
}

#[test]
fn rotation_forwards_through_replacement_presets() {
    compare_route(
        "replacement-selected",
        "1",
        &[
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
        ],
        ["0x0", "52x0", "52x92", "0x92"],
    );
}

#[test]
fn rotation_forwards_through_selected_refresh() {
    compare_route(
        "refresh-selected",
        "1",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json",
        ],
        ["0x0", "56x0", "56x96", "0x96"],
    );
}

#[test]
fn rotation_forwards_through_all_plate_refresh() {
    compare_route(
        "refresh-all",
        "0",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json",
        ],
        ["0x0", "56x0", "56x96", "0x96"],
    );
}

#[test]
fn equal_bed_refresh_forces_all_plate_arrangement() {
    compare_equal_bed_refresh("force", &["--arrange", "1"], FIRST);
}

#[test]
fn equal_bed_refresh_preserves_plates_when_disabled() {
    compare_equal_bed_refresh("disabled", &["--arrange", "0"], ALL);
}

#[test]
fn equal_bed_refresh_preserves_plates_by_default() {
    compare_equal_bed_refresh("omitted", &[], ALL);
}

#[test]
fn larger_bed_refresh_preserves_wipe_tower_vectors() {
    compare_larger_bed_refresh();
}

#[test]
fn other_refresh_height_change_forces_all_plate_arrangement() {
    compare_other_refresh("height", FIRST);
}

#[test]
fn other_refresh_origin_change_forces_all_plate_arrangement() {
    compare_other_refresh("origin", FIRST);
}

#[test]
fn other_refresh_exclusion_change_forces_all_plate_arrangement() {
    compare_other_refresh("exclusion", FIRST);
}

fn compare_larger_bed_refresh() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("saved-arrange-larger-bed-footer-");
    fs::write(root.join("project.3mf"), TWO_PLATES).unwrap();
    let (settings, filament) = write_route_presets(
        &root,
        TWO_PLATES,
        ["0x0", "250x0", "250x240", "0x240"],
        true,
    );
    let flags = [
        "--uptodate",
        "--uptodate-settings",
        &settings,
        "--uptodate-filaments",
        &filament,
        "--arrange",
        "1",
    ];
    paired(
        &runner,
        &root,
        ("larger-footer", "0"),
        &flags,
        (0, FIRST, None),
    );
}

fn compare_other_refresh(label: &str, names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-other-refresh-{label}-"));
    fs::write(root.join("project.3mf"), TWO_PLATES).unwrap();
    let (settings, filament) = write_route_presets(
        &root,
        TWO_PLATES,
        ["0x0", "220x0", "220x220", "0x220"],
        true,
    );
    let machine_path = root.join("machine.json");
    let mut machine: Value = serde_json::from_slice(&fs::read(&machine_path).unwrap()).unwrap();
    match label {
        "height" => machine["printable_height"] = json!("260"),
        "origin" => machine["printable_area"] = json!(["10x10", "230x10", "230x230", "10x230"]),
        "exclusion" => machine["bed_exclude_area"] = json!([]),
        _ => unreachable!(),
    }
    fs::write(machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let flags = [
        "--uptodate",
        "--uptodate-settings",
        &settings,
        "--uptodate-filaments",
        &filament,
        "--arrange",
        "1",
    ];
    paired(&runner, &root, (label, "0"), &flags, (0, names, None));
}

fn compare_equal_bed_refresh(label: &str, arrange: &[&str], names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-equal-bed-{label}-"));
    fs::write(root.join("project.3mf"), TWO_PLATES).unwrap();
    let (settings, filament) = write_route_presets(
        &root,
        TWO_PLATES,
        ["0x0", "220x0", "220x220", "0x220"],
        true,
    );
    let refresh = [
        "--uptodate",
        "--uptodate-settings",
        &settings,
        "--uptodate-filaments",
        &filament,
    ];
    let flags = [refresh.as_slice(), arrange].concat();
    paired(&runner, &root, (label, "0"), &flags, (0, names, None));
}

fn compare_embedded_all(label: &str, flags: &[&str], names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-embedded-all-{label}-"));
    fs::write(root.join("project.3mf"), TWO_PLATES).unwrap();
    paired(&runner, &root, (label, "0"), flags, (0, names, None));
}

fn compare(label: &str, narrow: bool, arrange: &str, rotations: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-rotations-{label}-"));
    fs::write(root.join("project.3mf"), prism_project(narrow)).unwrap();
    let flags = [["--arrange", arrange].as_slice(), rotations].concat();
    paired(&runner, &root, (label, "1"), &flags, (0, FIRST, None));
}

fn compare_route(label: &str, selection: &str, route: &[&str], area: [&str; 4]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-rotation-route-{label}-"));
    let project = prism_project(true);
    fs::write(root.join("project.3mf"), &project).unwrap();
    let (settings, filament) =
        write_route_presets(&root, &project, area, route.contains(&"--uptodate"));
    let flags = ["--arrange", "1", "--allow-rotations"]
        .into_iter()
        .chain(route.iter().map(|&flag| match flag {
            "machine.json;process.json" => settings.as_str(),
            "filament.json" => filament.as_str(),
            _ => flag,
        }))
        .collect::<Vec<_>>();
    paired(&runner, &root, (label, selection), &flags, (0, FIRST, None));
}

fn prism_project(narrow: bool) -> Vec<u8> {
    let half_width = if narrow { 34 } else { 13 };
    rewrite_project(ENDER_3, |name, text| match name {
        "3D/Objects/cube10.stl_1.model" => [("x", half_width), ("y", 4), ("z", 1)]
            .into_iter()
            .fold(text.to_owned(), |mesh, (axis, half)| {
                mesh.replace(&format!("{axis}=\"5\""), &format!("{axis}=\"{half}\""))
                    .replace(&format!("{axis}=\"-5\""), &format!("{axis}=\"-{half}\""))
            }),
        "3D/3dmodel.model" => {
            let center = if narrow { "26 46 1" } else { "110 110 1" };
            text.replace("110 110 5\"", &format!("{center}\""))
        }
        SETTINGS if narrow => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["printable_area"] = json!(["0x0", "52x0", "52x92", "0x92"]);
            settings["printer_structure"] = json!("corexy");
            settings.to_string()
        }
        _ => text.to_owned(),
    })
}

fn write_route_presets(
    root: &Path,
    project: &[u8],
    area: [&str; 4],
    refresh: bool,
) -> (String, String) {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let settings: Value = serde_json::from_reader(archive.by_name(SETTINGS).unwrap()).unwrap();
    let mut machine = json!({
        "type": "machine", "name": settings["printer_settings_id"],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "printable_area": area, "printer_structure": settings["printer_structure"],
        "default_bed_type": "", "default_nozzle_volume_type": ["Standard"],
        "extruder_variant_list": ["Direct Drive Standard"], "bbl_use_printhost": "0",
        "flashforge_serial_number": "", "group_algo_with_time": "0", "pellet_modded_printer": "0",
        "printer_agent": "", "printer_plugin_config_overrides": "",
        "printhost_authorization_type": "key", "printhost_ssl_ignore_revoke": "0",
        "thumbnails_format": "PNG"
    });
    for key in [
        "printable_height",
        "printer_model",
        "printer_variant",
        "printer_extruder_id",
        "printer_extruder_variant",
        "machine_start_gcode",
        "machine_end_gcode",
        "machine_pause_gcode",
        "before_layer_change_gcode",
        "layer_change_gcode",
        "default_filament_profile",
    ] {
        if let Some(value) = settings.get(key) {
            machine[key] = value.clone();
        }
    }
    if refresh {
        machine["host_type"] = json!("octoprint");
        machine["change_filament_gcode"] = settings["change_filament_gcode"].clone();
    }
    let process = json!({
        "type": "process", "name": settings["print_settings_id"],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "print_extruder_id": settings["print_extruder_id"],
        "print_extruder_variant": settings["print_extruder_variant"],
        "ironing_expansion": "0", "plugins": "",
        "compatible_printers": settings["print_compatible_printers"]
    });
    let filament = json!({
        "type": "filament", "name": settings["filament_settings_id"][0],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "filament_id": settings["filament_ids"][0],
        "filament_extruder_variant": settings["filament_extruder_variant"],
        "filament_start_gcode": settings["filament_start_gcode"],
        "filament_end_gcode": settings["filament_end_gcode"]
    });
    for (name, value) in [
        ("machine", machine),
        ("process", process),
        ("filament", filament),
    ] {
        fs::write(
            root.join(format!("{name}.json")),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
    }
    (
        format!(
            "{};{}",
            root.join("machine.json").display(),
            root.join("process.json").display(),
        ),
        root.join("filament.json")
            .into_os_string()
            .into_string()
            .unwrap(),
    )
}
