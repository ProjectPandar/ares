//! Default printer/process/filament selection for installed printers against the
//! v2.5.5 preset-select window probe (`PresetBundle.cpp:8384-8390, 9136-9200`).

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

use ares_core::{
    ConfigOverrides, InstalledPrinters, OptionValueKind, PlaterSession, PresetCatalogHandle,
    ProfileKind, VendorManifest,
};
use serde_json::{Value, json};

const CASES: [(&str, &str); 6] = [
    ("Artillery", "Artillery M1 Pro 0.2 nozzle"),
    ("Ratrig", "RatRig V-Core 4 300 0.4 nozzle"),
    ("Prusa", "Prusa CORE One L 0.8 nozzle"),
    ("Anycubic", "Anycubic Kobra 3 Max 0.4 nozzle"),
    ("BBL", "Bambu Lab P1S 0.4 nozzle"),
    ("Pragostroj", "KINARB 2HB 0.5 nozzle"),
];

#[test]
fn installed_printer_default_names_match_preset_select_probe() {
    compare_cases(&CASES, "catalog-default-selection");
}

#[test]
fn default_filament_fallback_matches_probe() {
    compare_cases(
        &[
            ("Flashforge", "Flashforge Creator 5 0.25 nozzle"),
            ("Prusa", "Prusa CORE One L HF 0.8 nozzle"),
        ],
        "catalog-default-fallback",
    );
}

#[test]
fn comma_separated_nozzle_diameter_matches_probe() {
    compare_cases(
        &[("Creality", "Creality Sermoon D3 Pro 0.4 nozzle")],
        "catalog-default-comma-nozzle",
    );
}

