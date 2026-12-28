use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members, geometry_3mf};
use crate::{OrcaRunner, runner::repo_root};

// The bounding-box centre of this mesh differs between f32 and double
// arithmetic (`0.1..100.3`, `0.2..50.7`, `0..10.3`), which separates the
// plain loader's own centring/precision from the project loader's.
const CENTER_MODEL: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="1" name="center" type="model">
   <mesh>
    <vertices>
     <vertex x="0.1" y="0.2" z="0"/>
     <vertex x="0.1" y="0.2" z="10.3"/>
     <vertex x="0.1" y="50.7" z="0"/>
     <vertex x="0.1" y="50.7" z="10.3"/>
     <vertex x="100.3" y="0.2" z="0"/>
     <vertex x="100.3" y="0.2" z="10.3"/>
     <vertex x="100.3" y="50.7" z="0"/>
     <vertex x="100.3" y="50.7" z="10.3"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1"/>
     <triangle v1="1" v2="2" v3="3"/>
     <triangle v1="4" v2="5" v3="6"/>
     <triangle v1="5" v2="7" v3="6"/>
     <triangle v1="0" v2="1" v3="4"/>
     <triangle v1="1" v2="5" v3="4"/>
     <triangle v1="2" v2="6" v3="3"/>
     <triangle v1="3" v2="6" v3="7"/>
     <triangle v1="0" v2="4" v3="2"/>
     <triangle v1="2" v2="4" v3="6"/>
     <triangle v1="1" v2="3" v3="5"/>
     <triangle v1="3" v2="7" v3="5"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1" transform="1 0 0 0 1 0 0 0 1 20.25 30.5 0"/>
 </build>
</model>"##;

#[test]
fn unsliced_plain_merged_center_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::write(dir.join("center.3mf"), geometry_3mf(CENTER_MODEL)).unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", "center.3mf"]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}

#[test]
fn unsliced_plain_merged_noname_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    let file = "noname.3mf";
    fs::copy(
        repo_root()
            .join("tests/parity/export-stl-plain-raw")
            .join(file),
        dir.join(file),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", file]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
