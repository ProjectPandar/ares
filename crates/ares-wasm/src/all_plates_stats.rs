//! `GCodeViewer::render_all_plates_stats` (`GCodeViewer.cpp:3452-3760`): the
//! per-extruder sums, unit conversion, formatting and totals. The web view
//! only renders the returned cells.

use std::collections::BTreeMap;

use ares_vgcode::Color;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlateInput {
    model_volumes: Vec<f64>,
    support_volumes: Vec<f64>,
    flushed_volumes: Vec<f64>,
    tower_volumes: Vec<f64>,
    diameters: Vec<f32>,
    densities: Vec<f32>,
    colors: Vec<Color>,
    extruders: Vec<u8>,
    time: f64,
    cost: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    extruder_id: u8,
    color: Color,
    cells: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AllPlatesStats {
    columns: Vec<&'static str>,
    rows: Vec<Row>,
    total_time: String,
    total_cost: String,
}

fn volume_at(volumes: &[f64], extruder: usize) -> f64 {
    volumes.get(extruder).copied().unwrap_or(0.0)
}

fn filament_usage(volume: f64, diameter: f32, density: f32) -> (f64, f64) {
    let radius = 0.5 * f64::from(diameter);
    let area = std::f64::consts::PI * radius * radius;
    let meters = 0.001 * volume / area;
    let grams = volume * f64::from(density) * 0.001;
    (meters, grams)
}

/// `format_compact_weight` (`GCodeViewer.cpp:228-249`).
fn compact_weight(grams: f64, imperial: bool) -> String {
    if imperial {
        return format!("{:.2} oz", grams / 28.34952);
    }
    let abs = if grams < 0.0 { -grams } else { grams };
    let (scaled, unit) = if abs >= 1_000_000.0 {
        (abs / 1_000_000.0, "t")
    } else if abs >= 1000.0 {
        (abs / 1000.0, "kg")
    } else {
        (abs, "g")
    };
    format!("{}{scaled:.2}{unit}", if grams < 0.0 { "-" } else { "" })
}

fn usage_cell(length_m: f64, grams: f64, newline: bool, imperial: bool) -> String {
    let separator = if newline { "\n" } else { "    " };
    if imperial {
        format!(
            "{:.2} in{separator}{}",
            length_m * 1000.0 / 25.4,
            compact_weight(grams, true)
        )
    } else {
        format!("{length_m:.2} m{separator}{}", compact_weight(grams, false))
    }
}

/// `short_time(get_time_dhms(seconds))` (`Utils.hpp:540-562,573-642`).
fn short_time(seconds: f32) -> String {
    if !seconds.is_finite() {
        return i32::MIN.to_string();
    }
    let mut rest = seconds;
    let mut days = (rest / 86400.0) as u32;
    rest -= days as f32 * 86400.0;
    let mut hours = (rest / 3600.0) as u32;
    rest -= hours as f32 * 3600.0;
    let mut minutes = (rest / 60.0) as u32;
    rest -= minutes as f32 * 60.0;
    let whole = rest as u32;
    if (days > 0 || hours > 0) && whole >= 30 {
        minutes += 1;
        if minutes == 60 {
            minutes = 0;
            hours += 1;
            if hours == 24 {
                hours = 0;
                days += 1;
            }
        }
    }
    if days > 0 {
        format!("{days}d{hours}h{minutes}m")
    } else if hours > 0 {
        format!("{hours}h{minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m{whole}s")
    } else if whole > 0 {
        format!("{whole}s")
    } else if rest == 0.0 {
        "0s".to_owned()
    } else {
        "<1s".to_owned()
    }
}

#[wasm_bindgen(js_name = allPlatesStats)]
pub fn all_plates_stats(input_json: &str, use_inches: bool) -> Result<String, JsError> {
    let plates: Vec<PlateInput> =
        serde_json::from_str(input_json).map_err(|error| JsError::new(&error.to_string()))?;
    let first = plates.first();
    let last = plates.last();
    let max_colors = last.map_or(0, |plate| plate.colors.len());
    let mut model = BTreeMap::<u8, f64>::new();
    let mut support = BTreeMap::<u8, f64>::new();
    let mut flushed = BTreeMap::<u8, f64>::new();
    let mut tower = BTreeMap::<u8, f64>::new();
    let mut total_time = 0.0_f32;
    let mut total_cost = 0.0_f32;
    for plate in &plates {
        for &extruder in &plate.extruders {
            let id = usize::from(extruder);
            if id >= max_colors {
                continue;
            }
            *model.entry(extruder).or_default() += volume_at(&plate.model_volumes, id);
            *support.entry(extruder).or_default() += volume_at(&plate.support_volumes, id);
            *flushed.entry(extruder).or_default() += volume_at(&plate.flushed_volumes, id);
            *tower.entry(extruder).or_default() += volume_at(&plate.tower_volumes, id);
        }
        total_time = (f64::from(total_time) + plate.time) as f32;
        total_cost = (f64::from(total_cost) + plate.cost) as f32;
    }
    let (diameters, densities) = first.map_or((&[][..], &[][..]), |plate| {
        (plate.diameters.as_slice(), plate.densities.as_slice())
    });
    let usage = |volumes: &BTreeMap<u8, f64>, extruder: u8| {
        let volume = volumes.get(&extruder).copied().unwrap_or(0.0);
        filament_usage(
            volume,
            diameters.get(usize::from(extruder)).copied().unwrap_or(0.0),
            densities.get(usize::from(extruder)).copied().unwrap_or(0.0),
        )
    };
    let entries: Vec<_> = model
        .keys()
        .copied()
        .map(|extruder| {
            (
                extruder,
                usage(&model, extruder),
                usage(&support, extruder),
                usage(&flushed, extruder),
                usage(&tower, extruder),
            )
        })
        .collect();
    let any_nonzero = |index: usize| {
        entries.iter().any(|entry| match index {
            0 => entry.1.0 != 0.0 || entry.1.1 != 0.0,
            1 => entry.2.0 != 0.0 || entry.2.1 != 0.0,
            2 => entry.3.0 != 0.0 || entry.3.1 != 0.0,
            _ => entry.4.0 != 0.0 || entry.4.1 != 0.0,
        })
    };
    let show_model = any_nonzero(0);
    let show_support = any_nonzero(1);
    let show_flushed = any_nonzero(2);
    let show_tower = any_nonzero(3);
    let show_total = show_support || show_flushed || show_tower;
    let mut columns = Vec::new();
    if show_model {
        columns.push("Filament");
        columns.push("Model");
    }
    if show_support {
        columns.push("Support");
    }
    if show_flushed {
        columns.push("Flushed");
    }
    if show_tower {
        columns.push("Tower");
    }
    if show_total {
        columns.push("Total");
    }
    let rows = entries
        .iter()
        .map(|&(extruder, model, support, flushed, tower)| {
            let mut cells = Vec::new();
            if show_model {
                cells.push((u16::from(extruder) + 1).to_string());
                cells.push(usage_cell(model.0, model.1, show_total, use_inches));
            }
            let mut sum_m = 0.0_f32;
            let mut sum_g = 0.0_f32;
            if show_model {
                sum_m = model.0 as f32;
                sum_g = model.1 as f32;
            }
            if show_support {
                cells.push(usage_cell(support.0, support.1, true, use_inches));
                sum_m += support.0 as f32;
                sum_g += support.1 as f32;
            }
            if show_flushed {
                cells.push(usage_cell(flushed.0, flushed.1, true, use_inches));
                sum_m += flushed.0 as f32;
                sum_g += flushed.1 as f32;
            }
            if show_tower {
                cells.push(usage_cell(tower.0, tower.1, true, use_inches));
                sum_m += tower.0 as f32;
                sum_g += tower.1 as f32;
            }
            if show_total {
                cells.push(usage_cell(
                    f64::from(sum_m),
                    f64::from(sum_g),
                    true,
                    use_inches,
                ));
            }
            let color = last
                .and_then(|plate| plate.colors.get(usize::from(extruder)))
                .copied()
                .unwrap_or([128, 128, 128]);
            Row {
                extruder_id: extruder,
                color,
                cells,
            }
        })
        .collect();
    serde_json::to_string(&AllPlatesStats {
        columns,
        rows,
        total_time: short_time(total_time),
        total_cost: format!("{total_cost:.2}"),
    })
    .map_err(|error| JsError::new(&error.to_string()))
}
