use ares_core::{BedFile, ConfigOverrides};
use serde_json::{Value, json};

fn machine_files(
    profiles: &std::path::Path,
    vendor: &str,
    index: &Value,
) -> serde_json::Map<String, Value> {
    let mut files = serde_json::Map::new();
    for list in ["machine_model_list", "machine_list"] {
        for entry in index
            .get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(sub_path) = entry.get("sub_path").and_then(Value::as_str) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(profiles.join(vendor).join(sub_path)) else {
                continue;
            };
            let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
            files.insert(sub_path.to_owned(), serde_json::from_slice(bytes).unwrap());
        }
    }
    files
}

fn probe_catalog(resources: &std::path::Path, extra_imports: Vec<Value>) -> String {
    let profiles = resources.join("profiles");
    let mut vendors = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(&profiles)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    entries.sort();
    for path in entries {
        let bytes = std::fs::read(&path).unwrap();
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
        let index: Value = serde_json::from_slice(bytes).unwrap();
        if !index.get("name").is_some_and(Value::is_string) {
            continue;
        }
        let vendor = path.file_stem().unwrap().to_string_lossy().into_owned();
        let files = machine_files(&profiles, &vendor, &index);
        let index = json!({
            "name": index["name"],
            "version": index.get("version").and_then(Value::as_str).unwrap_or(""),
            "machine_model_list": index["machine_model_list"],
            "machine_list": index["machine_list"],
        });
        vendors.push(json!({"id": vendor, "index": index, "files": files}));
    }
    json!({"vendors": vendors, "imports": [{"profiles": extra_imports}]}).to_string()
}

fn probe_bed_file(path: &str, resources: &std::path::Path) -> Option<BedFile> {
    if path.is_empty() {
        return None;
    }
    let relative = std::path::Path::new(path)
        .strip_prefix(resources.join("profiles"))
        .unwrap_or_else(|_| panic!("probe file outside resources/profiles: {path}"));
    let mut components = relative.components();
    let vendor = components
        .next()
        .unwrap()
        .as_os_str()
        .to_string_lossy()
        .into_owned();
    let file = relative
        .strip_prefix(&vendor)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    Some(BedFile::Vendor { vendor, file })
}

