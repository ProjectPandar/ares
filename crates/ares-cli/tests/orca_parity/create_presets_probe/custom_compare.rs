use serde_json::{Value, json};

#[test]
fn custom_filament_list_matches_upstream() {
    let Some(bin) = super::probe_bin() else {
        return;
    };
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let (base_catalog, _, _) = super::compare::load_catalog(&root);
    let art = crate::artifacts::root_from_env().unwrap();
    let data = tempfile::Builder::new()
        .prefix("custom-filaments-data-")
        .tempdir_in(art)
        .unwrap();
    std::os::unix::fs::symlink(&root, data.path().join("system")).unwrap();
    let user = [
        json!({"type":"filament","name":"Own PLA @Bambu Lab X1 Carbon 0.4 nozzle","from":"User","inherits":"","filament_id":"POWN1","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Own PLA @Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"Needs Base @Bambu Lab X1 Carbon 0.4 nozzle","from":"User","inherits":"","filament_id":"PBASE","base_id":"PBASE0","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Needs Base @Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"Generic PLA @Bambu Lab X1 Carbon 0.4 nozzle","from":"User","inherits":"","filament_id":"PGEN","filament_vendor":["Generic"],"filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Generic PLA @Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"No Id @Bambu Lab X1 Carbon 0.4 nozzle","from":"User","inherits":"","filament_id":"null","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["No Id @Bambu Lab X1 Carbon 0.4 nozzle"]}),
    ];
    let folder = data.path().join("user/default/filament");
    std::fs::create_dir_all(&folder).unwrap();
    for profile in &user {
        let name = profile["name"].as_str().unwrap();
        std::fs::write(
            folder.join(format!("{name}.json")),
            serde_json::to_vec(profile).unwrap(),
        )
        .unwrap();
        if name.starts_with("Needs Base") {
            std::fs::write(folder.join(format!("{name}.info")), "base_id = PBASE0\n").unwrap();
        }
    }
    let mut catalog: Value = serde_json::from_str(&base_catalog).unwrap();
    catalog["imports"] = json!([{"profiles": user}]);
    let actual =
        serde_json::to_value(ares_core::update_custom_filaments(&catalog.to_string()).unwrap())
            .unwrap();
    let probe = super::run_probe(
        &bin,
        &json!({"command":"custom-filaments","data_dir":data.path(),
        "resources_dir": crate::runner::repo_root().join("OrcaSlicer/resources"), "user_dir":"default"}),
    );
    let expected = &probe["data"];
    assert_eq!(actual, *expected, "probe: {probe}");
}
