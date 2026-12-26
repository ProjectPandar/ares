use ares_core::{OrientationCost, OrientationDiagnostic, OrientationReport};
use std::{
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
};

const HEADER: &str = "                                      overhang, bottom, bothull, contour, A_laf, A_prj, unprintability";

static PRINTED: AtomicBool = AtomicBool::new(false);
static SILENCED: AtomicBool = AtomicBool::new(false);

/// Silence further orientation reports after an earlier CLI action already
/// printed them (`OrcaSlicer.cpp:5278` orients once before the action loop).
pub(crate) fn seal() {
    if PRINTED.load(Ordering::Relaxed) {
        SILENCED.store(true, Ordering::Relaxed);
    }
}

/// The report callback of `--orient 1` for actions without a slicing context.
pub(crate) fn diagnostic(orient: bool) -> Option<OrientationDiagnostic<'static>> {
    orient.then_some(&print)
}

/// Writes one object's tested orientations to stdout (`Orient.cpp:153-203`).
pub(crate) fn print(report: &OrientationReport) {
    if SILENCED.load(Ordering::Relaxed) {
        return;
    }
    PRINTED.store(true, Ordering::Relaxed);
    let mut output = format!("{HEADER}\n");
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
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(output.as_bytes());
    let _ = stdout.flush();
}

/// Eigen's default stream format pads every coefficient to the widest one.
fn eigen_row(values: [f32; 3], precision: usize) -> String {
    let values = values.map(|value| format!("{value:.precision$}"));
    let width = values.iter().map(String::len).max().unwrap_or(0);
    values.map(|text| format!("{text:>width$}")).join(" ")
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
    .map(|value| format!("{value:.1}"))
    .join(",\t")
}
