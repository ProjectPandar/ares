//! `GCode.cpp:2911-2967,5181,5278`: a template error stops the export at the
//! next layer and removes `<name>.tmp`. After the last layer only the final
//! check sees it, and the complete temporary file stays.
use super::*;

const LAST_LAYER: &str = "{if layer_num + 1 >= total_layer_count}{ares_missing_variable}{endif}";
const PENULTIMATE_LAYER: &str =
    "{if layer_num + 2 >= total_layer_count}{ares_missing_variable}{endif}";

fn run(cases: &[(&str, Value, Value, bool)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mesh = stl(&[cube()]);
    let small = stl(&[cuboid([0.0; 3], [16.0, 16.0, 8.0])]);
    let project = plain(&[cube()]);
    let routes: [(&str, Inputs<'_>); 3] = [
        ("stl", &[("in.stl", &mesh)]),
        ("stls", &[("in.stl", &mesh), ("small.stl", &small)]),
        ("plain", &[("in.3mf", &project)]),
    ];
    for (name, machine, process, kept) in cases {
        let presets = presets(runner.work_dir(), name, machine, process);
        for (route, inputs) in routes {
            let mut options: Vec<&str> = presets.iter().map(String::as_str).collect();
            options.extend(["--slice", "0"]);
            for (action, export) in [("slice", &[][..]), ("export", &["--export-3mf", "x.3mf"])] {
                options.extend(export);
                let files = compare(
                    (&runner, &format!("template-{name}-{route}-{action}")),
                    &options,
                    inputs,
                    156,
                );
                assert_eq!(files.contains(&"plate_1.gcode.tmp".to_owned()), *kept);
            }
        }
    }
}

#[test]
fn template_errors_before_the_last_layer_keep_no_gcode_like_native() {
    run(&[
        (
            "start",
            json!({"machine_start_gcode": MISSING}),
            json!({}),
            false,
        ),
        (
            "penultimate",
            json!({"layer_change_gcode": PENULTIMATE_LAYER}),
            json!({}),
            false,
        ),
        (
            "layer-and-end",
            json!({"layer_change_gcode": MISSING, "machine_end_gcode": MISSING}),
            json!({}),
            false,
        ),
    ]);
}

#[test]
fn template_errors_after_the_last_layer_keep_the_temporary_gcode_like_native() {
    run(&[
        (
            "end",
            json!({"machine_end_gcode": MISSING}),
            json!({}),
            true,
        ),
        (
            "last",
            json!({"layer_change_gcode": LAST_LAYER}),
            json!({}),
            true,
        ),
        (
            "last-and-end",
            json!({"layer_change_gcode": LAST_LAYER, "machine_end_gcode": MISSING}),
            json!({}),
            true,
        ),
    ]);
}

#[test]
fn template_errors_stop_at_the_next_object_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = presets(
        runner.work_dir(),
        "sequential",
        &json!({"layer_change_gcode": LAST_LAYER, "machine_end_gcode": MISSING}),
        &json!({"print_sequence": "by object"}),
    );
    let mesh = stl(&[cube()]);
    let small = stl(&[cuboid([0.0; 3], [16.0, 16.0, 8.0])]);
    let mut options: Vec<&str> = presets.iter().map(String::as_str).collect();
    options.extend(["--slice", "0"]);
    compare(
        (&runner, "template-sequential"),
        &options,
        &[("in.stl", &mesh), ("small.stl", &small)],
        156,
    );
}

#[test]
fn a_slice_replaces_the_files_of_an_earlier_run_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mesh = stl(&[cube()]);
    let project = fixture("custom-gcode-overview/two-plates.3mf");
    let stl: Inputs<'_> = &[("in.stl", &mesh)];
    for (name, machine, inputs, code) in [
        ("start", json!({"machine_start_gcode": MISSING}), stl, 156),
        ("end", json!({"machine_end_gcode": MISSING}), stl, 156),
        ("ok", json!({}), stl, 0),
        ("saved", json!({}), &[("in.3mf", &project)], 0),
    ] {
        let mut presets = presets(runner.work_dir(), name, &machine, &json!({}));
        if name == "saved" {
            presets.clear();
        }
        let options: Vec<&str> = presets
            .iter()
            .map(String::as_str)
            .chain(["--slice", "0"])
            .collect();
        let case = format!("template-old-{name}");
        for side in ["native", "ares"] {
            let out = runner
                .work_dir()
                .join("plate-failures")
                .join(&case)
                .join(side)
                .join("out");
            fs::create_dir_all(&out).unwrap();
            fs::write(out.join("plate_1.gcode"), "old\n").unwrap();
            fs::write(out.join("plate_1.gcode.tmp"), "old\n").unwrap();
        }
        let files = compare((&runner, &case), &options, inputs, code);
        assert_eq!(files.contains(&"plate_1.gcode".to_owned()), code == 0);
    }
}

#[test]
fn template_errors_in_the_last_layer_stay_in_the_gcode_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut cases = Vec::new();
    for (route, path) in [
        ("tools", "validation/allow-mix-temp/compatible.3mf"),
        ("tower", "junction-deviation/at-limit.3mf"),
    ] {
        let project = fixture(path);
        for (key, value) in [
            ("change_filament_gcode", json!(LAST_LAYER)),
            ("filament_start_gcode", json!([LAST_LAYER, LAST_LAYER])),
            ("filament_end_gcode", json!([LAST_LAYER, LAST_LAYER])),
        ] {
            let input = with_settings(&project, &json!({key: value}));
            cases.push((format!("{route}-{key}"), input));
        }
    }
    let project = fixture("custom-gcode-overview/two-plates.3mf");
    for (kind, key) in [(1, "machine_pause_gcode"), (3, "template_custom_gcode")] {
        let mut members = zip_members(&with_settings(&project, &json!({key: MISSING})));
        members
            .iter_mut()
            .find(|(name, _)| name == "Metadata/custom_gcode_per_layer.xml")
            .unwrap()
            .1 = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><custom_gcodes_per_layer><plate><plate_info id="1"/><layer top_z="10" type="{kind}" extruder="1" color="" extra=""/></plate></custom_gcodes_per_layer>"#
        )
        .into_bytes();
        cases.push((key.to_owned(), zip_write(&members)));
    }
    for (name, input) in &cases {
        let files = compare(
            (&runner, &format!("template-last-{name}")),
            &["--slice", "0"],
            &[("in.3mf", input)],
            156,
        );
        assert_eq!(files, ["plate_1.gcode.tmp", "result.json"]);
    }
}
