//! `--clone-objects` (`OrcaSlicer.cpp:1677-1690,1743-1749,1940-1967`),
//! `--repetitions` (`:4938-4958`), `--skip-objects`, `--ensure-on-bed`
//! (`:6275-6281`), the volume transforms (`:5143-5160`) and the packing order of `--arrange` (`PartPlate.cpp:8381`)
//! together with `--export-3mf`.
use std::fs;

use serde_json::json;

use super::super::OrcaRunner;
use super::plain_multi_support::{zip_members, zip_write};
use support::{compare, cube, cuboid, fixture, plain, presets, stl};

#[path = "object_options/support.rs"]
mod support;
#[path = "object_options/transforms.rs"]
mod transforms;
#[path = "object_options/validation_warnings.rs"]
mod validation_warnings;

const PRESETS: usize = 4;

struct Inputs {
    presets: Vec<String>,
    a: Vec<u8>,
    b: Vec<u8>,
    obj: Vec<u8>,
    plain: Vec<u8>,
    saved: Vec<u8>,
}

impl Inputs {
    fn new(runner: &OrcaRunner) -> Self {
        Self {
            presets: presets(
                runner.work_dir(),
                "ok",
                &json!({}),
                &json!({ "resolution": "0.012" }),
            ),
            a: stl(&[cuboid([0.0; 3], [20.0, 20.0, 10.0])]),
            b: stl(&[cuboid([0.0; 3], [16.0, 16.0, 8.0])]),
            obj: fixture("export-stl-direct/cube.obj"),
            plain: plain(&[cube()]),
            saved: fixture("custom-gcode-overview/two-plates.3mf"),
        }
    }

    fn files(&self, names: &str) -> Vec<(&'static str, &[u8])> {
        names
            .split(' ')
            .map(|name| match name {
                "a" => ("a.stl", self.a.as_slice()),
                "b" => ("b.stl", self.b.as_slice()),
                "obj" => ("cube.obj", self.obj.as_slice()),
                "plain" => ("plain.3mf", self.plain.as_slice()),
                _ => ("saved.3mf", self.saved.as_slice()),
            })
            .collect()
    }

    /// Runs one export; `options` are separated by spaces.
    fn check(
        &self,
        runner: &OrcaRunner,
        (names, presets, options): (&str, usize, &str),
        code: i32,
    ) {
        let argv: Vec<&str> = self.presets[..presets]
            .iter()
            .map(String::as_str)
            .chain(options.split(' ').filter(|option| !option.is_empty()))
            .chain(["--export-3mf", "x.3mf"])
            .collect();
        let case = format!("{names}-{presets}-{options}").replace([' ', '=', ','], "_");
        compare((runner, &case), &argv, &self.files(names), code);
    }
}

#[test]
fn clone_counts_that_do_not_fit_the_inputs_exit_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for (names, presets, options) in [
        ("a", PRESETS, "--clone-objects 2,1"),
        ("a", PRESETS, "--slice 0 --clone-objects 513"),
        ("a", 2, "--slice 1 --clone-objects 1"),
        ("a b", PRESETS, "--slice 0 --clone-objects 2"),
        ("a b", PRESETS, "--clone-objects 1,513"),
        ("plain", PRESETS, "--slice 1 --clone-objects 1"),
        ("plain", PRESETS, "--clone-objects 1,1"),
        ("saved", PRESETS, "--slice 0 --clone-objects 1"),
        ("saved", 0, "--clone-objects 1"),
    ] {
        inputs.check(&runner, (names, presets, options), 254);
    }
}

#[test]
fn repetitions_need_one_saved_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for (names, presets, slices) in [
        ("a", PRESETS, &["", "--slice 1 "][..]),
        ("plain", PRESETS, &["", "--slice 0 "]),
        ("saved", 0, &["", "--slice 0 ", "--slice 9 "]),
    ] {
        for slice in slices {
            let options = format!("{slice}--repetitions 2");
            inputs.check(&runner, (names, presets, &options), 254);
        }
    }
}

#[test]
fn cloned_stls_are_exported_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for (names, options) in [
        ("a", "--clone-objects 2"),
        ("a", "--slice 0 --clone-objects 2"),
        ("a", "--slice 1 --clone-objects 2"),
        ("a", "--slice 0 --clone-objects 0"),
        ("a", "--slice 0 --clone-objects 2 --min-save"),
        ("a b", "--clone-objects 2,1"),
        ("a b", "--slice 0 --clone-objects 1,2"),
        ("obj", "--clone-objects 2"),
        ("obj", "--slice 1 --clone-objects 2"),
    ] {
        inputs.check(&runner, (names, PRESETS, options), 0);
    }
}

#[test]
fn repeated_saved_plates_are_exported_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for options in [
        "--slice 1 --repetitions 2",
        "--slice 2 --repetitions 3",
        "--slice 2 --repetitions 2 --min-save",
        "--slice 0 --repetitions 1",
    ] {
        inputs.check(&runner, ("saved", 0, options), 0);
    }
}

