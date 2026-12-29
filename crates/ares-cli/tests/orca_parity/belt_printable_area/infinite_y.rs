use super::{ALONG_REVERSE, Case, OrcaRunner, PlateSpec, fixture, grid_edits, run_case};

#[test]
fn infinite_y_accepts_a_part_past_the_far_edge_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    for (name, angle, local) in [
        ("infinite-y-far-edge", 45, (110.0, 218.0)),
        ("infinite-y-reversed-start-edge", -45, (110.0, 2.0)),
    ] {
        let project = fixture::build(
            ALONG_REVERSE,
            PlateSpec {
                plates: 1,
                local,
                edits: grid_edits("x", angle, "by-layer", false, false),
            },
        );
        run_case(
            &runner,
            root.path(),
            &Case {
                name,
                project: &project,
                plate: 1,
                expect_failure: false,
                compare_gcode: true,
            },
        );
    }
}

#[test]
fn second_row_belt_plate_keeps_layer_z_on_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let project = fixture::build(
        ALONG_REVERSE,
        PlateSpec {
            plates: 4,
            local: (110.0, 100.0),
            edits: grid_edits("x", 45, "by-layer", false, false),
        },
    );
    run_case(
        &runner,
        root.path(),
        &Case {
            name: "second-row-plate-local-z",
            project: &project,
            plate: 4,
            expect_failure: false,
            compare_gcode: true,
        },
    );
}
