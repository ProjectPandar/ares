//! Printer bed model and texture selection (`Bed3D::detect_type`
//! `slic3r/GUI/3DBed.cpp:458-487`, `Plater::set_bed_shape`
//! `slic3r/GUI/Plater.cpp:21862-21886`, `Preset.cpp:5276-5298`,
//! `PresetBundle.cpp:1538-1591`). No filesystem check: the page owns files.

use serde::Serialize;

use super::catalog::Catalog;
use super::preset_config;
use super::project_selection::loaded_catalog;
use super::project_selection::preset_editor::{draft, spec};
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, ProfileKind, SliceError};

/// A bed file selected from a vendor model or a custom preset value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BedFile {
    Vendor { vendor: String, file: String },
    Custom { value: String },
}

/// One BBL bed-type texture rectangle after the bed rate (`PartPlate.cpp:8895-9045`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BedPart {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub file: String,
}

/// Selected printer's bed inputs (`Tab.cpp:2847-2858`, `3DBed.cpp:270-305`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BedAssets {
    pub model: Option<BedFile>,
    pub texture: Option<BedFile>,
    pub bed_type_logo: bool,
    pub cali_lines: bool,
    pub parts: Vec<BedPart>,
}

fn raw_text(value: Option<&RawConfigValue>) -> String {
    match value {
        Some(RawConfigValue::Text(text)) => text.clone(),
        Some(value) => value.token().unwrap_or_default(),
        None => String::new(),
    }
}

fn point_list(value: Option<&RawConfigValue>) -> Vec<[f64; 2]> {
    let Some(value) = value else {
        return Vec::new();
    };
    let serialized = match value {
        RawConfigValue::Text(text) => text.clone(),
        RawConfigValue::Number(number) => number.to_string(),
        RawConfigValue::List(values) => values
            .iter()
            .filter_map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                RawConfigValue::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => return Vec::new(),
    };
    let Ok(decoded) = crate::decode_config_value_by_key("printable_area", &serialized) else {
        return Vec::new();
    };
    serde_json::from_str(&decoded).unwrap_or_default()
}

/// `make_counter_clockwise` (`ClipperUtils.cpp:1568-1576`): `Polygon::new_scale`
/// treats area >= 0 as counter-clockwise and reverses a clockwise list.
fn counter_clockwise(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut area = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        area += current[0] * next[1] - current[1] * next[0];
    }
    if area < 0.0 {
        points.reverse();
    }
    points
}

fn has_suffix(value: &str, suffixes: &[&str]) -> bool {
    let lower = value.to_ascii_lowercase();
    suffixes.iter().any(|suffix| lower.ends_with(suffix))
}

fn vendor_file(vendor: &str, file: &str) -> Option<BedFile> {
    (!file.is_empty()).then(|| BedFile::Vendor {
        vendor: vendor.to_owned(),
        file: file.to_owned(),
    })
}

