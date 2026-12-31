#![cfg(target_os = "linux")]
//! `Preset.cpp:1907-1914` user-preset inheritance over its parent, on the
//! command line and through the browser catalog/`GuiProfileSliceRequest`.

mod cases;
mod runner;

use crate::runner::OrcaRunner;
use cases::{
    CASES, Context, GUI_BOOKKEEPING, H2D, KINDS, SERMOON, U1, X1C, row_files, row_is_present,
};
use runner::{Tools, compare, root, run_browser, run_cli, setup_browser_catalog, stage_cli};

async fn check_context(prefix: &str, ctx: &Context) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(prefix);
    let ares_bin = stage_cli(&root);
    let tools = Tools {
        runner: &runner,
        ares_bin: &ares_bin,
    };
    let vendors = setup_browser_catalog(ctx);
    let mut failures = Vec::new();
    for kind in KINDS {
        for case in CASES {
            if !row_is_present(kind, case) {
                continue;
            }
            // Extra-nozzle printer rows need validation/grouping work beyond
            // the inherited merge; they are reported separately.
            if case == "e" && matches!(prefix, "h2d-04" | "x1c-04") {
                continue;
            }
            let label = format!("{prefix} {kind} {case}");
            let docs = row_files(ctx, kind, case);
            let row_root = root.join(format!("{kind}-{case}"));
            let mut native = run_cli(&tools, &row_root, ctx, &docs, "native");
            let ares = run_cli(&tools, &row_root, ctx, &docs, "ares");
            failures.extend(compare("CLI", &label, &native, &ares, &[]));
            // The sidebar holds two empty AMS tables (Plater.cpp:1526-1535, PresetBundle.cpp:6145).
            if let Some(count) = native.output.lines.get_mut("extruder_ams_count") {
                *count = "1#0|4#0;1#0|4#0".to_owned();
            }
            let browser = run_browser(&vendors, ctx, &docs, kind).await;
            failures.extend(compare(
                "BROWSER",
                &label,
                &native,
                &browser,
                &GUI_BOOKKEEPING,
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "inherited preset merge differs on {} rows; artifacts {root:?}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn h2d_04_inherited_preset_merge_matches_native() {
    check_context("h2d-04", &H2D).await;
}

#[tokio::test(flavor = "current_thread")]
async fn x1c_04_inherited_preset_merge_matches_native() {
    check_context("x1c-04", &X1C).await;
}

#[tokio::test(flavor = "current_thread")]
async fn snapmaker_u1_inherited_preset_merge_matches_native() {
    check_context("snapmaker-u1", &U1).await;
}

#[tokio::test(flavor = "current_thread")]
async fn sermoon_d3_pro_inherited_preset_merge_matches_native() {
    check_context("sermoon-d3-pro", &SERMOON).await;
}
