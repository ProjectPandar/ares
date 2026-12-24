use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use md5::{Digest, Md5};
use serde_json::{Value, json};

use crate::runner::{OrcaRunner, repo_root};
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
};

pub(super) struct Inputs {
    pub(super) root: PathBuf,
    pub(super) filaments: [PathBuf; 3],
    pub(super) variant: PathBuf,
    pub(super) colour: PathBuf,
    pub(super) map: PathBuf,
    pub(super) flush: PathBuf,
    pub(super) one_used: PathBuf,
    pub(super) sliced: PathBuf,
    pub(super) non_bambu: PathBuf,
    pub(super) bambu: PathBuf,
    pub(super) plain: PathBuf,
    pub(super) creality: String,
    pub(super) bambu_settings: String,
}

impl Inputs {
    pub(super) fn new() -> Option<Self> {
        let root = tempfile::Builder::new()
            .prefix("more-filament-files-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .ok()?
            .keep();
        let inputs = root.join("inputs");
        fs::create_dir(&inputs).unwrap();
        let repo = repo_root();
        let base: Value = serde_json::from_slice(
            &fs::read(repo.join("tests/parity/direct-stl-process-compatibility/filament.json"))
                .unwrap(),
        )
        .unwrap();
        let make = |name: &str, edits: &[(&str, Value)]| {
            let mut value = base.clone();
            value["name"] = json!(name);
            for (key, edit) in edits {
                value[*key] = edit.clone();
            }
            let path = inputs.join(format!("{}.json", name.replace(' ', "-")));
            fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
            path
        };
        let filaments = [
            make(
                "Synthetic filament A",
                &[
                    ("filament_id", json!("CLI_A")),
                    ("nozzle_temperature", json!(["210"])),
                ],
            ),
            make(
                "Synthetic filament B",
                &[
                    ("filament_id", json!("CLI_B")),
                    ("nozzle_temperature", json!(["220"])),
                ],
            ),
            make(
                "Synthetic filament C",
                &[
                    ("filament_id", json!("CLI_C")),
                    ("nozzle_temperature", json!(["230"])),
                ],
            ),
        ];
        let variant = make(
            "Synthetic variant",
            &[
                ("filament_id", json!("CLI_V")),
                ("nozzle_temperature", json!(["231"])),
                (
                    "filament_extruder_variant",
                    json!(["Direct Drive High Flow"]),
                ),
            ],
        );
        let colour = make(
            "Synthetic colour",
            &[
                ("filament_id", json!("CLI_C2")),
                ("nozzle_temperature", json!(["233"])),
                ("filament_colour", json!(["#123456"])),
            ],
        );
        let map = make(
            "Synthetic map",
            &[
                ("filament_id", json!("CLI_M")),
                ("nozzle_temperature", json!(["234"])),
                ("filament_map", json!(["2"])),
            ],
        );
        let flush = make(
            "Synthetic flush",
            &[
                ("filament_id", json!("CLI_F")),
                ("nozzle_temperature", json!(["235"])),
                ("flush_volumes_matrix", json!(["99"])),
            ],
        );
        let non_bambu = repo.join("tests/parity/bbl-layer-object-labels/non-bbl.3mf");
        let bambu = repo.join("tests/parity/type1-compacted-exit/x1c-two-slots.3mf");
        let plain = repo.join("tests/parity/export-stl-plain-raw/plain.3mf");
        let one_used = inputs.join("one-used.3mf");
        rewrite(&non_bambu, &one_used, |name, bytes| {
            if name == "Metadata/model_settings.config" {
                *bytes = String::from_utf8(bytes.clone())
                    .unwrap()
                    .replace(
                        "key=\"extruder\" value=\"2\"",
                        "key=\"extruder\" value=\"1\"",
                    )
                    .into_bytes();
            }
        });
        let sliced = inputs.join("sliced.3mf");
        let gcode = b"; saved gcode\nG1 X1 Y1\n";
        let original = fs::read(&bambu).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(original)).unwrap();
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            writer
                .start_file(
                    entry.name(),
                    zip::write::SimpleFileOptions::default()
                        .compression_method(entry.compression()),
                )
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        for (name, bytes) in [
            ("Metadata/plate_1.gcode", gcode.as_slice()),
            (
                "Metadata/plate_1.gcode.md5",
                format!("{:x}", Md5::digest(gcode)).as_bytes(),
            ),
        ] {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        fs::write(&sliced, writer.finish().unwrap().into_inner()).unwrap();
        let creality = format!(
            "{};{}",
            repo.join("tests/parity/validation/load-settings-3mf/machine.json")
                .display(),
            repo.join("tests/parity/validation/load-settings-3mf/process.json")
                .display()
        );
        let bambu_settings = format!(
            "{};{}",
            repo.join("tests/parity/cli-explicit-machine-limits/machine.json")
                .display(),
            repo.join("tests/parity/cli-explicit-machine-limits/process.json")
                .display()
        );
        Some(Self {
            root,
            filaments,
            variant,
            colour,
            map,
            flush,
            one_used,
            sliced,
            non_bambu,
            bambu,
            plain,
            creality,
            bambu_settings,
        })
    }
    pub(super) fn more(&self) -> String {
        self.list(&self.filaments)
    }
    pub(super) fn list(&self, files: &[PathBuf]) -> String {
        files
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(";")
    }
    pub(super) fn gap(&self) -> String {
        format!(
            "{};;{}",
            self.filaments[0].display(),
            self.filaments[2].display()
        )
    }
}

fn rewrite(source: &Path, target: &Path, mut edit: impl FnMut(&str, &mut Vec<u8>)) {
    let mut archive = zip::ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        edit(entry.name(), &mut bytes);
        writer
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    fs::write(target, writer.finish().unwrap().into_inner()).unwrap();
}

type Files = BTreeMap<String, Vec<u8>>;
pub(super) struct Outcome {
    pub(super) code: Option<i32>,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
    pub(super) files: Files,
}

pub(super) fn run(binary: &Path, cwd: &Path, args: &[String]) -> Outcome {
    let out = cwd.join("out");
    fs::create_dir_all(&out).unwrap();
    let output = Command::new(binary)
        .current_dir(cwd)
        .args(["--debug", "0"])
        .args(args)
        .output()
        .unwrap();
    let mut files = Files::new();
    fn walk(root: &Path, dir: &Path, files: &mut Files) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    walk(cwd, cwd, &mut files);
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

pub(super) fn normalize_3mf(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut body = Vec::new();
        member.read_to_end(&mut body).unwrap();
        if member.name().ends_with(".gcode.md5") {
            body.clear();
        } else if member.name().ends_with(".gcode") {
            body = body
                .split(|&byte| byte == b'\n')
                .filter(|line| !line.windows(13).any(|window| window == b"generated by "))
                .collect::<Vec<_>>()
                .join(&b"\n"[..]);
        } else if member.name() == "Metadata/model_settings.config" {
            let text = String::from_utf8(body).unwrap();
            let mut objects = Vec::new();
            let mut open = 0;
            let mut chunks = Vec::new();
            while let Some(at) = text[open..].find("<object ") {
                let start = open + at;
                chunks.push(text[open..start].to_owned());
                let end = text[start..].find("</object>").unwrap() + start + "</object>".len();
                objects.push(text[start..end].to_owned());
                open = end;
            }
            chunks.push(text[open..].to_owned());
            objects.sort();
            let mut out = chunks.remove(0);
            for (index, object) in objects.into_iter().enumerate() {
                out.push_str(&object);
                out.push_str(&chunks[index]);
            }
            body = out.into_bytes();
        } else if member.name().ends_with(".json")
            && let Ok(mut value) = serde_json::from_slice::<Value>(&body)
            && let Some(map) = value.as_object_mut()
        {
            map.retain(|key, _| !key.contains("time"));
            body = serde_json::to_vec(&value).unwrap();
        }
        members.push((member.name().to_owned(), body));
    }
    members.sort_by(|left, right| left.0.cmp(&right.0));
    members
}

pub(super) fn compare(label: &str, root: &Path, native: &Outcome, ares: &Outcome) {
    assert_eq!(ares.code, native.code, "{label}: exit {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr {root:?}");
    assert_eq!(
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>(),
        "{label}: files {root:?}"
    );
    for (name, expected) in &native.files {
        let actual = &ares.files[name];
        if name.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(actual),
                result_comparison_bytes(expected),
                "{label}: {name} {root:?}"
            );
        } else if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(expected, actual)
                .unwrap_or_else(|error| panic!("{label}: {name}: {root:?}: {error}"));
        } else if name.ends_with(".3mf") {
            assert_eq!(
                normalize_3mf(actual),
                normalize_3mf(expected),
                "{label}: {name} {root:?}"
            );
        } else {
            assert_eq!(actual, expected, "{label}: {name} {root:?}");
        }
    }
}

pub(super) fn check(runner: &OrcaRunner, inputs: &Inputs, label: &str, args: &[String]) {
    let native_dir = inputs.root.join(label).join("native");
    let ares_dir = inputs.root.join(label).join("ares");
    let native = run(runner.bin(), &native_dir, args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir, args);
    compare(label, &inputs.root, &native, &ares);
}

pub(super) fn slice(input: &Path, filaments: &str) -> Vec<String> {
    vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-filaments".into(),
        filaments.into(),
        input.display().to_string(),
    ]
}
