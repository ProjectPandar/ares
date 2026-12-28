use std::{fmt::Write as _, fs, path::Path, process::Command};

use super::{OrcaRunner, geometry_3mf};

fn item_path_input() -> Vec<u8> {
    let mut model = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06"><resources><object id="1" name="cube"><mesh><vertices>"#,
    );
    for [x, y, z] in [
        [0, 0, 0],
        [10, 0, 0],
        [10, 10, 0],
        [0, 10, 0],
        [0, 0, 10],
        [10, 0, 10],
        [10, 10, 10],
        [0, 10, 10],
    ] {
        write!(model, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    model.push_str(
        "</vertices><triangles>\
         <triangle v1=\"0\" v2=\"2\" v3=\"1\"/><triangle v1=\"0\" v2=\"3\" v3=\"2\"/>\
         <triangle v1=\"4\" v2=\"5\" v3=\"6\"/><triangle v1=\"4\" v2=\"6\" v3=\"7\"/>\
         <triangle v1=\"0\" v2=\"1\" v3=\"5\"/><triangle v1=\"0\" v2=\"5\" v3=\"4\"/>\
         <triangle v1=\"1\" v2=\"2\" v3=\"6\"/><triangle v1=\"1\" v2=\"6\" v3=\"5\"/>\
         <triangle v1=\"2\" v2=\"3\" v3=\"7\"/><triangle v1=\"2\" v2=\"7\" v3=\"6\"/>\
         <triangle v1=\"3\" v2=\"0\" v3=\"4\"/><triangle v1=\"3\" v2=\"4\" v3=\"7\"/>\
         </triangles></mesh></object></resources><build><item p:path=\"/3D/3dmodel.model\" objectid=\"1\"/></build></model>",
    );
    geometry_3mf(&model)
}

#[test]
fn unsliced_plain_item_path_refused_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::write(dir.join("model.3mf"), item_path_input()).unwrap();
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", "model.3mf"]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        !native.status.success(),
        "Native unexpectedly accepted the item-path input in {}",
        dir.display()
    );
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        !ares.status.success(),
        "Ares accepted the item-path input Native refuses in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
}
