#[path = "command_cache/producer.rs"]
mod producer;
#[path = "command_cache/profile.rs"]
mod profile;
use profile::{Profile, timed};

#[path = "command_cache/request.rs"]
mod request;
#[path = "command_cache/storage.rs"]
mod storage;

use super::{
    cache_identity,
    command::{self, Limits},
    stages::{self, Captured, FailureKind, StageError},
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

pub(super) fn identify_producer(bin: &Path) -> Result<cache_identity::Producer, StageError> {
    producer::identify(bin)
}

pub(super) fn run(
    bin: &Path,
    args: Vec<String>,
    envs: &[(&str, &str)],
    limits: Limits<'_>,
) -> Result<(), StageError> {
    // Instrumented helpers have their own producer contracts and stay with their owning cache.
    let declared = std::env::var_os("ARES_ORCA_BIN").and_then(|path| fs::canonicalize(path).ok());
    if declared.as_deref() != fs::canonicalize(bin).ok().as_deref() || declared.is_none() {
        return command::run_exact(bin, args, envs, limits);
    }
    let started = Instant::now();
    let mut profile = Profile::default();
    let normalization = Instant::now();
    let request = request::normalize(&args, envs, limits.stage, limits.work, &mut profile);
    profile.normalize_us = normalization.elapsed().as_micros();
    let Some(mut request) = request else {
        trace(
            limits.work,
            json!({"outcome":"bypass-request","profile":profile}),
        );
        return command::run_exact(bin, args, envs, limits);
    };
    // Keep repeated same-thread requests live across work directories so double-replay checks stay genuine.
    if record_in_process_repeat(&request.digest)
        || (request.isolated_cwd && prior_request_digest(limits.work, &request.digest))
    {
        trace(
            limits.work,
            json!({"outcome":"bypass-repeat","request_digest":request.digest,"profile":profile}),
        );
        return command::run_exact(bin, args, envs, limits);
    }
    let producer = match timed(&mut profile.producer_us, || {
        producer::identify(bin).map(Arc::new)
    }) {
        Ok(producer) => producer,
        Err(error) => {
            trace(
                limits.work,
                json!({"outcome":"bypass-producer","detail":error.to_string()}),
            );
            return command::run_exact(bin, args, envs, limits);
        }
    };
    let root = std::env::var_os("ARES_ORCA_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| limits.work.to_owned());
    let parent = root
        .join("native-cache-v2")
        .join(&producer.digest)
        .join("command");
    let entry = parent.join(&request.digest);
    let lock = (|| -> std::io::Result<fs::File> {
        fs::create_dir_all(&parent)?;
        let lock = fs::File::create(entry.with_extension("lock"))?;
        lock.lock()?;
        Ok(lock)
    })();
    let Ok(_lock) = lock else {
        return command::run_exact(bin, args, envs, limits);
    };
    let isolated_dir = if request.isolated_cwd {
        let dir = tempfile::Builder::new()
            .prefix("cache-cwd-")
            .tempdir_in(limits.work)
            .map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?;
        for output in &mut request.outputs {
            if output.cwd {
                output.path = dir.path().to_owned();
            }
        }
        Some(dir)
    } else {
        None
    };
    if let Some((packet, captured)) = timed(&mut profile.verify_us, || {
        storage::load(&entry, &request, &producer.digest)
    }) && ((captured.code == Some(0) && packet.rejection.is_none())
        || (packet.rejection.is_some() && deterministic_rejection(&captured)))
        && timed(&mut profile.materialize_us, || {
            storage::materialize(&entry, &request, &packet, limits.work)
        })
        .map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?
    {
        let evidence = tempfile::Builder::new()
            .prefix("command-cache-hit-")
            .tempdir_in(limits.work)
            .map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?
            .keep();
        fs::write(evidence.join("command.json"), serde_json::to_vec_pretty(&json!({
            "binary":bin,"args":args,"stage":format!("{:?}",limits.stage),"set_environment":envs,
            "cwd":limits.work,"test_id":std::env::args().skip(1).find(|arg| arg.contains("::")),
            "cache_hit":true,"source":entry,"native_executed":false,
        })).unwrap()).map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?;
        trace(
            &evidence,
            json!({"outcome":"hit","producer_digest":producer.digest,"request_digest":request.digest,"elapsed_us":started.elapsed().as_micros(),"native_executed":false,"profile":profile,"producer_identity":producer.receipt["identity_profile"],"producer_identity_hit":producer.receipt["identity_cache_hit"]}),
        );
        return stages::finish(
            &evidence,
            limits.stage,
            packet
                .rejection
                .map(|detail| (FailureKind::Process, detail)),
            captured,
        );
    }
    let stage = limits.stage;
    let work = limits.work;
    let kept_cwd = isolated_dir.map(tempfile::TempDir::keep);
    let run_limits = Limits {
        stage,
        work: kept_cwd.as_deref().unwrap_or(work),
        timeout: limits.timeout,
    };
    let result = command::run_recorded(bin, args, envs, run_limits);
    let captured = match &result {
        Ok(directory) => read_capture(directory),
        Err(error) if error.kind == FailureKind::Process => error
            .captured
            .as_ref()
            .filter(|output| deterministic_rejection(output))
            .map(|output| Captured {
                code: output.code,
                status: output.status.clone(),
                stdout: output.stdout.clone(),
                stderr: output.stderr.clone(),
            }),
        Err(_) => None,
    };
    let mut publication = None;
    if let Some(captured) = captured {
        let publish = timed(&mut profile.publication_us, || -> std::io::Result<()> {
            let staging = tempfile::Builder::new()
                .prefix("command-")
                .tempdir_in(&parent)?;
            storage::store(
                staging.path(),
                &request,
                &producer.digest,
                &captured,
                result.as_ref().err().map(|error| error.detail.clone()),
            )?;
            if entry.exists() {
                fs::remove_dir_all(&entry)?;
            }
            fs::rename(staging.path(), &entry)
        });
        publication = Some(publish.err().map(|error| error.to_string()));
    }
    trace(
        work,
        json!({"outcome":"miss","stage":format!("{stage:?}"),"producer_digest":producer.digest,"request_digest":request.digest,
        "elapsed_us":started.elapsed().as_micros(),"native_executed":true,"publication":publication,"profile":profile,"producer_identity":producer.receipt["identity_profile"],"producer_identity_hit":producer.receipt["identity_cache_hit"]}),
    );
    result.map(|_| ())
}

fn read_capture(directory: &Path) -> Option<Captured> {
    let status: Value =
        serde_json::from_slice(&fs::read(directory.join("status.json")).ok()?).ok()?;
    Some(Captured {
        code: Some(status["code"].as_i64()? as i32),
        status: status["native_status"].as_str()?.into(),
        stdout: fs::read(directory.join("stdout.bin")).ok()?,
        stderr: fs::read(directory.join("stderr.bin")).ok()?,
    })
}

fn deterministic_rejection(captured: &Captured) -> bool {
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&captured.stdout),
        String::from_utf8_lossy(&captured.stderr)
    );
    let explicit = text
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(key, _)| key))
        .filter(|key| ares_core::option_definition(key).is_some());
    explicit
        .chain([
            "use_relative_e_distances",
            "printable_height",
            "layer_height",
            "initial_layer_print_height",
            "skin_infill_line_width",
            "skeleton_infill_line_width",
            "bridge_line_width",
            "timelapse_type",
        ])
        .any(|key| stages::attributable(captured, key))
}

fn seen_thread_requests() -> &'static Mutex<HashSet<(std::thread::ThreadId, String)>> {
    static SEEN: OnceLock<Mutex<HashSet<(std::thread::ThreadId, String)>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
}

fn record_in_process_repeat(digest: &str) -> bool {
    !seen_thread_requests()
        .lock()
        .unwrap()
        .insert((std::thread::current().id(), digest.to_owned()))
}

#[cfg(unix)]
pub(super) fn reset_thread_repeat_for_cache_test() {
    let thread = std::thread::current().id();
    seen_thread_requests()
        .lock()
        .unwrap()
        .retain(|(seen_thread, _)| *seen_thread != thread);
}

fn prior_request_digest(work: &Path, digest: &str) -> bool {
    let Ok(entries) = fs::read_dir(work) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path().join("cache.json");
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|trace| trace["request_digest"].as_str() == Some(digest))
    })
}

fn trace(work: &Path, value: Value) {
    if let Ok(directory) = tempfile::Builder::new()
        .prefix("cache-command-")
        .tempdir_in(work)
    {
        let _ = fs::write(
            directory.keep().join("cache.json"),
            serde_json::to_vec_pretty(&value).unwrap(),
        );
    }
}
