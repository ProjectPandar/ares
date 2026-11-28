//! Runtime `Model::read_from_archive` observations; never a checked-in oracle.
use super::super::{command, stages::FailureKind};
use super::{OrcaRunner, Stage, StageError, cache_identity, fs, io, lock, publish, stages};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

const PIN: &str = "345efec64c7b95a05ce5cf96df0dde66a158835c";
const SCHEMA: &str = "three-mf-import-v1";
const OUTPUTS: [&str; 5] = [
    "observation.json",
    "command.json",
    "status.json",
    "stdout.bin",
    "stderr.bin",
];

fn build_probe(work: &Path) -> Result<PathBuf, StageError> {
    static PROBE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    PROBE
        .get_or_init(|| {
            let stage = Stage::Initialization;
            let build = || -> Result<PathBuf, StageError> {
                let path = std::env::var_os("PATH").ok_or_else(|| io(stage, "PATH is missing"))?;
                let nix = std::env::split_paths(&path)
                    .map(|path| path.join("nix"))
                    .find(|path| path.is_file())
                    .ok_or_else(|| {
                        io(
                            stage,
                            "nix is required to build the archive import observer",
                        )
                    })?;
                let recipe =
                    super::super::repo_root().join("tools/chain-probe/three-mf-import.nix");
                let captured = command::run_recorded(
                    &nix,
                    [
                        "build".into(),
                        "--impure".into(),
                        "--no-link".into(),
                        "--print-out-paths".into(),
                        "--cores".into(),
                        "4".into(),
                        "--max-jobs".into(),
                        "1".into(),
                        "--file".into(),
                        recipe.to_string_lossy().into_owned(),
                    ],
                    &[],
                    command::Limits {
                        stage,
                        work,
                        timeout: Duration::from_secs(7200),
                    },
                )?;
                let output = stages::read(&captured.join("stdout.bin"), stage)?;
                let output = std::str::from_utf8(&output).map_err(|error| io(stage, error))?;
                let package = PathBuf::from(output.trim());
                let pin = stages::read(&package.join("share/three-mf-import/source-pin"), stage)?;
                if pin != format!("{PIN}\n").as_bytes() {
                    return Err(io(stage, "archive import observer source pin mismatch"));
                }
                let bin = package.join("bin/three-mf-import");
                bin.canonicalize().map_err(|error| io(stage, error))
            };
            build().map_err(|error| error.to_string())
        })
        .as_ref()
        .cloned()
        .map_err(|error| io(Stage::Initialization, error))
}

fn observation(directory: &Path, mask: u32) -> Result<Value, StageError> {
    let stage = Stage::Export;
    let value: Value =
        serde_json::from_slice(&stages::read(&directory.join("observation.json"), stage)?)
            .map_err(|error| io(stage, error))?;
    let status: Value =
        serde_json::from_slice(&stages::read(&directory.join("status.json"), stage)?)
            .map_err(|error| io(stage, error))?;
    let ok = value["ok"]
        .as_bool()
        .ok_or_else(|| io(stage, "observer has no boolean outcome"))?;
    if value["source_pin"] != PIN
        || value["entry"] != "Model::read_from_archive"
        || value["strategy_mask"] != mask
        || value["gui_policy_executed"] != false
        || status["code"] != if ok { 0 } else { 1 }
        || status["snapshot_incomplete"] != false
        || (!ok && !value["exception"].is_string())
    {
        return Err(io(
            stage,
            "archive import observer protocol/status mismatch",
        ));
    }
    Ok(value)
}

