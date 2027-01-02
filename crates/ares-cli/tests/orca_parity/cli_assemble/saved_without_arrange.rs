//! `--assemble --export-3mf` of saved projects without `--arrange 1`
//! (`OrcaSlicer.cpp:4911-4935,6375-6405,7340-7405`): Ares keeps only plate
//! records whose object and instance exist in the written model.

use std::{collections::BTreeMap, ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_no_check::run, export_3mf::compare_archive_members},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const FIXTURES: [&str; 4] = [
    "bbl-layer-object-labels/two-object.3mf",
    "object-layer-profiles/modifier.3mf",
    "saved-nonordinary-volumes/modifier.3mf",
    "saved-affine-instances/rotated-duplicate.3mf",
];

#[test]
fn assemble_saved_without_arrange_writes_live_plate_records_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for fixture in FIXTURES {
        let root = tempfile::Builder::new()
            .prefix("assemble-saved-live-records-")
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let name = Path::new(fixture).file_name().unwrap();
        let argv: Vec<OsString> = [
            "--assemble",
            "--export-3mf",
            "out.3mf",
            name.to_str().unwrap(),
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        let native = run_fixture(runner.bin(), &root, "native", fixture, &argv);
        let ares = run_fixture(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root,
            "ares",
            fixture,
            &argv,
        );
        assert_eq!(ares.status.code(), native.status.code(), "{fixture}: exit");
        assert_eq!(ares.stdout, native.stdout, "{fixture}: stdout");
        assert_eq!(ares.stderr, native.stderr, "{fixture}: stderr");
        let native_cwd = root.join("native/cwd");
        let ares_cwd = root.join("ares/cwd");
        let native_report = fs::read(native_cwd.join("result.json")).unwrap();
        let ares_report = fs::read(ares_cwd.join("result.json")).unwrap();
        assert!(
            result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
            "{fixture}: result.json"
        );
        let native_3mf = fs::read(native_cwd.join("out.3mf")).unwrap();
        let ares_3mf = fs::read(ares_cwd.join("out.3mf")).unwrap();
        let native_members = archive_members(&native_3mf);
        let ares_members = archive_members(&ares_3mf);
        let mut expected = Vec::with_capacity(native_members.len());
        for (name, bytes) in native_members {
            if name == "Metadata/model_settings.config" {
                expected.push((name, filter_dead_instances(&bytes, &native_3mf)));
            } else {
                expected.push((name, bytes));
            }
        }
        let actual: Vec<_> = ares_members.into_iter().collect();
        compare_archive_members(&expected, &actual, &ares_cwd.join("out.3mf"));
    }
}

#[test]
fn assemble_saved_without_arrange_missing_output_parent_logs_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = FIXTURES[0];
    let root = tempfile::Builder::new()
        .prefix("assemble-saved-missing-parent-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let name = Path::new(fixture).file_name().unwrap();
    let argv: Vec<OsString> = [
        "--assemble",
        "--export-3mf",
        "missing_parent/model.3mf",
        name.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let native = run_fixture(runner.bin(), &root, "native", fixture, &argv);
    let ares = run_fixture(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        fixture,
        &argv,
    );
    assert_eq!(native.status.code(), Some(243), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -13, exit...\n",
        "{root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(
        native.stderr, b"Project export to missing_parent/model.3mf failed\n",
        "{root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native_log = log_lines(&native_cwd.join("00000.log"));
    let ares_log = log_lines(&ares_cwd.join("00000.log"));
    assert_eq!(ares_log, native_log, "{root:?}");
    assert!(
        ares_log
            .iter()
            .any(|line| line == "_save_model_to_file:6460, Unable to open the file")
    );
    assert!(
        ares_log
            .iter()
            .any(|line| line == "Unable to open the filemissing_parent/model.3mf.tmp")
    );
    assert!(!ares_cwd.join("missing_parent/model.3mf").exists());
}

fn run_fixture(
    bin: &Path,
    root: &Path,
    engine: &str,
    fixture: &str,
    argv: &[OsString],
) -> std::process::Output {
    let cwd = root.join("cwd");
    let name = Path::new(fixture).file_name().unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(
        repo_root().join("tests/parity").join(fixture),
        cwd.join(name),
    )
    .unwrap();
    run(bin, root, engine, argv)
}

fn archive_members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
            (name, data)
        })
        .collect()
}

fn filter_dead_instances(model_settings: &[u8], archive_bytes: &[u8]) -> Vec<u8> {
    let members = archive_members(archive_bytes);
    let model = String::from_utf8(members["3D/3dmodel.model"].clone()).unwrap();
    let mut counts = BTreeMap::new();
    let mut rest = model.as_str();
    while let Some(position) = rest.find("<item ") {
        rest = &rest[position + 6..];
        let end = rest.find('>').unwrap();
        let tag = &rest[..end];
        if let Some(value) = attribute(tag, "objectid") {
            *counts.entry(value.to_owned()).or_insert(0usize) += 1;
        }
    }
    let text = String::from_utf8(model_settings.to_vec()).unwrap();
    let mut output = String::new();
    let mut rest = text.as_str();
    while let Some(position) = rest.find("    <model_instance>") {
        output.push_str(&rest[..position]);
        let block_rest = &rest[position..];
        let mut end =
            block_rest.find("    </model_instance>").unwrap() + "    </model_instance>".len();
        if block_rest[end..].starts_with('\n') {
            end += 1;
        }
        let (block, remaining) = block_rest.split_at(end);
        let object_id = block_metadata(block, "object_id");
        let instance_id: usize = block_metadata(block, "instance_id").parse().unwrap();
        let live = counts
            .get(object_id)
            .is_some_and(|&count| instance_id < count);
        if live {
            output.push_str(block);
        }
        rest = remaining;
    }
    output.push_str(rest);
    output.into_bytes()
}

fn block_metadata<'a>(block: &'a str, key: &str) -> &'a str {
    let marker = format!("key=\"{key}\" value=\"");
    let start = block.find(&marker).unwrap() + marker.len();
    let end = start + block[start..].find('"').unwrap();
    &block[start..end]
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("{name}=\"");
    let start = tag.find(&marker)? + marker.len();
    let end = start + tag[start..].find('"')?;
    Some(&tag[start..end])
}

fn log_lines(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|line| {
            !line.contains("glfw")
                && !line.contains("GLFW")
                && !line.contains("OpenGL")
                && !line.contains("error_code 65550")
        })
        .map(str::to_owned)
        .collect()
}