#[test]
fn skipped_objects_leave_the_sliced_export_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for names in ["a", "a b", "plain"] {
        for slice in ["0", "1"] {
            let options = format!("--slice {slice} --skip-objects 0");
            inputs.check(&runner, (names, PRESETS, &options), 196);
        }
        inputs.check(&runner, (names, PRESETS, "--skip-objects 0"), 0);
    }
    inputs.check(&runner, ("a", PRESETS, "--slice 0 --skip-objects 5"), 0);
    let argv: Vec<&str> = inputs
        .presets
        .iter()
        .map(String::as_str)
        .chain(["--slice", "0", "--skip-objects", "0"])
        .collect();
    compare(
        (&runner, "skip-plain-slice"),
        &argv,
        &inputs.files("a"),
        196,
    );
}

fn member<'a>(members: &'a mut [(String, Vec<u8>)], name: &str) -> &'a mut Vec<u8> {
    let (_, bytes) = members.iter_mut().find(|(path, _)| path == name).unwrap();
    bytes
}

/// One saved plate with two STL objects, and the identify id of each. Its settings are those
/// of the two-plate fixture.
fn two_objects(runner: &OrcaRunner, inputs: &Inputs) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    inputs.check(runner, ("a b", PRESETS, ""), 0);
    let base = runner.work_dir().join("object-options/a_b-4-");
    let mut members = zip_members(&fs::read(base.join("native/out/x.3mf")).unwrap());
    let ids = String::from_utf8(member(&mut members, "Metadata/model_settings.config").clone())
        .unwrap()
        .split("key=\"identify_id\" value=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect();
    let settings = "Metadata/project_settings.config";
    let saved = std::mem::take(member(&mut zip_members(&inputs.saved), settings));
    *member(&mut members, settings) = saved;
    (members, ids)
}

/// Edits the build item of the `index`th object.
fn edit_item(members: &mut [(String, Vec<u8>)], index: usize, edit: impl Fn(&str) -> String) {
    let model = member(members, "3D/3dmodel.model");
    let text = String::from_utf8(std::mem::take(model)).unwrap();
    let start = text.match_indices("<item ").nth(index).unwrap().0;
    let end = start + text[start..].find("/>").unwrap();
    *model = format!(
        "{}{}{}",
        &text[..start],
        edit(&text[start..end]),
        &text[end..]
    )
    .into_bytes();
}

#[test]
fn skipped_saved_objects_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    let (members, ids) = two_objects(&runner, &inputs);
    inputs.saved = zip_write(&members);
    let [first, second] = ids.as_slice() else {
        panic!("expected two objects: {ids:?}");
    };
    for (options, code) in [
        (format!("--slice 0 --skip-objects {first}"), 0),
        (format!("--slice 1 --skip-objects {second}"), 0),
        (format!("--skip-objects {first}"), 0),
        (
            format!("--slice 1 --repetitions 2 --skip-objects {first}"),
            0,
        ),
        (format!("--slice 1 --skip-objects {first},{second}"), 196),
    ] {
        inputs.check(&runner, ("saved", 0, &options), code);
    }
}

#[test]
fn ensure_on_bed_grounds_a_floating_saved_object_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    let (mut members, _) = two_objects(&runner, &inputs);
    edit_item(&mut members, 0, |item| {
        item.replacen(" 0\" printable", " 4\" printable", 1)
    });
    inputs.saved = zip_write(&members);
    for options in [
        "--slice 0 --ensure-on-bed",
        "--slice 1 --ensure-on-bed",
        "--ensure-on-bed",
        "--ensure-on-bed=0",
    ] {
        inputs.check(&runner, ("saved", 0, options), 0);
    }
    inputs.check(&runner, ("saved", PRESETS, "--slice 1 --ensure-on-bed"), 0);
}

#[test]
fn arranged_objects_are_exported_in_packing_order_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    let (mut members, _) = two_objects(&runner, &inputs);
    // The second object becomes the larger one and is packed first.
    edit_item(&mut members, 1, |item| {
        item.replacen("\"1 0 0 0 1 0 0 0 1 ", "\"1.6 0 0 0 1.6 0 0 0 1.6 ", 1)
    });
    inputs.saved = zip_write(&members);
    for (presets, options) in [
        (0, "--slice 0 --arrange 1"),
        (0, "--slice 1 --arrange 1"),
        (PRESETS, "--slice 1 --arrange 1"),
        (0, "--slice 1 --repetitions 2"),
        (PRESETS, "--slice 1 --repetitions 2"),
    ] {
        inputs.check(&runner, ("saved", presets, options), 0);
    }
}

#[test]
fn arranging_all_saved_plates_onto_one_exports_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    inputs.check(&runner, ("saved", 0, "--slice 0 --arrange 1"), 0);
}