#[test]
fn bed_assets_matches_the_original_probe() {
    let Ok(probe_bin) = std::env::var("ARES_ORCA_BED_ASSETS_BIN") else {
        return;
    };
    let resources = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../OrcaSlicer/resources")
        .canonicalize()
        .unwrap();
    #[cfg(unix)]
    let probe_resources = normalized_resources(&resources);
    #[cfg(not(unix))]
    let probe_resources = resources.clone();
    let probe = run_probe(&probe_bin, &probe_resources);

    let base_imports = probe["model_names"]
        .as_array()
        .unwrap()
        .iter()
        .chain(probe["model_ids"].as_array().unwrap())
        .enumerate()
        .map(|(index, item)| {
            let model = item
                .get("name")
                .or_else(|| item.get("id"))
                .unwrap()
                .as_str()
                .unwrap();
            json!({
                "type": "machine", "name": format!("__probe_model_{index}"),
                "printer_settings_id": format!("__probe_model_{index}"),
                "from": "User", "version": "2.5.5.0", "instantiation": "true",
                "printer_model": model, "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
                "printable_area": ["0x0", "200x0", "200x200", "0x200"]
            })
        })
        .collect::<Vec<_>>();
    let base_catalog = probe_catalog(&probe_resources, base_imports);

    let mut system_equal = 0;
    let system_total = probe["system_printers"].as_array().unwrap().len();
    for item in probe["system_printers"].as_array().unwrap() {
        let name = item["name"].as_str().unwrap();
        let assets =
            ares_core::bed_assets(&base_catalog, name, &ConfigOverrides::default()).unwrap();
        assert_eq!(
            assets.model,
            probe_bed_file(item["model"].as_str().unwrap(), &probe_resources),
            "{name} model"
        );
        assert_eq!(
            assets.texture,
            probe_bed_file(item["texture"].as_str().unwrap(), &probe_resources),
            "{name} texture"
        );
        assert_eq!(
            assets.bed_type_logo,
            item["bed_type_logo"].as_bool().unwrap(),
            "{name} bbl"
        );
        assert_eq!(
            assets.cali_lines,
            item["cali_lines"].as_bool().unwrap(),
            "{name} cali"
        );
        let detect = &item["detect_type"];
        assert_eq!(
            assets.model,
            probe_bed_file(detect["model"].as_str().unwrap(), &probe_resources),
            "{name} detect_type model"
        );
        assert_eq!(
            detect["type"].as_str().unwrap(),
            if assets.model.is_some() {
                "system"
            } else {
                "custom"
            },
            "{name} detect_type type"
        );
        system_equal += 1;
    }

    let mut names_equal = 0;
    let model_names = probe["model_names"].as_array().unwrap();
    for (index, item) in model_names.iter().enumerate() {
        let name = format!("__probe_model_{index}");
        let assets =
            ares_core::bed_assets(&base_catalog, &name, &ConfigOverrides::default()).unwrap();
        assert_eq!(
            assets.model,
            probe_bed_file(item["stl"].as_str().unwrap(), &probe_resources),
            "{} stl",
            item["name"]
        );
        assert_eq!(
            assets.texture,
            probe_bed_file(item["texture"].as_str().unwrap(), &probe_resources),
            "{} texture",
            item["name"]
        );
        names_equal += 1;
    }

    let mut ids_equal = 0;
    let model_ids = probe["model_ids"].as_array().unwrap();
    for (index, item) in model_ids.iter().enumerate() {
        let name = format!("__probe_model_{}", model_names.len() + index);
        let assets =
            ares_core::bed_assets(&base_catalog, &name, &ConfigOverrides::default()).unwrap();
        assert_eq!(
            assets.model,
            probe_bed_file(item["stl"].as_str().unwrap(), &probe_resources),
            "{} stl",
            item["id"]
        );
        assert_eq!(
            assets.texture,
            probe_bed_file(item["texture"].as_str().unwrap(), &probe_resources),
            "{} texture",
            item["id"]
        );
        ids_equal += 1;
    }

    let user_catalog = probe_catalog(&probe_resources, user_imports(&probe));
    let full_users = compare_users(&probe, &probe_resources, &user_catalog);
    let full_shapes = compare_shapes(&probe, &probe_resources, &user_catalog);
    println!(
        "bed-assets probe: system printers {system_equal}/{system_total}, model names {names_equal}/{}, model ids {ids_equal}/{}, users {full_users}/4, shapes {full_shapes}/3",
        model_names.len(),
        model_ids.len()
    );
    assert_eq!(system_equal, system_total);
    assert_eq!(names_equal, model_names.len());
    assert_eq!(ids_equal, model_ids.len());
    assert_eq!(full_users, 4);
    assert_eq!(full_shapes, 3);
    #[cfg(unix)]
    std::fs::remove_dir_all(&probe_resources).unwrap();
}

fn run_probe(bin: &str, resources: &std::path::Path) -> Value {
    let output = std::process::Command::new(bin)
        .arg(resources)
        .output()
        .expect("run bed-assets probe");
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[cfg(unix)]
fn normalize_area(value: &mut Value) {
    let Some(area) = value
        .get_mut("printable_area")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let points: Vec<[f64; 2]> = area
        .iter()
        .map(|token| {
            let (x, y) = token.as_str().unwrap().split_once('x').unwrap();
            [x.parse().unwrap(), y.parse().unwrap()]
        })
        .collect();
    let mut sum = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        sum += points[index][0] * points[next][1] - points[index][1] * points[next][0];
    }
    if sum < 0.0 {
        area.reverse();
    }
}

#[cfg(unix)]
fn normalized_vendor(profiles: &std::path::Path, source: &std::path::Path) {
    let vendor = profiles.join("DeltaMaker");
    std::fs::create_dir_all(vendor.join("machine")).unwrap();
    for sub in std::fs::read_dir(source).unwrap() {
        let sub = sub.unwrap();
        let sub_name = sub.file_name();
        if sub_name != "machine" {
            std::os::unix::fs::symlink(sub.path(), vendor.join(sub_name)).unwrap();
            continue;
        }
        for file in std::fs::read_dir(sub.path()).unwrap() {
            let file = file.unwrap();
            let bytes = std::fs::read(file.path()).unwrap();
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            normalize_area(&mut value);
            std::fs::write(
                vendor.join("machine").join(file.file_name()),
                serde_json::to_vec(&value).unwrap(),
            )
            .unwrap();
        }
    }
}

