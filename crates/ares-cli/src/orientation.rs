use ares_core::{OrientationCost, OrientationReport};
use std::io::Write;

const HEADER: &str = "                                      overhang, bottom, bothull, contour, A_laf, A_prj, unprintability";

fn eigen_row(values: [f32; 3], precision: usize) -> String {
    // Eigen's default matrix ostream alignment right-justifies every
    // coefficient to the widest formatted value in this row.
    let values: Vec<_> = values
        .iter()
        .map(|value| format!("{value:.precision$}"))
        .collect();
    let width = values.iter().map(String::len).max().unwrap_or(0);
    values
        .iter()
        .map(|text| format!("{text:>width$}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn cost_row(cost: &OrientationCost) -> String {
    [
        cost.overhang,
        cost.bottom,
        cost.bottom_hull,
        cost.contour,
        cost.area_laf,
        cost.area_projected,
        cost.unprintability,
    ]
    .iter()
    .map(|value| format!("{value:.1}"))
    .collect::<Vec<_>>()
    .join(",\t")
}

pub(crate) fn print(reports: &[OrientationReport]) {
    if reports.is_empty() {
        return;
    }
    let mut output = String::new();
    for report in reports {
        output.push_str(HEADER);
        output.push('\n');
        for item in &report.tested {
            output.push_str(&format!(
                "orientation:{}, cost:{}\n",
                eigen_row(item.direction, 4),
                cost_row(item),
            ));
        }
        output.push_str(&format!(
            "best:{}, costs:{}\n",
            eigen_row(report.best.direction, 6),
            cost_row(&report.best),
        ));
    }
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(output.as_bytes());
    let _ = stdout.flush();
}
