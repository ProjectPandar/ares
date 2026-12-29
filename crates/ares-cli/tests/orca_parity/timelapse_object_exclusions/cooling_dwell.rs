use super::{SNAPSHOT, compare_project, rewrite_project};

fn with_dwell(suffix: &str) -> Vec<u8> {
    rewrite_project(SNAPSHOT, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        let template = settings["time_lapse_gcode"].as_str().unwrap();
        settings["time_lapse_gcode"] = format!("{template}\n{suffix}").into();
        serde_json::to_string(&settings).unwrap()
    })
}

#[test]
fn cooling_g4_dwell_variants_match_native() {
    for (index, dwell) in [
        "G4 P100",
        "G4 S0.5",
        "G4 S+0.5",
        "G4 S0x1p-1",
        "G4 P100 S",
        "G4 S++5",
    ]
    .into_iter()
    .enumerate()
    {
        compare_project(
            &with_dwell(dwell),
            &format!("timelapse-g4-{index}-"),
            |_| {},
        );
    }
}
