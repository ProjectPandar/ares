//! BBL bed-type texture parts for two printers (A1 mini single nozzle, X2D double nozzle)
//! (`PartPlate.cpp:8895-9045`). The expected values are the `bed_parts` output of the
//! original `bed-assets` probe built from `init_bed_type_info`; the eight models are
//! compared against the same probe in `orca_parity/bed_assets`.

use ares_core::{BedPart, ConfigOverrides};
use serde_json::{Value, json};

const TABLE: &str = r#"{"Bambu Lab A1 mini":{"model":{"name":"Bambu Lab A1 mini","model_id":"N1","bed_model":"bbl-3dp-A1M.stl","bed_texture":"bbl-3dp-logo.svg","not_support_bed_type":"Cool Plate;Engineering Plate","bottom_texture_end_name":"","use_double_extruder_default_texture":"","bottom_texture_rect":"","bottom_texture_rect_longer":"","middle_texture_rect":""},"machine":{"nozzle_diameter":["0.4"],"printable_area":["0x0","180x0","180x180","0x180"]},"parts":{"Cool Plate":[{"x":7.03125,"y":91.40625,"w":7.03125,"h":77.34375,"file":"bbl_bed_pc_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_pc_bottom.svg"}],"Engineering Plate":[{"x":5.273438,"y":63.28125,"w":8.789062,"h":105.46875,"file":"bbl_bed_ep_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_ep_bottom.svg"}],"High Temp Plate":[{"x":5.273438,"y":35.15625,"w":8.789062,"h":133.59375,"file":"bbl_bed_pei_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_pei_bottom.svg"}],"Textured PEI Plate":[{"x":7.03125,"y":56.25,"w":7.03125,"h":112.5,"file":"bbl_bed_pte_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_pte_bottom.svg"}],"Textured Cool Plate":[{"x":7.03125,"y":91.40625,"w":7.03125,"h":77.34375,"file":"orca_bed_pct_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_pc_bottom.svg"}],"Supertack Plate":[{"x":6.328125,"y":49.21875,"w":8.789062,"h":119.53125,"file":"bbl_bed_st_left.svg"},{"x":52.03125,"y":-7.03125,"w":104.0625,"h":8.4375,"file":"bbl_bed_st_bottom.svg"}]}},"Bambu Lab X2D":{"model":{"name":"Bambu Lab X2D","model_id":"N6","bed_model":"bbl-3dp-X1.stl","bed_texture":"bbl-3dp-logo.svg","not_support_bed_type":"Cool Plate","bottom_texture_end_name":"n","use_double_extruder_default_texture":"","bottom_texture_rect":"74,-10,148,12","bottom_texture_rect_longer":"","middle_texture_rect":"13,240,236.12,10"},"machine":{"nozzle_diameter":["0.4","0.4"],"printable_area":["0x0","256x0","256x256","0x256 "]},"parts":{"Cool Plate":[{"x":13.0,"y":240.0,"w":236.12,"h":10.0,"file":"bbl_bed_pc_middle.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_pc_bottom_n.svg"}],"Engineering Plate":[{"x":13.0,"y":240.0,"w":236.12,"h":10.0,"file":"bbl_bed_ep_middle.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_ep_bottom_n.svg"}],"High Temp Plate":[{"x":13.0,"y":240.0,"w":236.12,"h":10.0,"file":"bbl_bed_pei_middle.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_pei_bottom_n.svg"}],"Textured PEI Plate":[{"x":13.0,"y":240.0,"w":236.12,"h":10.0,"file":"bbl_bed_pte_middle.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_pte_bottom_n.svg"}],"Textured Cool Plate":[{"x":10,"y":130,"w":10,"h":110,"file":"orca_bed_pct_left.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_pc_bottom_n.svg"}],"Supertack Plate":[{"x":13.0,"y":240.0,"w":236.12,"h":10.0,"file":"bbl_bed_st_middle.svg"},{"x":74.0,"y":-10.0,"w":148.0,"h":12.0,"file":"bbl_bed_st_bottom_n.svg"}]}}}"#;

fn catalog(table: &Value) -> String {
    let entries = table.as_object().unwrap();
    let models: Vec<Value> = entries
        .iter()
        .enumerate()
        .map(|(i, (name, _))| json!({"name": name, "sub_path": format!("models/{i}.json")}))
        .collect();
    let machines: Vec<Value> = entries
        .iter()
        .enumerate()
        .map(|(i, _)| json!({"sub_path": format!("machines/{i}.json")}))
        .collect();
    let files: serde_json::Map<String, Value> = entries
        .iter()
        .enumerate()
        .flat_map(|(i, (name, item))| {
            let model = json!({
                "name": name,
                "model_id": item["model"]["model_id"],
                "nozzle_diameter": "0.4",
                "bed_model": "bed.stl",
                "bed_texture": "logo.svg",
                "not_support_bed_type": item["model"]["not_support_bed_type"],
                "bottom_texture_end_name": item["model"]["bottom_texture_end_name"],
                "use_double_extruder_default_texture": item["model"]["use_double_extruder_default_texture"],
                "bottom_texture_rect": item["model"]["bottom_texture_rect"],
                "bottom_texture_rect_longer": item["model"]["bottom_texture_rect_longer"],
                "middle_texture_rect": item["model"]["middle_texture_rect"],
            });
            let machine = json!({
                "type": "machine",
                "name": name,
                "from": "system",
                "instantiation": "true",
                "printer_model": name,
                "printer_variant": "0.4",
                "nozzle_diameter": item["machine"]["nozzle_diameter"],
                "printable_area": item["machine"]["printable_area"],
            });
            [
                (format!("models/{i}.json"), model),
                (format!("machines/{i}.json"), machine),
            ]
        })
        .collect();
    json!({
        "vendors": [{
            "id": "BBL",
            "index": {
                "name": "BBL",
                "machine_model_list": models,
                "machine_list": machines
            },
            "files": files
        }],
        "imports": []
    })
    .to_string()
}

fn close(left: &BedPart, right: &Value) {
    for (name, value) in [("x", left.x), ("y", left.y), ("w", left.w), ("h", left.h)] {
        let expected = right[name].as_f64().unwrap();
        assert!(
            (value - expected).abs() < 1e-5,
            "{name}: {value} != {expected}"
        );
    }
    assert_eq!(left.file, right["file"].as_str().unwrap());
}

#[test]
fn bbl_two_printers_all_plate_types_match_init_bed_type_info() {
    let table: Value = serde_json::from_str(TABLE).unwrap();
    let catalog = catalog(&table);
    for (printer, item) in table.as_object().unwrap() {
        for (bed_type, expected) in item["parts"].as_object().unwrap() {
            let assets =
                ares_core::bed_assets(&catalog, printer, &ConfigOverrides::default(), bed_type)
                    .unwrap();
            let expected = expected.as_array().unwrap();
            assert_eq!(assets.parts.len(), expected.len(), "{printer} {bed_type}");
            for (part, value) in assets.parts.iter().zip(expected) {
                close(part, value);
            }
        }
    }
}
