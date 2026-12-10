use std::path::Path;

use serde_json::{Value, json};

use super::super::{FIRST, OrcaRunner, SETTINGS, fs, paired, root};
use super::{ENDER_3, TWO_PLATES};
use crate::case_support::export_3mf_sliced_rejection::rewrite_project;
pub(super) fn compare_larger_bed_refresh() {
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

pub(super) fn compare_other_refresh(label: &str, names: &[&str]) {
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

pub(super) fn compare_equal_bed_refresh(label: &str, arrange: &[&str], names: &[&str]) {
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

pub(super) fn compare_embedded_all(label: &str, flags: &[&str], names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-embedded-all-{label}-"));
    fs::write(root.join("project.3mf"), TWO_PLATES).unwrap();
    paired(&runner, &root, (label, "0"), flags, (0, names, None));
}

pub(super) fn compare_no_fit(label: &str, replacement: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-no-fit-{label}-"));
    let project = prism_project(true);
    fs::write(root.join("project.3mf"), &project).unwrap();
    let mut flags = vec![
        "--arrange".to_owned(),
        "1".to_owned(),
        "--allow-rotations=0".to_owned(),
    ];
    if replacement {
        let (settings, filament) =
            write_route_presets(&root, &project, ["0x0", "52x0", "52x92", "0x92"], false);
        flags.extend([
            "--load-settings".to_owned(),
            settings,
            "--load-filaments".to_owned(),
            filament,
        ]);
    }
    let flags = flags.iter().map(String::as_str).collect::<Vec<_>>();
    paired(&runner, &root, (label, "1"), &flags, (235, &[], None));
}

pub(super) fn compare(label: &str, narrow: bool, arrange: &str, rotations: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-rotations-{label}-"));
    fs::write(root.join("project.3mf"), prism_project(narrow)).unwrap();
    let flags = [["--arrange", arrange].as_slice(), rotations].concat();
    paired(&runner, &root, (label, "1"), &flags, (0, FIRST, None));
}

pub(super) fn compare_route(label: &str, selection: &str, route: &[&str], area: [&str; 4]) {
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

pub(super) fn prism_project(narrow: bool) -> Vec<u8> {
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

pub(super) fn write_route_presets(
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