/// The selected printer's model, texture and BBL flags with `overrides`
/// applied to the selected preset (parents stay as loaded).
pub fn bed_assets(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
    bed_type: &str,
) -> Result<BedAssets, SliceError> {
    let spec = spec("machine")?;
    let original = preset_config(catalog_json, "machine", name)?;
    let (edited, _) = draft(&spec, &original, overrides, None)?;
    let loaded = loaded_catalog(catalog_json)?;
    let catalog = &loaded.catalog;
    let position = catalog
        .selectable_position(ProfileKind::Machine, name)
        .filter(|&position| catalog.missing_parent(position).is_none())
        .ok_or_else(|| {
            SliceError::InvalidInput(format!("Printer preset {name:?} is not available"))
        })?;

    let shape = counter_clockwise(point_list(edited.0.get("printable_area")));
    let custom_model = raw_text(edited.0.get("bed_custom_model"));
    let custom_texture = raw_text(edited.0.get("bed_custom_texture"));

    let model = if !custom_model.is_empty() {
        has_suffix(&custom_model, &[".stl"]).then_some(BedFile::Custom {
            value: custom_model,
        })
    } else {
        selected_model(catalog, position, &original, &shape)?
    };

    let texture = if !custom_texture.is_empty() {
        has_suffix(&custom_texture, &[".png", ".svg"]).then_some(BedFile::Custom {
            value: custom_texture,
        })
    } else {
        selected_texture(catalog, position, &original)
    };

    let printer_model = raw_text(edited.0.get("printer_model"));
    let first = catalog.vendor_model_by_name_first(&printer_model);
    let bed_type_logo = first.is_some_and(|(vendor, _)| vendor == "BBL");
    let cali_lines = bed_type_logo
        && first.is_some_and(|(_, model)| {
            matches!(model.model_id.as_str(), "BL-P001" | "BL-P002" | "C13")
        });
    let parts = if bed_type_logo {
        bed_parts(catalog, position, &original, &edited, &shape, bed_type)?
    } else {
        Vec::new()
    };

    Ok(BedAssets {
        model,
        texture,
        bed_type_logo,
        cali_lines,
        parts,
    })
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

fn part(x: f64, y: f64, w: f64, h: f64, file: &str, x_rate: f64, y_rate: f64) -> BedPart {
    BedPart {
        x: x * x_rate,
        y: y * y_rate,
        w: w * x_rate,
        h: h * y_rate,
        file: file.to_owned(),
    }
}

fn bed_parts(
    catalog: &Catalog,
    position: usize,
    original: &super::project_selection::PresetConfig,
    edited: &super::project_selection::PresetConfig,
    shape: &[[f64; 2]],
    bed_type: &str,
) -> Result<Vec<BedPart>, SliceError> {
    if bed_type.is_empty() || bed_type == "Default Plate" {
        return Ok(Vec::new());
    }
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
        if let Some(vendor) = catalog.vendor_id(current) {
            if let Some(found) = catalog.vendor_model_by_id(vendor, &printer_model) {
                model = Some(found);
                break;
            }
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
                result.push(part(mx, my, mw, mh, middle_name, x_rate, y_rate));
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("pc", "bbl_bed_pc_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    10.0,
                    130.0,
                    10.0,
                    110.0,
                    "bbl_bed_pc_left.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_pc_bottom"),
                    x_rate,
                    y_rate,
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
                    mx,
                    my,
                    mw,
                    mh,
                    "bbl_bed_ep_middle.svg",
                    x_rate,
                    y_rate,
                ));
                let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                    (bottom[0], bottom[1], bottom[2], bottom[3])
                } else if longer[2] > 0.0 {
                    (longer[0], longer[1], longer[2], longer[3])
                } else {
                    (45.0, -14.5, 260.0, 8.0)
                };
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("ep", "bbl_bed_ep_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    7.5,
                    90.0,
                    12.5,
                    150.0,
                    "bbl_bed_ep_left.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_ep_bottom"),
                    x_rate,
                    y_rate,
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
                    mx,
                    my,
                    mw,
                    mh,
                    "bbl_bed_pei_middle.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("pei", "bbl_bed_pei_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    7.5,
                    50.0,
                    12.5,
                    190.0,
                    "bbl_bed_pei_left.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_pei_bottom"),
                    x_rate,
                    y_rate,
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
                    mx,
                    my,
                    mw,
                    mh,
                    "bbl_bed_pte_middle.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("pte", "bbl_bed_pte_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    10.0,
                    80.0,
                    10.0,
                    160.0,
                    "bbl_bed_pte_left.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_pte_bottom"),
                    x_rate,
                    y_rate,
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
                10.0,
                130.0,
                10.0,
                110.0,
                "orca_bed_pct_left.svg",
                x_rate,
                y_rate,
            ));
            if double {
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("pc", "bbl_bed_pc_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_pc_bottom"),
                    x_rate,
                    y_rate,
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
                    mx,
                    my,
                    mw,
                    mh,
                    "bbl_bed_st_middle.svg",
                    x_rate,
                    y_rate,
                ));
                let (bx, by, bw, bh) = if !end.is_empty() && bottom[2] > 0.0 {
                    (bottom[0], bottom[1], bottom[2], bottom[3])
                } else if longer[2] > 0.0 {
                    (longer[0], longer[1], longer[2], longer[3])
                } else {
                    (45.0, -14.5, 260.0, 8.0)
                };
                result.push(part(
                    bx,
                    by,
                    bw,
                    bh,
                    &bottom_name("st", "bbl_bed_st_left_bottom.svg"),
                    x_rate,
                    y_rate,
                ));
            } else {
                result.push(part(
                    9.0,
                    70.0,
                    12.5,
                    170.0,
                    "bbl_bed_st_left.svg",
                    x_rate,
                    y_rate,
                ));
                result.push(part(
                    74.0,
                    -10.0,
                    148.0,
                    12.0,
                    &suffix("bbl_bed_st_bottom"),
                    x_rate,
                    y_rate,
                ));
            }
        }
        _ => {}
    }
    Ok(result)
}

fn selected_model(
    catalog: &Catalog,
    position: usize,
    stored: &super::project_selection::PresetConfig,
    shape: &[[f64; 2]],
) -> Result<Option<BedFile>, SliceError> {
    let chain = catalog.chain_positions(position)?;
    for current in chain.into_iter().rev() {
        let (area, printer_model) = if current == position {
            (
                point_list(stored.0.get("printable_area")),
                raw_text(stored.0.get("printer_model")),
            )
        } else {
            let values = catalog.resolved_values(current, &["printable_area", "printer_model"])?;
            (
                point_list(values.get("printable_area")),
                raw_text(values.get("printer_model")),
            )
        };
        if counter_clockwise(area) != shape {
            continue;
        }
        let found = if let Some(vendor) = catalog.vendor_id(current) {
            catalog
                .vendor_model_by_id(vendor, &printer_model)
                .and_then(|model| vendor_file(vendor, &model.bed_model))
        } else if !printer_model.is_empty() {
            catalog
                .vendor_model_by_name_last(&printer_model)
                .and_then(|(vendor, model)| vendor_file(vendor, &model.bed_model))
        } else {
            None
        };
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

fn selected_texture(
    catalog: &Catalog,
    position: usize,
    stored: &super::project_selection::PresetConfig,
) -> Option<BedFile> {
    let printer_model = raw_text(stored.0.get("printer_model"));
    if let Some(vendor) = catalog.vendor_id(position) {
        return catalog
            .vendor_model_by_id(vendor, &printer_model)
            .and_then(|model| vendor_file(vendor, &model.bed_texture));
    }
    if printer_model.is_empty() {
        return None;
    }
    catalog
        .vendor_model_by_name_or_id_last(&printer_model)
        .and_then(|(vendor, model)| vendor_file(vendor, &model.bed_texture))
}
