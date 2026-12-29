use super::common::*;
use serde_json::json;
#[test]
fn filament_device_values_and_user_presets_survive_reopening_projects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, user_presets, names, values, counts) in [
        (
            "one-system",
            false,
            vec![PLA_BASIC.to_owned()],
            json!(["40"]),
            None,
        ),
        (
            "one-user",
            true,
            vec!["Plain PLA".to_owned()],
            json!(["40"]),
            Some(json!(["filament_dev_ams_drying_temperature:1"])),
        ),
        (
            "two-user-saved",
            true,
            vec!["Plain PLA".to_owned(), "Custom PLA".to_owned()],
            json!(["40", "45", "50", "55", "60"]),
            Some(json!(["filament_dev_ams_drying_temperature:1,4"])),
        ),
        (
            "two-user-guessed",
            true,
            vec!["Plain PLA".to_owned(), "Custom PLA".to_owned()],
            json!(["40", "45", "50", "55", "60"]),
            None,
        ),
        (
            "two-system-missing-parent",
            true,
            vec![PLA_BASIC.to_owned(), "Missing Parent".to_owned()],
            json!(["40", "45", "50"]),
            None,
        ),
    ] {
        let case = Case::new(label, &["BBL", "OrcaFilamentLibrary"]);
        if user_presets {
            case.write_user(
                "filament/Plain PLA.json",
                json!({
                    "type": "filament",
                    "inherits": PLA_BASIC,
                    "filament_settings_id": ["Plain PLA"],
                    "filament_id": "P00001",
                    "filament_dev_ams_drying_temperature": ["40"],
                    "filament_dev_ams_drying_time": ["6"]
                }),
            );
            case.write_user(
                "filament/Custom PLA.json",
                json!({
                    "type": "filament",
                    "inherits": PLA_BASIC,
                    "filament_settings_id": ["Custom PLA"],
                    "filament_id": "P00002",
                    "filament_dev_ams_drying_temperature": ["45", "50", "55", "60"],
                    "filament_dev_ams_drying_time": ["6", "8", "10", "12"]
                }),
            );
            case.write_user(
                "filament/Missing Parent.json",
                json!({
                    "type": "filament",
                    "inherits": "No Such Filament Parent",
                    "filament_settings_id": ["Missing Parent"],
                    "filament_id": "P00003"
                }),
            );
        }
        let fixture = if names.len() == 1 { X1C } else { X1C_TWO };
        let input = patch_project_settings(&repo_root().join(fixture), |settings| {
            settings["filament_settings_id"] = json!(names);
            let colours = ["#FF0000", "#00FF00"];
            settings["filament_colour"] = json!(colours[..names.len()].to_vec());
            settings["filament_ids"] = json!(
                names
                    .iter()
                    .map(|_| "P00001".to_owned())
                    .collect::<Vec<_>>()
            );
            settings["filament_dev_ams_drying_temperature"] = values.clone();
            settings["filament_dev_ams_drying_time"] = json!(["6", "6", "8", "10", "12"]);
            if let Some(counts) = &counts {
                settings["filament_dev_value_count"] = counts.clone();
            } else {
                settings
                    .as_object_mut()
                    .unwrap()
                    .remove("filament_dev_value_count");
            }
        });
        fs::write(case.root.join("input.3mf"), &input).unwrap();
        let argv = vec![
            arg("--datadir"),
            case.data.clone().into(),
            arg("--slice"),
            arg("0"),
            arg("--export-3mf"),
            arg("out.3mf"),
            arg("--outputdir"),
            arg("out"),
            case.root.join("input.3mf").into(),
        ];
        let success = case.run_both(&runner, &argv);
        assert!(success, "{:?}: {label}", case.root);
        let native = read_project_settings(&case.root.join("native/cwd/out/out.3mf"));
        let ares = read_project_settings(&case.root.join("ares/cwd/out/out.3mf"));
        for key in [
            "filament_settings_id",
            "filament_dev_ams_drying_temperature",
            "filament_dev_ams_drying_time",
            "filament_dev_value_count",
        ] {
            assert_eq!(
                ares.get(key),
                native.get(key),
                "{label}: {key}; {:?}",
                case.root
            );
        }
    }
}
