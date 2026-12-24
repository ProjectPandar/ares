//! Native `AutoOrienter::process` orientation table (`Orient.cpp:155-203`).

use std::sync::atomic::{AtomicBool, Ordering};

use ares_core::{OrientationCost, OrientationReport};

use crate::failure::CliFailure;

const HEADER: &str = "                                      overhang, bottom, bothull, contour, A_laf, A_prj, unprintability";

static PRINTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn print_pending() -> Result<(), CliFailure> {
    let reports = ares_core::take_cli_orientation_reports();
    if reports.is_empty() || PRINTED.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    crate::cli_info::print_text(&format_reports(&reports))
}

fn format_reports(reports: &[OrientationReport]) -> String {
    let mut text = String::new();
    for report in reports {
        text.push_str(HEADER);
        text.push('\n');
        for candidate in &report.candidates {
            text.push_str("orientation:");
            text.push_str(&row(candidate.direction, 4));
            text.push_str(", cost:");
            text.push_str(&cost(&candidate.cost));
            text.push('\n');
        }
        text.push_str("best:");
        text.push_str(&row(report.best_direction, 6));
        text.push_str(", costs:");
        text.push_str(&cost(&report.best_cost));
        text.push('\n');
    }
    text
}

fn row(values: [f32; 3], precision: usize) -> String {
    let parts: Vec<_> = values
        .iter()
        .map(|value| format!("{value:.precision$}"))
        .collect();
    let width = parts.iter().map(String::len).max().unwrap_or(0);
    parts
        .iter()
        .map(|part| format!("{part:>width$}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn cost(cost: &OrientationCost) -> String {
    format!(
        "{:.1},\t{:.1},\t{:.1},\t{:.1},\t{:.1},\t{:.1},\t{:.1}",
        cost.overhang,
        cost.bottom,
        cost.bottom_hull,
        cost.contour,
        cost.area_laf,
        cost.area_projected,
        cost.unprintability
    )
}
