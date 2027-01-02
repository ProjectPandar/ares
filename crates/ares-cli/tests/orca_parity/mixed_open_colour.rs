//! A mixed slot's colour is blended when the window opens a project
//! (`Sidebar::update_mixed_filament_list`, `Plater.cpp:4346-4518`); the command line keeps
//! the stored value.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, LoadStrategy, Placement,
    PlaterSession, PlaterSlice, ProfileSliceRequest, SlicerContext, import_three_mf,
    slice_plater_plate, slice_plater_with_profiles,
};
use serde_json::{Value, json};

const PROJECT: &str = "tests/parity/mixed-filament-runtime/alternating.3mf";
const STORED: &str = "#112233";
const BLEND: &str = "#80BB22";

fn catalog() -> Option<String> {
    let path = crate::native_environment::value("ARES_PARITY_PROJECT_PRESET_CATALOG")?;
    fs::read_to_string(path).ok()
}

fn repo_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn root(label: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("mixed-open-colour-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn patch_project(root: &Path, name: &str, edit: impl FnOnce(&mut Value)) -> PathBuf {
    let mut edit = Some(edit);
    let mut reader =
        zip::ZipArchive::new(Cursor::new(fs::read(repo_path(PROJECT)).unwrap())).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let member = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if member == "Metadata/project_settings.config" {
                let mut config: Value = serde_json::from_slice(&data).unwrap();
                (edit.take().unwrap())(&mut config);
                data = serde_json::to_vec_pretty(&config).unwrap();
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(member, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    let path = root.join(name);
    fs::write(&path, out.into_inner()).unwrap();
    path
}

fn open(catalog_json: &str, path: &Path) -> PlaterSession {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let filename = path.file_name().unwrap().to_str().unwrap();
    let imported = runtime
        .block_on(import_three_mf(
            &fs::read(path).unwrap(),
            LoadStrategy::CHECK_VERSION
                | LoadStrategy::LOAD_MODEL
                | LoadStrategy::LOAD_CONFIG
                | LoadStrategy::LOAD_AUXILIARY,
            ProfileSliceRequest {
                filename,
                catalog_json,
                selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
                plate: None,
                overrides: &ConfigOverrides::default(),
                placement: Placement::None,
            },
        ))
        .unwrap();
    PlaterSession::from_import_with_presets(imported, filename, catalog_json, &[]).unwrap()
}

fn selection(session: &PlaterSession) -> String {
    let opened = session.opened_presets().unwrap();
    json!({
        "machine": opened.printer.name,
        "process": opened.process.name,
        "filaments": opened.filaments.iter().map(|filament| filament.name.clone()).collect::<Vec<_>>(),
    })
    .to_string()
}

fn gcode_colour(gcode: &str) -> String {
    gcode
        .lines()
        .find_map(|line| line.strip_prefix("; filament_colour = "))
        .unwrap()
        .to_owned()
}

fn saved_colour(bytes: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut data = Vec::new();
    file.read_to_end(&mut data).unwrap();
    let config: Value = serde_json::from_slice(&data).unwrap();
    serde_json::from_value(config["filament_colour"].clone()).unwrap()
}

fn window_gcode(session: &mut PlaterSession, catalog_json: &str, selection: &str) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let overrides = ConfigOverrides::default();
    String::from_utf8(
        runtime
            .block_on(slice_plater_with_profiles(
                session,
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: "alternating.3mf",
                    catalog_json,
                    selection_json: selection,
                    plate: Some(1),
                    overrides: &overrides,
                    placement: Placement::None,
                }),
                false,
                GenerationMetadata::default(),
                SlicerContext::new(0),
            ))
            .unwrap()
            .gcode,
    )
    .unwrap()
}

fn session_gcode(session: &mut PlaterSession) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let overrides = ConfigOverrides::default();
    String::from_utf8(
        runtime
            .block_on(slice_plater_plate(
                session,
                PlaterSlice {
                    plate: Some(1),
                    overrides: &overrides,
                    validate_print: false,
                },
                GenerationMetadata::default(),
                SlicerContext::new(0),
            ))
            .unwrap()
            .gcode,
    )
    .unwrap()
}

fn save_colours(
    session: &PlaterSession,
    catalog_json: &str,
    selection: &str,
) -> (Vec<String>, Vec<String>) {
    let overrides = ConfigOverrides::default();
    let plain = saved_colour(&session.save_project(&overrides).unwrap());
    let profiles = saved_colour(
        &session
            .save_project_with_profiles(GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "alternating.3mf",
                catalog_json,
                selection_json: selection,
                plate: None,
                overrides: &overrides,
                placement: Placement::None,
            }))
            .unwrap(),
    );
    (plain, profiles)
}