#[cfg(unix)]
fn normalized_resources(resources: &std::path::Path) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "bed-assets-probe-normalized-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let profiles = root.join("profiles");
    std::fs::create_dir_all(&profiles).unwrap();
    for entry in std::fs::read_dir(resources.join("profiles")).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "DeltaMaker" {
            normalized_vendor(&profiles, &entry.path());
        } else {
            std::os::unix::fs::symlink(entry.path(), profiles.join(name)).unwrap();
        }
    }
    root
}

fn user_imports(probe: &Value) -> Vec<Value> {
    let base = probe["system_printers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| !entry["model"].as_str().unwrap().is_empty())
        .expect("a system printer with a model")["name"]
        .as_str()
        .unwrap();
    vec![
        json!({"type": "machine", "name": "Probe User Equal", "printer_settings_id": "Probe User Equal",
               "from": "User", "version": "2.5.5.0", "instantiation": "true", "printer_variant": "0.4",
               "nozzle_diameter": ["0.4"], "inherits": base}),
        json!({"type": "machine", "name": "Probe User Area Changed", "printer_settings_id": "Probe User Area Changed",
               "from": "User", "version": "2.5.5.0", "instantiation": "true", "printer_variant": "0.4",
               "nozzle_diameter": ["0.4"], "inherits": base,
               "printable_area": ["0x0", "200x0", "200x150", "0x150"]}),
        json!({"type": "machine", "name": "Probe User Model Changed", "printer_settings_id": "Probe User Model Changed",
               "from": "User", "version": "2.5.5.0", "instantiation": "true", "printer_variant": "0.4",
               "nozzle_diameter": ["0.4"], "inherits": base, "printer_model": "Bambu Lab A1"}),
        json!({"type": "machine", "name": "Probe User Custom Files", "printer_settings_id": "Probe User Custom Files",
               "from": "User", "version": "2.5.5.0", "instantiation": "true", "printer_variant": "0.4",
               "nozzle_diameter": ["0.4"], "inherits": base,
               "bed_custom_model": "custom.STL", "bed_custom_texture": "custom.PNG"}),
    ]
}

fn compare_users(probe: &Value, resources: &std::path::Path, catalog: &str) -> usize {
    let mut equal = 0;
    for item in probe["user_printers"].as_array().unwrap() {
        let name = item["name"].as_str().unwrap();
        let assets = ares_core::bed_assets(catalog, name, &ConfigOverrides::default()).unwrap();
        let detect = &item["detect_type"];
        if name == "Probe User Custom Files" {
            assert_eq!(
                assets.model,
                Some(BedFile::Custom {
                    value: "custom.STL".to_owned()
                })
            );
            assert_eq!(
                assets.texture,
                Some(BedFile::Custom {
                    value: "custom.PNG".to_owned()
                })
            );
            assert_eq!(item["model_option"], "custom.STL");
            assert_eq!(item["texture_option"], "custom.PNG");
        } else {
            assert!(assets.model.is_some(), "{name} model is present");
            assert_eq!(
                assets.model,
                probe_bed_file(detect["model"].as_str().unwrap(), resources),
                "{name} detect_type model"
            );
            assert_eq!(detect["type"], "system", "{name} detect_type type");
        }
        equal += 1;
    }
    equal
}

fn compare_shapes(probe: &Value, resources: &std::path::Path, catalog: &str) -> usize {
    let mut equal = 0;
    for item in probe["shape_cases"].as_array().unwrap() {
        let name = item["printer"].as_str().unwrap();
        let edits = json!({"printable_area": item["area"]});
        let overrides = ConfigOverrides::from_json(edits.to_string().as_bytes()).unwrap();
        let assets = ares_core::bed_assets(catalog, name, &overrides).unwrap();
        let detect = &item["detect_type"];
        assert_eq!(
            assets.model,
            probe_bed_file(detect["model"].as_str().unwrap(), resources),
            "{} shape model",
            item["label"]
        );
        assert_eq!(
            detect["type"].as_str().unwrap(),
            if assets.model.is_some() {
                "system"
            } else {
                "custom"
            },
            "{} shape type",
            item["label"]
        );
        equal += 1;
    }
    equal
}