fn compare_cases(cases: &[(&str, &str)], work_name: &str) {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_PRESET_SELECT_BIN") else {
        return;
    };
    let repo = crate::runner::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let resources = repo.join("OrcaSlicer/resources");
    let work =
        PathBuf::from(crate::native_environment::value("ARES_PARITY_ARTIFACT_ROOT").unwrap())
            .join(work_name);
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();

    let cube = fs::read(repo.join("tests/parity/cube10.stl")).unwrap();
    let base = PlaterSession::load_model_file(&cube, "cube10.stl")
        .unwrap()
        .save_project(&ConfigOverrides::default())
        .unwrap();
    fs::write(work.join("base.3mf"), &base).unwrap();
    let (version, options) = probe_base(&base);

    let vendors = vendor_names(&profiles);
    let mut catalog = PresetCatalogHandle::new();
    for name in &vendors {
        let bytes = fs::read(profiles.join(format!("{name}.json"))).unwrap();
        let Some(manifest) = VendorManifest::parse_optional(name, &bytes).unwrap() else {
            continue;
        };
        let root = profiles.join(name);
        catalog.add_lazy_vendor_manifest(manifest, move |sub| {
            fs::read(root.join(sub)).map_err(|error| error.to_string())
        });
    }
    let data_dir = work.join("data/system");
    fs::create_dir_all(&data_dir).unwrap();
    for name in &vendors {
        std::os::unix::fs::symlink(
            profiles.join(format!("{name}.json")),
            data_dir.join(format!("{name}.json")),
        )
        .unwrap();
        std::os::unix::fs::symlink(profiles.join(name), data_dir.join(name)).unwrap();
    }

    for (vendor, machine) in cases {
        let machine_values = serde_json::to_value(
            catalog
                .preset_values(
                    ProfileKind::Machine,
                    &[(*machine).to_owned()],
                    &["printer_model", "printer_variant"],
                )
                .unwrap(),
        )
        .unwrap()[0]
            .clone();
        let printer_model = machine_values["printer_model"].as_str().unwrap();
        let printer_variant = machine_values["printer_variant"].as_str().unwrap();
        let mut installed = InstalledPrinters::new();
        installed
            .entry((*vendor).to_owned())
            .or_default()
            .entry(printer_model.to_owned())
            .or_default()
            .insert(printer_variant.to_owned());
        catalog.set_installed_printers(installed);
        let installed_filaments = catalog.installed_filaments(&[]).unwrap();
        let process = catalog.compatible_print(machine, Some("")).unwrap();
        let filaments = catalog
            .select_compatible_filaments(
                (machine, process.as_deref()),
                &[String::new()],
                &installed_filaments,
            )
            .unwrap();
        let ares = (
            (*machine).to_owned(),
            process.unwrap_or_default(),
            filaments,
        );

        let native = run_probe(
            &probe,
            &work,
            &resources,
            (vendor, printer_model, printer_variant, machine),
            (&version, &options),
        );
        assert_eq!(
            (
                native["printer"]["edited"]["name"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                native["process"]["edited"]["name"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                native["filament_presets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|value| value.as_str().unwrap().to_owned())
                    .collect::<Vec<_>>(),
            ),
            ares,
            "{vendor} {machine}; installed {installed_filaments:?}"
        );
    }
}

fn run_probe(
    probe: &Path,
    work: &Path,
    resources: &Path,
    (vendor, model, variant, machine): (&str, &str, &str, &str),
    (version, options): (&str, &Value),
) -> Value {
    let dir = work.join(machine.replace(' ', "_"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data/system")).unwrap();
    std::os::unix::fs::symlink(work.join("base.3mf"), dir.join("base.3mf")).unwrap();
    for entry in fs::read_dir(work.join("data/system")).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        std::os::unix::fs::symlink(entry.path(), dir.join("data/system").join(name)).unwrap();
    }
    let mut wizard = serde_json::Map::new();
    wizard.insert(vendor.to_owned(), json!({(model): [variant]}));
    let request = json!({
        "data_directory": dir.join("data"),
        "printer_tab": true,
        "resources_directory": resources,
        "projects": [{
            "filename": "base.3mf",
            "version": version,
            "options": options,
            "wizard": wizard,
            "select": {"printer": machine},
        }],
        "output": dir.join("native.json"),
    });
    let request_path = dir.join("request.json");
    fs::write(&request_path, request.to_string()).unwrap();
    let output = Command::new(probe)
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .env("ARES_PRESET_SELECT_REQUEST", &request_path)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("LD_LIBRARY_PATH")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let native: Value =
        serde_json::from_slice(&fs::read(dir.join("native.json")).unwrap()).unwrap();
    native["projects"][0]["result"].clone()
}

fn probe_base(bytes: &[u8]) -> (String, Value) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut config = String::new();
    zip.by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_string(&mut config)
        .unwrap();
    let config: Value = serde_json::from_str(config.trim_start_matches('\u{feff}')).unwrap();
    let options = config
        .as_object()
        .unwrap()
        .iter()
        .filter_map(|(key, value)| {
            ares_core::option_definition(key).map(|_| (key.clone(), wire(key, value)))
        })
        .collect::<serde_json::Map<_, _>>();
    let mut model = String::new();
    zip.by_name("3D/3dmodel.model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    let tag = "<metadata name=\"OrcaSlicer\">";
    let start = model.find(tag).unwrap() + tag.len();
    let version = model[start..].split('<').next().unwrap().to_owned();
    (version, Value::Object(options))
}

fn wire(key: &str, value: &Value) -> Value {
    let scalar = |value: &Value| match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        Value::Bool(value) => if *value { "1" } else { "0" }.to_owned(),
        _ => unreachable!(),
    };
    Value::String(match value {
        Value::String(value) => value.clone(),
        Value::Array(values) => {
            match ares_core::option_definition(key).map(|definition| definition.kind) {
                Some(OptionValueKind::Strings) => values
                    .iter()
                    .map(|value| serde_json::to_string(value).unwrap())
                    .collect::<Vec<_>>()
                    .join(";"),
                Some(OptionValueKind::PointsGroups) => {
                    values.iter().map(scalar).collect::<Vec<_>>().join("#")
                }
                _ => values.iter().map(scalar).collect::<Vec<_>>().join(","),
            }
        }
        value => scalar(value),
    })
}

fn vendor_names(profiles: &Path) -> Vec<String> {
    let mut vendors = Vec::new();
    for entry in fs::read_dir(profiles).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
            continue;
        };
        let bytes = fs::read(&path).unwrap();
        if VendorManifest::parse_optional(name, &bytes)
            .unwrap()
            .is_some()
        {
            vendors.push(name.to_owned());
        }
    }
    vendors.sort_by_key(|name| name != "OrcaFilamentLibrary");
    vendors
}