fn cli_colour(root: &Path, project: &Path) -> (String, Option<String>) {
    let argv = [
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        project.as_os_str().to_owned(),
    ];
    let ares =
        crate::case_support::cli_run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "ares CLI failed: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let ares_gcode = fs::read_to_string(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    let native = crate::runner::OrcaRunner::from_env()
        .unwrap()
        .map(|runner| {
            let output = crate::case_support::cli_run(runner.bin(), root, "native", &argv);
            assert_eq!(
                output.status.code(),
                Some(0),
                "native CLI failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            gcode_colour(&fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap())
        });
    (gcode_colour(&ares_gcode), native)
}

fn assert_window_blend(session: &mut PlaterSession, catalog_json: &str) {
    assert_eq!(session.filament_slots().slots[2].colour, BLEND);
    let selection = selection(session);
    assert_eq!(
        gcode_colour(&window_gcode(session, catalog_json, &selection)),
        format!("#F2754E;#00FF00;{BLEND}")
    );
    assert_eq!(
        gcode_colour(&session_gcode(session)),
        format!("#F2754E;#00FF00;{BLEND}")
    );
    let (plain, profiles) = save_colours(session, catalog_json, &selection);
    assert_eq!(plain[2], BLEND);
    assert_eq!(profiles[2], BLEND);
}

#[test]
fn wrong_stored_mixed_colour_is_blended_by_the_window_and_kept_by_the_cli() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let root = root("stored");
    let project = patch_project(&root, "stored.3mf", |config| {
        config["filament_colour"][2] = json!(STORED);
    });
    let mut session = open(&catalog_json, &project);
    assert_window_blend(&mut session, &catalog_json);
    let (ares, native) = cli_colour(&root, &project);
    assert_eq!(ares, format!("#F2754E;#00FF00;{STORED}"));
    if let Some(native) = native {
        assert_eq!(ares, native);
    }
}

#[test]
fn missing_mixed_ratio_takes_the_even_distribution() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let root = root("ratio");
    let project = patch_project(&root, "ratio.3mf", |config| {
        config["filament_colour"][2] = json!(STORED);
        config["filament_mixed_sublayer_ratios"][2] = json!("0.8");
    });
    let mut session = open(&catalog_json, &project);
    assert_eq!(session.filament_slots().slots[2].colour, BLEND);
}

#[test]
fn broken_type_mixed_slot_keeps_its_stored_colour() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let root = root("type");
    let project = patch_project(&root, "type.3mf", |config| {
        config["filament_colour"][2] = json!(STORED);
        config["filament_settings_id"][1] = json!("Bambu PETG Basic @BBL X1C");
    });
    let mut session = open(&catalog_json, &project);
    assert_eq!(session.filament_slots().slots[2].colour, STORED);
}

#[test]
fn three_component_mixed_slot_blends_all_components() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let root = root("three");
    let project = patch_project(&root, "three.3mf", |config| {
        config["filament_colour"] = json!(["#F2754E", "#F2754E", STORED]);
        config["filament_mixed_components"][2] = json!("1,2,1");
        config["filament_mixed_sublayer_ratios"][2] = json!("1,0,0");
    });
    let mut session = open(&catalog_json, &project);
    assert_eq!(session.filament_slots().slots[2].colour, "#F2754E");
}

#[test]
fn three_component_tie_uses_gcc_partial_sort_order() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let root = root("tie");
    let project = patch_project(&root, "tie.3mf", |config| {
        config["filament_colour"] = json!(["#0086D6", "#EC008C", "#F4EE2A", STORED]);
        config["filament_type"] = json!(["PLA", "PLA", "PLA", "PLA"]);
        config["filament_settings_id"] = json!([
            "Bambu PLA Basic @BBL X1C",
            "Bambu PLA Basic @BBL X1C",
            "Bambu PLA Basic @BBL X1C",
            "Bambu PLA Basic @BBL X1C"
        ]);
        config["filament_is_mixed"] = json!(["0", "0", "0", "1"]);
        config["filament_mixed_components"] = json!(["", "", "", "1,2,3"]);
        config["filament_mixed_sublayer_ratios"] = json!(["", "", "", "0.21,0.35,0.44"]);
    });
    let mut session = open(&catalog_json, &project);
    let slots = session.filament_slots().slots;
    assert_eq!(slots.len(), 4);
    assert_eq!(slots[3].colour, "#907F5A");
}