impl OrcaRunner {
    pub(crate) fn three_mf_import_reference(
        &self,
        input: &Path,
        mask: u32,
    ) -> Result<(Value, PathBuf), StageError> {
        let stage = Stage::Export;
        let bin = build_probe(&self.work)?;
        let package = bin.parent().unwrap().parent().unwrap();
        let resources = package.join("share/three-mf-import/resources");
        let input = input.canonicalize().map_err(|error| io(stage, error))?;
        let tooling = super::super::repo_root().join("tools/chain-probe");
        let components = json!({
            "schema": SCHEMA, "source_pin": PIN,
            "probe_path": bin, "probe_sha256": cache_identity::raw_digest(&stages::read(&bin, stage)?),
            "source_sha256": cache_identity::raw_digest(&stages::read(&tooling.join("three-mf-import.cpp"), stage)?),
            "recipe_sha256": cache_identity::raw_digest(&stages::read(&tooling.join("three-mf-import.nix"), stage)?),
            "resources": resources,
            "input_sha256": cache_identity::raw_digest(&stages::read(&input, stage)?),
            "input_name": input.file_name().unwrap().to_str().unwrap(),
            "mask": mask,
            "parallelism": std::thread::available_parallelism().map_err(|error| io(stage, error))?.get(),
            "locale": "C",
            "arguments": [format!("mask:{mask}"), "$INPUT", resources.to_str().unwrap().to_owned(), "$DATA", "$OUTPUT"],
            "isolation": "empty private HOME/XDG/data/cwd; resources from the immutable probe package"
        });
        let producer = self.producer()?;
        let request =
            cache_identity::digest(&[SCHEMA.as_bytes(), &serde_json::to_vec(&components).unwrap()]);
        let parent = self
            .cache
            .join("native-cache-v2")
            .join(&producer.digest)
            .join("three-mf-import");
        fs::create_dir_all(&parent).map_err(|error| io(stage, error))?;
        let entry = parent.join(&request);
        let _lock = lock(&entry.with_extension("lock"), stage)?;
        let hit = entry.exists();
        if !hit {
            let staging = tempfile::Builder::new()
                .prefix("three-mf-import-")
                .tempdir_in(&parent)
                .map_err(|error| io(stage, error))?;
            let execution = tempfile::Builder::new()
                .prefix("three-mf-import-command-")
                .tempdir_in(&self.work)
                .map_err(|error| io(stage, error))?
                .keep();
            let data = execution.join("data");
            fs::create_dir(&data).map_err(|error| io(stage, error))?;
            let data_string = data.to_string_lossy();
            let captured = command::run_recorded(
                &bin,
                [
                    format!("mask:{mask}"),
                    input.to_string_lossy().into_owned(),
                    resources.to_string_lossy().into_owned(),
                    data_string.to_string(),
                    execution
                        .join("observation.json")
                        .to_string_lossy()
                        .into_owned(),
                ],
                &[
                    ("LC_ALL", "C"),
                    ("HOME", &data_string),
                    ("XDG_CONFIG_HOME", &data_string),
                    ("XDG_CACHE_HOME", &data_string),
                ],
                command::Limits {
                    stage,
                    work: &execution,
                    timeout: Duration::from_secs(300),
                },
            );
            let captured = match captured {
                Ok(directory) => directory,
                Err(error)
                    if error.kind == FailureKind::Process
                        && error
                            .captured
                            .as_ref()
                            .is_some_and(|captured| captured.code == Some(1)) =>
                {
                    error.evidence.unwrap()
                }
                Err(error) => return Err(error),
            };
            let mut hashes = serde_json::Map::new();
            for name in OUTPUTS {
                let source = match name {
                    "observation.json" => &execution,
                    _ => &captured,
                };
                fs::copy(source.join(name), staging.path().join(name))
                    .map_err(|error| io(stage, error))?;
                let bytes = stages::read(&staging.path().join(name), stage)?;
                hashes.insert(name.into(), cache_identity::raw_digest(&bytes).into());
            }
            observation(staging.path(), mask)?;
            let receipt = json!({"schema": SCHEMA, "request": request, "components": components,
                "producer": producer.receipt, "outputs": hashes, "command_work": execution});
            fs::write(
                staging.path().join("receipt.json"),
                serde_json::to_vec_pretty(&receipt).unwrap(),
            )
            .map_err(|error| io(stage, error))?;
            publish(staging.keep(), &entry, stage)?;
        }
        let receipt: Value =
            serde_json::from_slice(&stages::read(&entry.join("receipt.json"), stage)?)
                .map_err(|error| io(stage, error))?;
        if receipt["schema"] != SCHEMA
            || receipt["request"] != request
            || receipt["components"] != components
            || receipt["producer"]["components"] != producer.receipt["components"]
        {
            return Err(io(stage, "archive import cache request/producer mismatch"));
        }
        for name in OUTPUTS {
            let bytes = stages::read(&entry.join(name), stage)?;
            if receipt["outputs"][name] != cache_identity::raw_digest(&bytes) {
                return Err(io(
                    stage,
                    format!("archive import cache output mismatch: {name}"),
                ));
            }
        }
        let value = observation(&entry, mask)?;
        let artifact = tempfile::Builder::new()
            .prefix("three-mf-import-")
            .tempdir_in(&self.work)
            .map_err(|error| io(stage, error))?
            .keep();
        for name in OUTPUTS.into_iter().chain(["receipt.json"]) {
            fs::copy(entry.join(name), artifact.join(name)).map_err(|error| io(stage, error))?;
        }
        fs::write(artifact.join("cache.json"), serde_json::to_vec_pretty(&json!({
            "schema": SCHEMA, "entry": entry, "outcome": if hit { "hit" } else { "miss" }, "request": request,
        })).unwrap()).map_err(|error| io(stage, error))?;
        Ok((value, artifact))
    }
}
