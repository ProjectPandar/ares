use ares_core::ConfigOverrides;
use serde_json::json;

use super::support::*;

#[test]
fn bed_assets_matches_the_original_probe() {
    let Some(probe_bin) = crate::native_environment::binary("ARES_ORCA_BED_ASSETS_BIN") else {
        return;
    };
    let resources = crate::runner::repo_root()
        .join("OrcaSlicer/resources")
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
        let assets = ares_core::bed_assets(
            &base_catalog,
            name,
            &ConfigOverrides::default(),
            "Cool Plate",
        )
        .unwrap();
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
        let assets = ares_core::bed_assets(
            &base_catalog,
            &name,
            &ConfigOverrides::default(),
            "Cool Plate",
        )
        .unwrap();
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
        let assets = ares_core::bed_assets(
            &base_catalog,
            &name,
            &ConfigOverrides::default(),
            "Cool Plate",
        )
        .unwrap();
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
    let full_parts = compare_bed_parts(&probe, &base_catalog);
    println!(
        "bed-assets probe: system printers {system_equal}/{system_total}, model names {names_equal}/{}, model ids {ids_equal}/{}, users {full_users}/4, shapes {full_shapes}/3, bed parts {full_parts}/48",
        model_names.len(),
        model_ids.len()
    );
    assert_eq!(system_equal, system_total);
    assert_eq!(names_equal, model_names.len());
    assert_eq!(ids_equal, model_ids.len());
    assert_eq!(full_users, 4);
    assert_eq!(full_shapes, 3);
    assert_eq!(full_parts, 48);
    #[cfg(unix)]
    std::fs::remove_dir_all(&probe_resources).unwrap();
}
