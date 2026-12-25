#![cfg(target_os = "linux")]

//! `--assemble` with `--arrange`, `--orient` and `--repetitions`
//! (`OrcaSlicer.cpp:4909-4998,5051-5066,5264-5286,5626-6263`).

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{CUBE, TwoCubes, argv, compare_plates, loaded_presets, work_dir},
};

const WEDGE: &str = "tests/parity/non-symmetric-wedge.stl";

fn stl(path: &'static str) -> impl FnOnce(&Path) -> PathBuf {
    move |_| super::repo_root().join(path)
}

fn project(plain: bool, two_plates: bool) -> impl FnOnce(&Path) -> PathBuf {
    move |root| {
        let input = root.join("project.3mf");
        TwoCubes {
            source: if two_plates {
                "two-object.3mf"
            } else {
                "non-bbl.3mf"
            },
            plain,
            one_filament: false,
            settings: json!({"enable_prime_tower": "0"}),
            two_plates,
        }
        .write(&input);
        input
    }
}

fn compare(name: &str, input: impl FnOnce(&Path) -> PathBuf, transforms: &[&str], status: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let input = input(&root);
    let process = json!({"enable_prime_tower": "0", "enable_support": "0"});
    let [settings, filaments] = loaded_presets(&root, &process);
    let presets = ["--load-settings", &settings, "--load-filaments", &filaments];
    let args = [transforms, &presets].concat();
    compare_plates(&root, &argv(&args, &[&input]), &runner, status);
}

#[test]
fn assembled_saved_project_is_arranged() {
    let args = ["--slice", "0", "--assemble", "--arrange", "1"];
    compare("assembled-saved-", project(false, false), &args, 0);
}

#[test]
fn assembled_plain_project_is_arranged_by_default() {
    let args = ["--slice", "0", "--assemble"];
    compare("assembled-plain-", project(true, false), &args, 0);
}

/// A saved project keeps its placement, here the corner of the bed.
#[test]
fn assembled_saved_project_is_not_arranged_by_default() {
    let args = ["--slice", "0", "--assemble"];
    compare("assembled-default-", project(false, false), &args, 206);
}

/// Only the objects of the selected plate are loaded and assembled. The project has its own presets.
#[test]
fn assembled_second_plate_is_arranged_in_place() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir("assembled-plate-");
    let input = project(false, true)(&root);
    let args = ["--slice", "2", "--assemble", "--arrange", "1"];
    compare_plates(&root, &argv(&args, &[&input]), &runner, 0);
}

#[test]
fn assembled_object_is_oriented() {
    let args = ["--slice", "0", "--assemble", "--orient", "1"];
    compare("assembled-orient-", stl(WEDGE), &args, 0);
}

/// `--assemble` replaces the objects that `--orient` marked before it.
#[test]
fn orientation_before_the_assembly_is_lost() {
    let args = ["--slice", "0", "--orient", "1", "--assemble"];
    compare("orient-assembled-", stl(WEDGE), &args, 0);
}

/// Each object that the plate held before the assembly repeats an assembled one.
#[test]
fn assembled_plate_is_repeated() {
    let args = ["--slice", "1", "--assemble", "--repetitions", "3"];
    compare("assembled-repeat-", project(false, false), &args, 0);
}

/// The tower of the plate moves onto the bed, and to its default place when the plate is repeated.
#[test]
fn assembled_plate_makes_room_for_its_tower() {
    for (name, transform) in [
        ("assembled-tower-", ["--arrange", "1"]),
        ("assembled-tower-repeat-", ["--repetitions", "3"]),
    ] {
        let args = [
            &["--slice", "1", "--assemble", "--enable-prime-tower=1"],
            &transform[..],
        ];
        compare(name, project(false, false), &args.concat(), 0);
    }
}

#[test]
fn assembled_meshes_cannot_be_repeated() {
    let args = ["--slice", "1", "--assemble", "--repetitions", "3"];
    compare("assembled-repeat-stl-", stl(CUBE), &args, 254);
}

#[test]
fn assembled_projects_without_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, plain) in [
        ("assembled-saved-nopre-", false),
        ("assembled-plain-nopre-", true),
    ] {
        let root = work_dir(name);
        let input = project(plain, false)(&root);
        let args = ["--slice", "0", "--assemble", "--arrange", "1"];
        compare_plates(&root, &argv(&args, &[&input]), &runner, 0);
    }
}
