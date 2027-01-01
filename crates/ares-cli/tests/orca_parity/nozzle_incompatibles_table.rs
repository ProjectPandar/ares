use std::{fs, path::Path};

use ares_core::{NozzleVolumeType, plater::incompatible_filaments_by_nozzle};

#[test]
fn nozzle_incompatibles_table_matches_the_orca_resource() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../OrcaSlicer/resources/info/nozzle_incompatibles.json");
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut checked = 0;
    for (volume, diameters) in value["incompatible_nozzles"].as_object().unwrap() {
        let volume_type = match volume.as_str() {
            "Standard" => NozzleVolumeType::Standard,
            "High Flow" => NozzleVolumeType::HighFlow,
            other => panic!("unexpected nozzle volume type {other}"),
        };
        for (diameter, filaments) in diameters.as_object().unwrap() {
            let expected: Vec<String> = filaments
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap().to_owned())
                .collect();
            let actual: Vec<String> =
                incompatible_filaments_by_nozzle(diameter.parse::<f32>().unwrap(), volume_type)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
            assert_eq!(actual, expected, "{volume} {diameter}");
            checked += 1;
        }
    }
    assert!(checked > 0);
    assert!(incompatible_filaments_by_nozzle(0.5, NozzleVolumeType::Standard).is_empty());
}
