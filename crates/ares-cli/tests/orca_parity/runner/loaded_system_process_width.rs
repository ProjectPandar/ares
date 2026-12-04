use super::{OrcaRunner, cache_identity::raw_digest, profile_entry::write_json, stages};
use ares_core::{
    ConfigOverrides, GenerationMetadata, LoadSettingsFile, LoadSettingsSliceRequest,
    LoadedPresetSources, Placement, SlicedPlate, SlicerContext, SourceIdentity, VendorManifest,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

const INPUT: &str = "cube20.stl";
const VOLUMIC: &str = "Volumic";
const VOLUMIC_FILAMENT: &str = "Volumic UNIVERSAL Ultra";
const VOLUMIC_PARENT: &str = "process/fdm_process_volumic_common.json";

#[test]
fn inherited_system_process_trims_unused_acceleration_columns() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        &runner,
        "volumic-stage-two",
        VOLUMIC,
        [
            "EXO65 Stage 2 (0.6 nozzle)",
            "Normal speed (Stage 2) - 0.20mm",
            VOLUMIC_FILAMENT,
        ],
        false,
    )
    .unwrap();
}

#[test]
fn inherited_system_process_trims_unused_speed_and_acceleration_columns() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let names = [
        "SH65 (0.4 nozzle)",
        "Normal speed - 0.15mm",
        VOLUMIC_FILAMENT,
    ];
    let stock = compare(&runner, "volumic-sh65", VOLUMIC, names, false);
    let distinct = compare(
        &runner,
        "volumic-sh65-oversized-speed",
        VOLUMIC,
        names,
        true,
    );
    assert!(
        stock.is_ok() && distinct.is_ok(),
        "stock: {stock:?}\ndistinct speed: {distinct:?}"
    );
}

#[test]
fn inherited_system_process_preserves_already_sized_columns() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        &runner,
        "meltingplot-mbl",
        "Meltingplot",
        [
            "Meltingplot MBL 136 1.2 nozzle",
            "0.56mm Optimal 1.2 nozzle @Meltingplot MBL",
            "Meltingplot PLA",
        ],
        false,
    )
    .unwrap();
}

fn compare(
    runner: &OrcaRunner,
    case: &str,
    vendor: &str,
    names: [&str; 3],
    oversized_speed: bool,
) -> Result<(), String> {
    let root = runner.work_dir().join(case);
    let profiles = root.join("profiles");
    fs::create_dir_all(&profiles).unwrap();
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/loaded-system-process-width");
    let provenance_bytes = fs::read(fixture.join("provenance.json")).unwrap();
    let provenance: Value = serde_json::from_slice(&provenance_bytes).unwrap();
    let input = fs::read(fixture.join(INPUT)).unwrap();
    assert_eq!(
        raw_digest(&input),
        provenance["model_sha256"].as_str().unwrap()
    );
    let model = root.join(INPUT);
    fs::write(&model, &input).unwrap();
    let sources = stage_profiles(
        &repo.join("OrcaSlicer/resources/profiles"),
        &profiles,
        vendor,
        oversized_speed,
    );
    let paths = ["machine", "process", "filament"]
        .into_iter()
        .zip(names)
        .map(|(kind, name)| {
            profiles
                .join(vendor)
                .join(kind)
                .join(format!("{name}.json"))
        })
        .collect::<Vec<_>>();
    let texts = paths
        .iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .collect::<Vec<_>>();
    for text in &texts {
        let fields: Value = serde_json::from_str(text).unwrap();
        assert_eq!(fields["from"], "system");
        assert!(!fields["inherits"].as_str().unwrap().is_empty());
    }
    let args = [
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!("{};{}", paths[0].display(), paths[1].display()),
        "--load-filaments".to_owned(),
        paths[2].to_str().unwrap().to_owned(),
        model.to_str().unwrap().to_owned(),
    ];
    let native = run(runner.bin(), &args, &root.join("native"));
    let cli = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &args,
        &root.join("cli"),
    );
    let identities = paths
        .iter()
        .map(|path| source_identity(path))
        .collect::<Vec<_>>();
    let [machine, process, filament] = std::array::from_fn(|index| LoadSettingsFile {
        label: paths[index].to_str().unwrap(),
        json: &texts[index],
        source_identity: Some(&identities[index]),
    });
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::slice_with_load_settings(
            &input,
            LoadSettingsSliceRequest {
                filename: INPUT,
                catalog_json: None,
                loaded_sources: Some(&sources),
                uptodate: false,
                settings: &[machine, process],
                filaments: &[filament],
                plate: None,
                overrides: &ConfigOverrides::default(),
                placement: Placement::Center,
                orient: false,
                sliced_plate: &mut SlicedPlate::default(),
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("public load-settings API failed at {root:?}: {error}"));
    fs::write(root.join("api.gcode"), &api).unwrap();
    let api_result = crate::golden::compare_ordered_bytes_generator_only(&native, &api);
    let cli_result = crate::golden::compare_ordered_bytes_generator_only(&native, &cli);
    let native_text = std::str::from_utf8(&native).unwrap();
    let native_speed = native_text
        .lines()
        .find(|line| line.starts_with("; bridge_speed = "));
    write_json(
        &root.join("comparison.json"),
        &json!({
            "case": case, "model_sha256": raw_digest(&input),
            "provenance_sha256": raw_digest(&provenance_bytes),
            "settings": paths, "settings_sha256": texts.iter().map(|text| raw_digest(text.as_bytes())).collect::<Vec<_>>(),
            "native_sha256": raw_digest(&native), "api_sha256": raw_digest(&api), "cli_sha256": raw_digest(&cli),
            "native_bridge_speed": native_speed, "api_cli_raw_equal": api == cli,
            "api_comparison": api_result, "cli_comparison": cli_result,
        }),
    );
    assert!(
        api == cli,
        "public API and CLI raw streams differ at {root:?}"
    );
    assert_eq!(
        api_result, cli_result,
        "both public paths must match Native"
    );
    if oversized_speed {
        assert_eq!(
            native_speed,
            Some("; bridge_speed = 100"),
            "Native keeps the first authored speed"
        );
    }
    api_result.map_err(|error| format!("{root:?}: {error}"))
}

