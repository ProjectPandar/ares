//! BBL bed-type texture parts (`PartPlateList::init_bed_type_info`, `PartPlate.cpp:8895-9058`).

use serde::Serialize;

use super::bed_assets::{counter_clockwise, point_list, raw_text};
use super::catalog::Catalog;
use super::project_selection::preset_editor::nozzle_count;
use crate::SliceError;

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

struct BedRow {
    bed_type: &'static str,
    kind: &'static str,
    single: [f64; 4],
    left: &'static str,
    longer: bool,
    pct: bool,
}

/// `PartPlateList::init_bed_type_info` (`PartPlate.cpp:8895-9011`): one row per bed type.
const BED_ROWS: [BedRow; 6] = [
    BedRow {
        bed_type: "Cool Plate",
        kind: "pc",
        single: [10.0, 130.0, 10.0, 110.0],
        left: "bbl_bed_pc_left.svg",
        longer: false,
        pct: false,
    },
    BedRow {
        bed_type: "Engineering Plate",
        kind: "ep",
        single: [7.5, 90.0, 12.5, 150.0],
        left: "bbl_bed_ep_left.svg",
        longer: true,
        pct: false,
    },
    BedRow {
        bed_type: "High Temp Plate",
        kind: "pei",
        single: [7.5, 50.0, 12.5, 190.0],
        left: "bbl_bed_pei_left.svg",
        longer: false,
        pct: false,
    },
    BedRow {
        bed_type: "Textured PEI Plate",
        kind: "pte",
        single: [10.0, 80.0, 10.0, 160.0],
        left: "bbl_bed_pte_left.svg",
        longer: false,
        pct: false,
    },
    BedRow {
        bed_type: "Textured Cool Plate",
        kind: "pc",
        single: [10.0, 130.0, 10.0, 110.0],
        left: "orca_bed_pct_left.svg",
        longer: false,
        pct: true,
    },
    BedRow {
        bed_type: "Supertack Plate",
        kind: "st",
        single: [9.0, 70.0, 12.5, 170.0],
        left: "bbl_bed_st_left.svg",
        longer: true,
        pct: false,
    },
];

fn part(rect: [f64; 4], file: &str, rate: [f64; 2]) -> BedPart {
    BedPart {
        x: rect[0] * rate[0],
        y: rect[1] * rate[1],
        w: rect[2] * rate[0],
        h: rect[3] * rate[1],
        file: file.to_owned(),
    }
}

fn rate(shape: &[[f64; 2]], double: bool) -> [f64; 2] {
    if double {
        return [1.0, 1.0];
    }
    let xs: Vec<f64> = shape.iter().map(|point| point[0]).collect();
    let ys: Vec<f64> = shape.iter().map(|point| point[1]).collect();
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [(max_x - min_x).abs() / 256.0, (max_y - min_y).abs() / 256.0]
}

fn bottom_file(kind: &str, suffix: &str) -> String {
    format!("bbl_bed_{kind}_bottom{suffix}.svg")
}

pub(super) fn bed_parts(
    catalog: &Catalog,
    position: usize,
    original: &super::project_selection::PresetConfig,
    edited: &super::project_selection::PresetConfig,
    bed_type: &str,
) -> Result<Vec<BedPart>, SliceError> {
    let row = BED_ROWS.iter().find(|row| row.bed_type == bed_type);
    let Some(row) = row else {
        return Ok(Vec::new());
    };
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
    let double = nozzle_count(edited) > 1 || model.use_double_extruder_default_texture == "true";
    let label = match bed_type {
        "Cool Plate" => "Smooth Cool Plate",
        "High Temp Plate" => "Smooth High Temp Plate",
        "Supertack Plate" => "Cool Plate (SuperTack)",
        other => other,
    };
    if double
        && model
            .not_support_bed_types
            .iter()
            .any(|value| value == label)
    {
        return Ok(Vec::new());
    }
    let shape = counter_clockwise(point_list(edited.0.get("printable_area")));
    let rate = rate(&shape, double);
    let end = &model.bottom_texture_end_name;
    let bottom = float_rect(&model.bottom_texture_rect);
    let longer = float_rect(&model.bottom_texture_rect_longer);
    let middle = float_rect(&model.middle_texture_rect);
    let suffix = if end.is_empty() {
        String::new()
    } else {
        format!("_{end}")
    };
    if double {
        let (head_rect, head_file) = if row.pct {
            (row.single, row.left.to_owned())
        } else if middle[2] > 0.0 {
            (middle, format!("bbl_bed_{}_middle.svg", row.kind))
        } else {
            (
                [57.0, 300.0, 236.12, 10.0],
                format!("bbl_bed_{}_middle.svg", row.kind),
            )
        };
        let (tail_rect, tail_file) = if !end.is_empty() && bottom[2] > 0.0 {
            (bottom, bottom_file(row.kind, &suffix))
        } else if row.longer && longer[2] > 0.0 {
            (longer, format!("bbl_bed_{}_left_bottom.svg", row.kind))
        } else {
            let rect = if row.longer {
                [45.0, -14.5, 260.0, 8.0]
            } else {
                [45.0, -14.5, 70.0, 8.0]
            };
            (rect, format!("bbl_bed_{}_left_bottom.svg", row.kind))
        };
        Ok(vec![
            part(head_rect, &head_file, rate),
            part(tail_rect, &tail_file, rate),
        ])
    } else {
        let tail = bottom_file(row.kind, &suffix);
        Ok(vec![
            part(row.single, row.left, rate),
            part([74.0, -10.0, 148.0, 12.0], &tail, rate),
        ])
    }
}
