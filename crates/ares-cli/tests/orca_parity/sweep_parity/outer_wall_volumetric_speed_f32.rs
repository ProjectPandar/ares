use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, path::Path};

use crate::runner::{OrcaRunner, repo_root};

fn write_small_box_obj(path: &Path) {
    let obj = "\
v 0 0 0
v 10 0 0
v 10 10 0
v 0 10 0
v 0 0 1
v 10 0 1
v 10 10 1
v 0 10 1
f 1 3 2
f 1 4 3
f 5 6 7
f 5 7 8
f 1 2 6
f 1 6 5
f 2 3 7
f 2 7 6
f 3 4 8
f 3 8 7
f 4 1 5
f 4 5 8
";
    fs::write(path, obj).unwrap();
}

#[test]
fn outer_wall_volumetric_speed_f32_extra_fine_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("outer-wall-volumetric-speed-f32-");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("process/0.08mm Extra Fine @BBL X1C.json");
    let filament = profiles.join("filament/Bambu PLA Basic @BBL X1C.json");
    let model = root.join("box_10x10x1.obj");
    write_small_box_obj(&model);
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
