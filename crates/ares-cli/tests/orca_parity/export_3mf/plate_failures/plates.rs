//! `OrcaSlicer.cpp:7186-7193`: every plate writes its own `plate_N.gcode`.
use super::*;

fn two_plates() -> Vec<u8> {
    fixture("custom-gcode-overview/two-plates.3mf")
}

/// Both cubes stand near the left edge of their plate, where a wide skirt leaves the bed.
fn skirts_outside(project: &[u8]) -> Vec<u8> {
    let skirt = json!({"skirt_distance": "55", "skirt_loops": "1"});
    let mut members = zip_members(&with_settings(project, &skirt));
    let (_, model) = members
        .iter_mut()
        .find(|(name, _)| name == "3D/3dmodel.model")
        .unwrap();
    let text = String::from_utf8(model.clone()).unwrap();
    *model = text
        .replace("0 1 110 110 5\"", "0 1 25 110 5\"")
        .replace("0 1 374 110 5\"", "0 1 289 110 5\"")
        .into_bytes();
    zip_write(&members)
}

#[test]
fn saved_export_writes_one_gcode_file_for_each_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = two_plates();
    for (selection, expected) in [
        (
            "0",
            &["plate_1.gcode", "plate_2.gcode", "result.json", "x.3mf"][..],
        ),
        ("2", &["plate_2.gcode", "result.json", "x.3mf"]),
    ] {
        let options = export_options(&[], &["--slice", selection]);
        let files = compare(
            (&runner, &format!("plates-{selection}")),
            &options,
            &[("in.3mf", &project)],
            0,
        );
        assert_eq!(files, expected);
    }
}

#[test]
fn saved_plates_report_and_keep_failed_gcode_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = two_plates();
    let broken = with_settings(&project, &json!({"machine_end_gcode": MISSING}));
    let outside = skirts_outside(&project);
    for (kind, input, code) in [("end", &broken, 156), ("outside", &outside, 154)] {
        for selection in ["0", "1", "2"] {
            for export in [&[][..], &["--export-3mf", "x.3mf"]] {
                let case = format!("plates-{kind}-{selection}-{}", !export.is_empty());
                compare(
                    (&runner, &case),
                    &[&["--slice", selection], export].concat(),
                    &[("in.3mf", input)],
                    code,
                );
            }
        }
    }
}

#[test]
fn several_stls_are_arranged_for_a_sliced_export_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = presets(runner.work_dir(), "ok", &json!({}), &json!({}));
    let a = stl(&[cuboid([0.0; 3], [20.0, 20.0, 10.0])]);
    let b = stl(&[cuboid([0.0; 3], [16.0, 16.0, 8.0])]);
    let options = export_options(&presets, &["--slice", "0"]);
    compare(
        (&runner, "stls-all"),
        &options,
        &[("a.stl", &a), ("b.stl", &b)],
        0,
    );
}

#[test]
fn partly_outside_objects_name_the_plate_of_an_export_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (machine, process) = small_bed();
    let presets = presets(runner.work_dir(), "small", &machine, &process);
    let project = plain(&[cube(), cuboid([110.0, 110.0, 0.0], [20.0, 20.0, 8.0])]);
    for selection in ["0", "1"] {
        let options = export_options(&presets, &["--slice", selection, "--arrange", "0"]);
        compare(
            (&runner, &format!("partly-outside-{selection}")),
            &options,
            &[("in.3mf", &project)],
            204,
        );
    }
}
