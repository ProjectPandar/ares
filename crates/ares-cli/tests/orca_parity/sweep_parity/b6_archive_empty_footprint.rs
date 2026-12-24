use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read},
};

use crate::runner::{OrcaRunner, repo_root};

fn scaled_binary_stl(bytes: &[u8], scale: f32) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    for index in 0..count {
        let offset = 84 + index * 50;
        for vertex in 0..4 {
            for axis in 0..3 {
                let at = offset + vertex * 12 + axis * 4;
                let value = f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
                out[at..at + 4].copy_from_slice(&(value * scale).to_le_bytes());
            }
        }
    }
    out
}

fn plate_json(bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = zip.by_name("Metadata/plate_1.json").unwrap();
    let mut out = Vec::new();
    member.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn b6_archive_with_empty_first_layer_footprint_matches_native_plate_json() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = super::temp_root("sweep-b6-empty-footprint-");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Prusa/machine/Prusa XL 5T 0.4 nozzle.json");
    let process = profiles.join("Prusa/process/0.20mm Speed @Prusa XL 5T 0.4.json");
    let filament = profiles.join("Prusa/filament/Generic PLA @Prusa XL.json");
    let model = root.join("scaled.stl");
    fs::write(
        &model,
        scaled_binary_stl(
            &fs::read(profiles.join("Creality/creality_ender3v4_buildplate_model.stl")).unwrap(),
            0.295,
        ),
    )
    .unwrap();
    let argv = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--export-3mf".into(),
        "out.3mf".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.display().to_string().into(),
        "--sparse-infill-pattern=lightning".into(),
        "--lightning-prune-angle=60".into(),
        "--enable-support=1".into(),
        "--tree-support-wall-count=2".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    let native = crate::case_support::cli_no_check::run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd/out");
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = crate::case_support::cli_no_check::run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
    );
    let ares_cwd = root.join("ares/cwd/out");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_json = plate_json(&fs::read(native_cwd.join("out.3mf")).unwrap());
    let ares_json = plate_json(&fs::read(ares_cwd.join("out.3mf")).unwrap());
    assert_eq!(
        String::from_utf8_lossy(&ares_json),
        String::from_utf8_lossy(&native_json),
        "complete plate_1.json differs at {root:?}"
    );
    assert_eq!(
        super::normal_gcode(&ares_cwd.join("plate_1.gcode")),
        super::normal_gcode(&native_cwd.join("plate_1.gcode")),
        "{root:?}"
    );
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(ares_cwd.join("result.json")).unwrap()
        ),
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(native_cwd.join("result.json")).unwrap()
        ),
        "{root:?}"
    );
}