fn run(bin: &Path, args: &[String], work: &Path) -> Vec<u8> {
    fs::create_dir_all(work.join("out")).unwrap();
    stages::run_exact_with_env(bin, args.iter().cloned(), &[], stages::Stage::Slice, work)
        .unwrap_or_else(|error| panic!("slice failed at {work:?}: {error}"));
    fs::read(work.join("out/plate_1.gcode")).unwrap()
}

fn source_identity(path: &Path) -> SourceIdentity {
    SourceIdentity::from_host_bytes(
        fs::canonicalize(path)
            .unwrap()
            .as_os_str()
            .as_encoded_bytes(),
    )
}

fn stage_profiles(
    stock: &Path,
    profiles: &Path,
    vendor: &str,
    oversized_speed: bool,
) -> LoadedPresetSources {
    let mut sources = LoadedPresetSources::new();
    for id in ["OrcaFilamentLibrary", vendor] {
        let index = format!("{id}.json");
        let index_bytes = fs::read(stock.join(&index)).unwrap();
        fs::write(profiles.join(index), &index_bytes).unwrap();
        let manifest = VendorManifest::parse(id, &index_bytes).unwrap();
        let files = manifest
            .sub_paths()
            .map(|relative| {
                let mut bytes = fs::read(stock.join(id).join(relative)).unwrap();
                if oversized_speed && id == VOLUMIC && relative == VOLUMIC_PARENT {
                    let mut parent: Value = serde_json::from_slice(&bytes).unwrap();
                    assert_eq!(parent["bridge_speed"], "100");
                    parent["bridge_speed"] = json!(["100", "110"]);
                    bytes = serde_json::to_vec_pretty(&parent).unwrap();
                }
                let staged = profiles.join(id).join(relative);
                fs::create_dir_all(staged.parent().unwrap()).unwrap();
                fs::write(&staged, &bytes).unwrap();
                (relative.to_owned(), bytes, source_identity(&staged))
            })
            .collect::<Vec<_>>();
        sources
            .add_vendor_manifest(
                manifest,
                files.iter().map(|(name, bytes, identity)| {
                    (name.as_str(), bytes.as_slice(), identity.clone())
                }),
            )
            .unwrap();
    }
    sources
}
