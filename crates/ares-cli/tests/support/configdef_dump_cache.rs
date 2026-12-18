use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::Value;
use sha2::{Digest, Sha256};

const EXPECTED_ORCA_HEAD: &str = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

fn sha256_hex(digest: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = [0u8; 64];
    for (i, &byte) in digest.iter().enumerate() {
        out[i * 2] = HEX[(byte >> 4) as usize];
        out[i * 2 + 1] = HEX[(byte & 0x0f) as usize];
    }
    String::from_utf8(out.to_vec()).unwrap()
}

fn assert_orca_head(repo: &Path) {
    let orca = repo.join("OrcaSlicer");
    if let Ok(head) = fs::read_to_string(orca.join(".git/HEAD")) {
        let trimmed = head.trim();
        if trimmed.len() == 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            assert_eq!(trimmed, EXPECTED_ORCA_HEAD);
            return;
        }
    }
    let source = Command::new("git")
        .arg("-C")
        .arg(orca)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(source.status.success());
    assert_eq!(
        String::from_utf8(source.stdout).unwrap().trim(),
        EXPECTED_ORCA_HEAD
    );
}

fn hash_path(hasher: &mut Sha256, label: &str, path: &Path) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    hasher.update(label.as_bytes());
    hasher.update([0]);
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(&bytes);
}

fn inputs_sha256(repo: &Path) -> String {
    let mut hasher = Sha256::new();
    hash_path(
        &mut hasher,
        "scripts/gen-configdef.mjs",
        &repo.join("scripts/gen-configdef.mjs"),
    );

    let mut script_files: Vec<_> = fs::read_dir(repo.join("scripts/gen-configdef"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect();
    script_files.sort();
    for path in script_files {
        let name = path.file_name().unwrap().to_string_lossy();
        hash_path(&mut hasher, &format!("scripts/gen-configdef/{name}"), &path);
    }

    for rel in [
        "OrcaSlicer/src/OrcaSlicer.cpp",
        "OrcaSlicer/src/libslic3r/PrintConfig.cpp",
        "OrcaSlicer/src/libslic3r/MaterialType.cpp",
        "OrcaSlicer/src/libslic3r/Preset.cpp",
    ] {
        hash_path(&mut hasher, rel, &repo.join(rel));
    }

    let mut headers: Vec<_> = fs::read_dir(repo.join("OrcaSlicer/src/libslic3r"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "hpp"))
        .collect();
    headers.sort();
    for path in headers {
        let name = path.file_name().unwrap().to_string_lossy();
        hash_path(
            &mut hasher,
            &format!("OrcaSlicer/src/libslic3r/{name}"),
            &path,
        );
    }

    sha256_hex(&hasher.finalize())
}

fn write_atomic(cache_dir: &Path, target: &Path, bytes: &[u8]) {
    if let Ok(mut tmp) = tempfile::NamedTempFile::new_in(cache_dir)
        && tmp.write_all(bytes).is_ok()
    {
        let tmp_path = tmp.into_temp_path();
        if fs::rename(&tmp_path, target).is_ok() {
            let _ = tmp_path.keep();
        }
    }
}

#[cfg(unix)]
fn lock_exclusive(file: &fs::File) {
    use std::os::unix::io::AsRawFd;

    let fd = file.as_raw_fd();
    loop {
        // SAFETY: `fd` is a valid open file descriptor for the lifetime of `file`.
        let rc = unsafe { libc::flock(fd, libc::LOCK_EX) };
        if rc == 0 {
            break;
        }
        let err = std::io::Error::last_os_error();
        assert_eq!(err.raw_os_error(), Some(libc::EINTR), "flock failed: {err}");
    }
}

#[cfg(not(unix))]
fn lock_exclusive(_file: &fs::File) {}

fn load_or_run_dump(repo: &Path, artifacts: &Path) -> (Vec<u8>, Vec<u8>, Value) {
    let key = inputs_sha256(repo);
    let cache_dir = std::env::temp_dir().join("ares-configdef-dump-v1");
    let stdout_cache = cache_dir.join(format!("{key}.json"));
    let stderr_cache = cache_dir.join(format!("{key}.stderr"));

    if let Ok(stdout) = fs::read(&stdout_cache)
        && let Ok(parsed) = serde_json::from_slice::<Value>(&stdout)
    {
        let stderr = fs::read(&stderr_cache).unwrap_or_default();
        return (stdout, stderr, parsed);
    }

    fs::create_dir_all(&cache_dir).unwrap();
    let lock_file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(cache_dir.join(format!("{key}.lock")))
        .unwrap();
    lock_exclusive(&lock_file);

    if let Ok(stdout) = fs::read(&stdout_cache)
        && let Ok(parsed) = serde_json::from_slice::<Value>(&stdout)
    {
        let stderr = fs::read(&stderr_cache).unwrap_or_default();
        return (stdout, stderr, parsed);
    }

    // `gen-configdef.mjs --dump` calls `console.log(...); process.exit(0);`.
    // Redirecting stdout to a regular file (instead of a pipe) keeps Node's
    // stdout synchronous so `process.exit(0)` never truncates buffered writes.
    let tmp_stdout = tempfile::NamedTempFile::new_in(&cache_dir).unwrap();
    let stdout_file = tmp_stdout.reopen().unwrap();
    let result = Command::new("node")
        .arg(repo.join("scripts/gen-configdef.mjs"))
        .arg("--dump")
        .stdout(Stdio::from(stdout_file))
        .output()
        .unwrap();
    let stdout = fs::read(tmp_stdout.path()).unwrap();
    if !result.status.success() {
        fs::write(artifacts.join("generated-configdef.json"), &stdout).unwrap();
        fs::write(artifacts.join("generator-stderr.log"), &result.stderr).unwrap();
        panic!("gen-configdef --dump failed: {:?}", result.status);
    }
    let parsed: Value = serde_json::from_slice(&stdout).unwrap();
    write_atomic(&cache_dir, &stderr_cache, &result.stderr);
    let tmp_path = tmp_stdout.into_temp_path();
    if fs::rename(&tmp_path, &stdout_cache).is_ok() {
        let _ = tmp_path.keep();
    }
    (stdout, result.stderr, parsed)
}

pub fn load_configdef_and_public(
    repo: &Path,
    artifacts: &Path,
) -> (&'static Value, &'static Value) {
    assert_orca_head(repo);
    static DUMP: OnceLock<(Vec<u8>, Vec<u8>, Value)> = OnceLock::new();
    let (stdout, stderr, expected) = DUMP.get_or_init(|| load_or_run_dump(repo, artifacts));
    fs::write(artifacts.join("generated-configdef.json"), stdout).unwrap();
    fs::write(artifacts.join("generator-stderr.log"), stderr).unwrap();

    let public_bytes = ares_core::print_config_def_json();
    fs::write(artifacts.join("public-metadata.json"), public_bytes).unwrap();
    static PUBLIC: OnceLock<Value> = OnceLock::new();
    let actual = PUBLIC.get_or_init(|| serde_json::from_slice(public_bytes).unwrap());
    (expected, actual)
}
