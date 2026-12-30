//! BBL bed-type texture parts (`PartPlateList::init_bed_type_info`, `PartPlate.cpp:8895-9058`).

use serde::Serialize;

use super::bed_assets::{counter_clockwise, point_list, raw_text};
use super::catalog::Catalog;
use crate::SliceError;
use crate::project::raw_settings::RawConfigValue;

/// One BBL bed-type texture rectangle after the bed rate (`PartPlate.cpp:8895-9045`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BedPart {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub file: String,
}

fn float_rect(text: &str) -> [f64; 4] {
    let values: Vec<f64> = text
        .replace(' ', "")
        .split(',')
        .filter_map(|value| value.parse().ok())
        .collect();
    if values.len() == 4 {
        [values[0], values[1], values[2], values[3]]
    } else {
        [0.0; 4]
    }
}

fn part(rect: [f64; 4], file: &str, rate: [f64; 2]) -> BedPart {
    BedPart {
        x: rect[0] * rate[0],
        y: rect[1] * rate[1],
        w: rect[2] * rate[0],
        h: rect[3] * rate[1],
        file: file.to_owned(),
    }
}

pub(super) fn bed_parts(
    catalog: &Catalog,
    position: usize,
    original: &super::project_selection::PresetConfig,
    edited: &super::project_selection::PresetConfig,
    bed_type: &str,
) -> Result<Vec<BedPart>, SliceError> {
    if bed_type.is_empty() || bed_type == "Default Plate" {
        return Ok(Vec::new());
    }
    let shape = counter_clockwise(point_list(edited.0.get("printable_area")));
    let chain = catalog.chain_positions(position)?;
    let mut model = None;
    for current in chain.into_iter().rev() {
        let printer_model = if current == position {
            raw_text(original.0.get("printer_model"))
        } else {
            raw_text(
                catalog
                    .resolved_values(current, &["printer_model"])?
                    .get("printer_model"),
            )
        };
        if let Some(vendor) = catalog.vendor_id(current)
            && let Some(found) = catalog.vendor_model_by_id(vendor, &printer_model)
        {
            model = Some(found);
            break;
        }
    }
    let Some(model) = model else {
        return Ok(Vec::new());
    };
    let nozzles = match edited.0.get("nozzle_diameter") {
        Some(RawConfigValue::List(values)) => values.len(),
        Some(RawConfigValue::Text(text)) => {
            text.split(';').filter(|value| !value.is_empty()).count()
        }
        _ => 1,
    }
    .max(1);
    let double = nozzles > 1 || model.use_double_extruder_default_texture == "true";
    let bed_label = match bed_type {
        "Cool Plate" => "Smooth Cool Plate",
        "High Temp Plate" => "Smooth High Temp Plate",
        "Supertack Plate" => "Cool Plate (SuperTack)",
        other => other,
    };
    if double
        && model
            .not_support_bed_types
            .iter()
            .any(|value| value == bed_label)
    {
        return Ok(Vec::new());
    }
    let end = &model.bottom_texture_end_name;
    let bottom = float_rect(&model.bottom_texture_rect);
    let longer = float_rect(&model.bottom_texture_rect_longer);
    let middle = float_rect(&model.middle_texture_rect);
    let xs: Vec<f64> = shape.iter().map(|point| point[0]).collect();
    let ys: Vec<f64> = shape.iter().map(|point| point[1]).collect();
    let width = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let bed_width = (max_x - width).abs();
    let bed_height = (max_y - min_y).abs();
    let x_rate = if double { 1.0 } else { bed_width / 256.0 };
    let y_rate = if double { 1.0 } else { bed_height / 256.0 };
    let suffix = |stem: &str| {
        if end.is_empty() {
            format!("{stem}.svg")
        } else {
            format!("{stem}_{end}.svg")
        }
    };
    let bottom_name = |kind: &str, fallback: &str| {
        if !end.is_empty() && bottom[2] > 0.0 {
            format!("bbl_bed_{kind}_bottom_{end}.svg")
        } else {
            fallback.to_owned()
        }
    };
    let mut result = Vec::new();
    match bed_type {
        "Cool Plate" => {
            let middle_name = "bbl_bed_pc_middle.svg";
            let (mx, my, mw, mh) = if middle[2] > 0.0 {
                (middle[0], middle[1], middle[2], middle[3])
            } else {
                (57.0, 300.0, 236.12, 10.0)
            };
            let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                (bottom[0], bottom[1], bottom[2], bottom[3])
            } else {
                (45.0, -14.5, 70.0, 8.0)
            };
            if double {
                result.push(part([mx, my, mw, mh], middle_name, [x_rate, y_rate]));
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("pc", "bbl_bed_pc_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [10.0, 130.0, 10.0, 110.0],
                    "bbl_bed_pc_left.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_pc_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        "Engineering Plate" => {
            let (mx, my, mw, mh) = if middle[2] > 0.0 {
                (middle[0], middle[1], middle[2], middle[3])
            } else {
                (57.0, 300.0, 236.12, 10.0)
            };
            if double {
                result.push(part(
                    [mx, my, mw, mh],
                    "bbl_bed_ep_middle.svg",
                    [x_rate, y_rate],
                ));
                let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                    (bottom[0], bottom[1], bottom[2], bottom[3])
                } else if longer[2] > 0.0 {
                    (longer[0], longer[1], longer[2], longer[3])
                } else {
                    (45.0, -14.5, 260.0, 8.0)
                };
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("ep", "bbl_bed_ep_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [7.5, 90.0, 12.5, 150.0],
                    "bbl_bed_ep_left.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_ep_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        "High Temp Plate" => {
            let (mx, my, mw, mh) = if middle[2] > 0.0 {
                (middle[0], middle[1], middle[2], middle[3])
            } else {
                (57.0, 300.0, 236.12, 10.0)
            };
            let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                (bottom[0], bottom[1], bottom[2], bottom[3])
            } else {
                (45.0, -14.5, 70.0, 8.0)
            };
            if double {
                result.push(part(
                    [mx, my, mw, mh],
                    "bbl_bed_pei_middle.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("pei", "bbl_bed_pei_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [7.5, 50.0, 12.5, 190.0],
                    "bbl_bed_pei_left.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_pei_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        "Textured PEI Plate" => {
            let (mx, my, mw, mh) = if middle[2] > 0.0 {
                (middle[0], middle[1], middle[2], middle[3])
            } else {
                (57.0, 300.0, 236.12, 10.0)
            };
            let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                (bottom[0], bottom[1], bottom[2], bottom[3])
            } else {
                (45.0, -14.5, 70.0, 8.0)
            };
            if double {
                result.push(part(
                    [mx, my, mw, mh],
                    "bbl_bed_pte_middle.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("pte", "bbl_bed_pte_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [10.0, 80.0, 10.0, 160.0],
                    "bbl_bed_pte_left.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_pte_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        "Textured Cool Plate" => {
            let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                (bottom[0], bottom[1], bottom[2], bottom[3])
            } else {
                (45.0, -14.5, 70.0, 8.0)
            };
            result.push(part(
                [10.0, 130.0, 10.0, 110.0],
                "orca_bed_pct_left.svg",
                [x_rate, y_rate],
            ));
            if double {
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("pc", "bbl_bed_pc_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_pc_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        "Supertack Plate" => {
            let (mx, my, mw, mh) = if middle[2] > 0.0 {
                (middle[0], middle[1], middle[2], middle[3])
            } else {
                (57.0, 300.0, 236.12, 10.0)
            };
            if double {
                result.push(part(
                    [mx, my, mw, mh],
                    "bbl_bed_st_middle.svg",
                    [x_rate, y_rate],
                ));
                let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                    (bottom[0], bottom[1], bottom[2], bottom[3])
                } else if longer[2] > 0.0 {
                    (longer[0], longer[1], longer[2], longer[3])
                } else {
                    (45.0, -14.5, 260.0, 8.0)
                };
                result.push(part(
                    [bx, by, bw, bh],
                    &bottom_name("st", "bbl_bed_st_left_bottom.svg"),
                    [x_rate, y_rate],
                ));
            } else {
                result.push(part(
                    [9.0, 70.0, 12.5, 170.0],
                    "bbl_bed_st_left.svg",
                    [x_rate, y_rate],
                ));
                result.push(part(
                    [74.0, -10.0, 148.0, 12.0],
                    &suffix("bbl_bed_st_bottom"),
                    [x_rate, y_rate],
                ));
            }
        }
        _ => {}
    }
    Ok(result)
}
