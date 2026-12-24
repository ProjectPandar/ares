#![cfg(target_os = "linux")]

//! `get_path_of_change_filament` widens the first merged interval by the object's own scope
//! (`GCode.cpp:372-385`), which moves the `M620.1` travel past both objects.

use std::fs;

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{TwoCubes, argv, work_dir},
    profile_entry::plater_archive::rewrite_archive,
    sweep_cli_support::compare_cli,
};

#[test]
fn change_filament_travel_avoids_partly_overlapping_objects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    // The purge chute at X54 lies between the left edges of the two cubes, or their right edges.
    for (first, second) in [("56 134 5", "48 122 5"), ("48 134 5", "56 122 5")] {
        let root = work_dir("change-filament-travel-");
        let input = root.join("project.3mf");
        TwoCubes {
            source: "two-object.3mf",
            plain: false,
            one_filament: false,
            settings: json!({}),
            two_plates: false,
        }
        .write(&input);
        let moved = rewrite_archive(&fs::read(&input).unwrap(), |name, text| {
            (name == "3D/3dmodel.model").then(|| {
                assert_eq!(text.matches("128 134 5").count(), 1);
                assert_eq!(text.matches("128 122 5").count(), 1);
                text.replace("128 134 5", first)
                    .replace("128 122 5", second)
            })
        });
        fs::write(&input, moved).unwrap();
        let args = ["--slice", "1", "--arrange", "0"];
        compare_cli(&root, &argv(&args, &[&input]), &runner);
    }
}
