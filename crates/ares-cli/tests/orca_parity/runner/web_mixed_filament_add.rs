//! A mixed filament added or edited in the browser against Native `--slice 0` on the project the browser saved
//! (`Sidebar::add_mixed_filament`, `create_mixed_filament_from_result`, `edit_mixed_filament`,
//! `Plater.cpp:5042-5343`). The capture and the saved project come from web/e2e/mixedFilament{Add,Edit}.spec.ts.

use super::web_plate_filament_grouping::{project_config, without_cli_groups};
use crate::{OrcaRunner, golden, runner::native_api_cli::NativeCase};
use std::fs;

#[test]
fn browser_mixed_filament_matches_native_on_the_saved_project() {
    let (Some(capture), Some(saved)) = (
        std::env::var_os("ARES_BROWSER_GCODE"),
        std::env::var_os("ARES_BROWSER_PROJECT"),
    ) else {
        crate::native_environment::skipped(
            "browser capture absent; run via web/e2e/mixedFilament{Add,Edit}.spec.ts",
        );
        return;
    };
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fs::read(saved).unwrap();
    let case = NativeCase::slice(&runner, &project, "web-mixed-add-");
    let reference = without_cli_groups(&case.native, &project_config(&project));
    fs::write(case.root.join("native.plater.gcode"), &reference).unwrap();
    let browser = fs::read(capture).unwrap();
    fs::write(case.root.join("browser.gcode"), &browser).unwrap();
    golden::compare_ordered_bytes_generator_only(reference.as_bytes(), &browser)
        .map_err(|error| format!("{error}; artifacts {:?}", case.root))
        .unwrap();
}
