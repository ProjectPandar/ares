use std::fs;

use super::vendor_preset_fixture::{FILAMENT, compare_process, read_json, write_json};

#[test]
fn lowercase_metadata_matches_native() {
    compare("lowercase", None);
}

#[test]
fn mixed_filament_id_matches_native() {
    compare("mixed-filament-id", Some(("filament_id", "FiLaMeNt_Id")));
}

#[test]
fn colliding_filament_ids_match_native() {
    compare("colliding-filament-id", None);
}

#[test]
fn mixed_type_matches_native() {
    compare("mixed-type", Some(("type", "TyPe")));
}

#[test]
fn mixed_setting_id_matches_native() {
    compare("mixed-setting-id", Some(("setting_id", "SeTtInG_Id")));
}

#[test]
fn mixed_renamed_from_matches_native() {
    compare("mixed-renamed-from", Some(("renamed_from", "ReNaMeD_FrOm")));
}

fn compare(label: &str, spelling: Option<(&str, &str)>) {
    compare_process(
        &format!("inherited-metadata-{label}"),
        "0.21",
        |vendor, process| {
            process.insert("layer_height".into(), "0.21".into());
            let path = vendor.join(FILAMENT);
            let mut preset = read_json(&path);
            assert_eq!(preset["inherits"], "fdm_filament_pla");
            assert_eq!(preset["filament_id"], "OFDSrzZ8");
            if let Some((canonical, mixed)) = spelling {
                let value = preset.as_object_mut().unwrap().remove(canonical).unwrap();
                preset[mixed] = value;
                write_json(&path, &preset);
            } else if label == "colliding-filament-id" {
                let id = preset["filament_id"].take();
                preset["filament_id"] = "CASE_ALIAS_2".into();
                let json = serde_json::to_string_pretty(&preset).unwrap();
                // Place the winning parsed spelling after the lowercase spelling on disk.
                let fields = json.strip_suffix('}').unwrap().trim_end();
                fs::write(path, format!("{fields},\n  \"FiLaMeNt_Id\": {id}\n}}\n")).unwrap();
            }
            Vec::new()
        },
    );
}
