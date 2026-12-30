use ares_wasm::all_plates_stats;

#[test]
fn all_plates_stats_aggregates_volumes_units_and_totals() {
    let input = serde_json::json!([
        {
            "modelVolumes": [1000.0, 0.0],
            "supportVolumes": [0.0, 0.0],
            "flushedVolumes": [10.0, 0.0],
            "towerVolumes": [0.0, 0.0],
            "diameters": [1.75, 1.75],
            "densities": [1.24, 1.24],
            "colors": [[255, 48, 48], [48, 48, 255]],
            "extruders": [0],
            "time": 40.0,
            "cost": 1.5
        },
        {
            "modelVolumes": [0.0, 2000.0],
            "supportVolumes": [0.0, 50.0],
            "flushedVolumes": [0.0, 20.0],
            "towerVolumes": [0.0, 30.0],
            "diameters": [1.75, 1.75],
            "densities": [1.24, 1.24],
            "colors": [[255, 48, 48], [48, 48, 255]],
            "extruders": [1],
            "time": 40.0,
            "cost": 2.25
        }
    ]);
    let stats: serde_json::Value =
        serde_json::from_str(&all_plates_stats(&input.to_string(), false).unwrap()).unwrap();
    assert_eq!(
        stats["columns"],
        serde_json::json!(["Filament", "Model", "Support", "Flushed", "Tower", "Total"])
    );
    assert_eq!(stats["rows"].as_array().unwrap().len(), 2);
    assert_eq!(
        stats["rows"][0],
        serde_json::json!({
            "extruderId": 0,
            "color": [255, 48, 48],
            "cells": ["1", "0.42 m\n1.24g", "0.00 m\n0.00g", "0.00 m\n0.01g", "0.00 m\n0.00g", "0.42 m\n1.25g"]
        })
    );
    assert_eq!(
        stats["rows"][1],
        serde_json::json!({
            "extruderId": 1,
            "color": [48, 48, 255],
            "cells": ["2", "0.83 m\n2.48g", "0.02 m\n0.06g", "0.01 m\n0.02g", "0.01 m\n0.04g", "0.87 m\n2.60g"]
        })
    );
    assert_eq!(stats["totalTime"], "1m20s");
    assert_eq!(stats["totalCost"], "3.75");

    let model_only = serde_json::json!([{
        "modelVolumes": [1000.0],
        "supportVolumes": [0.0],
        "flushedVolumes": [0.0],
        "towerVolumes": [0.0],
        "diameters": [1.75],
        "densities": [1.24],
        "colors": [[255, 48, 48]],
        "extruders": [0],
        "time": 10.0,
        "cost": 0.0
    }]);
    let stats: serde_json::Value =
        serde_json::from_str(&all_plates_stats(&model_only.to_string(), false).unwrap()).unwrap();
    assert_eq!(stats["columns"], serde_json::json!(["Filament", "Model"]));
    assert_eq!(
        stats["rows"][0]["cells"],
        serde_json::json!(["1", "0.42 m    1.24g"])
    );
}
