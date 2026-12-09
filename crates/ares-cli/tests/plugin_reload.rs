use std::{
    fmt::Write as _,
    fs,
    io::{BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

const CUBE: &[u8] = include_bytes!("../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const GUEST: &str = include_str!("plugin_reload/comment.wat");
const UUID: &str = "1c53a7e0-7ccf-4f59-9f05-3ee741486b16";
const WASM: &str = "module/guest.wasm";
const DECLARATION: &str = "config/guest.json";

fn selection(mode: u8) -> Value {
    json!({
        "plugins": json!(format!("Comment Tools;{UUID};append-comment")).to_string(),
        "slicing_pipeline_plugin": ["append-comment"],
        "print_plugin_config_overrides": json!([{
            "plugin_key": UUID,
            "capability": "append-comment",
            "capability_type": "slicing-pipeline",
            "plugin_version": "1.0.0",
            "cap_config": {"mode": mode},
        }]).to_string(),
    })
}

fn declaration() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "reference": {"name": "Comment Tools", "uuid": UUID, "capability": "append-comment"},
        "version": "1.0.0",
        "options": [{"key": "mode", "label": "Mode", "tooltip": "", "scope": "print",
                     "kind": {"type": "integer", "default": 2, "range": {"min": 1, "max": 8}}}],
    }))
    .unwrap()
}

fn guest(id: char) -> Vec<u8> {
    wat::parse_str(GUEST.replace("guest A", &format!("guest {id}"))).unwrap()
}

fn revision(wasm: &[u8], declaration: &[u8]) -> Value {
    let mut digest = Sha256::new();
    digest.update(b"ares-gcode-attachment-v1");
    for bytes in [wasm, declaration] {
        digest.update((bytes.len() as u64).to_be_bytes());
        digest.update(bytes);
    }
    let mut hex = String::new();
    for byte in digest.finalize() {
        write!(hex, "{byte:02x}").unwrap();
    }
    json!(hex)
}

fn atomic_replace(path: &Path, bytes: &[u8]) {
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    staged.write_all(bytes).unwrap();
    staged.persist(path).unwrap();
}

fn fixture() -> PathBuf {
    let target = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(target).unwrap();
    let directory = tempfile::Builder::new()
        .prefix("native-plugin-reload-")
        .tempdir_in(target)
        .unwrap()
        .keep();
    fs::create_dir(directory.join("module")).unwrap();
    fs::create_dir(directory.join("config")).unwrap();
    fs::write(directory.join("cube.3mf"), CUBE).unwrap();
    fs::write(directory.join(WASM), guest('A')).unwrap();
    fs::write(directory.join(DECLARATION), declaration()).unwrap();
    eprintln!("Outputs in {}", directory.display());
    directory
}

fn cli(directory: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ares"));
    command.current_dir(directory);
    command
}

fn one_shot(directory: &Path, output: &str, overrides: &Value, attached: bool) -> Vec<u8> {
    let mut command = cli(directory);
    command.args([
        "slice",
        "--plate",
        "1",
        "--resources-dir",
        ".",
        "-o",
        output,
        "--overrides",
        &overrides.to_string(),
        "cube.3mf",
    ]);
    if attached {
        command.args([
            "--ares-wasm-plugin",
            WASM,
            "--ares-plugin-declaration",
            DECLARATION,
        ]);
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(directory.join(output)).unwrap()
}

struct Session {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    events: fs::File,
    stderr: PathBuf,
}

impl Session {
    fn open(directory: &Path) -> Self {
        let stderr = directory.join("session.stderr");
        let mut process = cli(directory)
            .args([
                "ares-slice-session",
                "--plate",
                "1",
                "--resources-dir",
                ".",
                "--ares-wasm-plugin",
                WASM,
                "--ares-plugin-declaration",
                DECLARATION,
                "cube.3mf",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap();
        let mut session = Self {
            input: process.stdin.take().unwrap(),
            output: BufReader::new(process.stdout.take().unwrap()),
            process,
            events: fs::File::create(directory.join("session.jsonl")).unwrap(),
            stderr,
        };
        session.event("ready");
        session
    }

    fn send(&mut self, request: Value) {
        writeln!(self.input, "{request}").unwrap();
        self.input.flush().unwrap();
    }

    fn event(&mut self, name: &str) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        assert!(
            !line.is_empty(),
            "waiting for {name}: {}",
            fs::read_to_string(&self.stderr).unwrap()
        );
        self.events.write_all(line.as_bytes()).unwrap();
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["event"], name, "{line}");
        value
    }

    fn command(&mut self, request: Value, event: &str, revision: &Value) {
        self.send(request);
        assert_eq!(self.event(event)["pluginRevision"], *revision);
    }

    fn start(&mut self, output: &str, overrides: &Value) {
        self.send(json!({"command": "slice", "output": output, "overrides": overrides}));
    }

    fn started(&mut self, revision: &Value) {
        assert_eq!(self.event("slice-started")["pluginRevision"], *revision);
    }

    fn sliced(&mut self, revision: &Value, disposition: &str) {
        let event = self.event("sliced");
        assert_eq!(event["pluginRevision"], *revision);
        assert_eq!(event["pristineExport"], disposition);
    }

    fn slice(&mut self, output: &str, overrides: &Value, revision: &Value, disposition: &str) {
        self.start(output, overrides);
        self.started(revision);
        self.sliced(revision, disposition);
    }

    fn error(&mut self, revision: &Value, message: &str) {
        let event = self.event("error");
        assert_eq!(event["pluginRevision"], *revision);
        assert!(
            event["message"].as_str().unwrap().contains(message),
            "{event}"
        );
    }

    fn close(mut self) {
        self.send(json!({"command": "close"}));
        self.event("closed");
        let status = self.process.wait().unwrap();
        writeln!(self.events, "{}", json!({"exit": status.code()})).unwrap();
        assert!(status.success());
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn compare(directory: &Path, output: &str, overrides: &Value, comment: &str) {
    let reference = one_shot(
        directory,
        &format!("reference-{output}"),
        overrides,
        !comment.is_empty(),
    );
    assert!(reference.ends_with(comment.as_bytes()));
    assert!(
        fs::read(directory.join(output)).unwrap() == reference,
        "{output} differs from one-shot bytes"
    );
}

#[test]
fn captures_revision_and_reuses_export_across_native_file_replacements() {
    let dir = fixture();
    let declaration = declaration();
    let a = guest('A');
    let b = guest('B');
    let c = guest('C');
    assert_eq!(b.len(), c.len());
    let overrides = selection(7);
    let earlier = one_shot(&dir, "reference-a.gcode", &overrides, true);
    assert!(earlier.ends_with(b"\n; guest A mode 7\n"));
    let mut session = Session::open(&dir);
    session.start("a.gcode", &overrides);
    let a_revision = revision(&a, &declaration);
    session.started(&a_revision);
    atomic_replace(&dir.join(WASM), &b);
    session.sliced(&a_revision, "built");
    assert!(fs::read(dir.join("a.gcode")).unwrap() == earlier);

    session.slice("b.gcode", &overrides, &revision(&b, &declaration), "reused");
    compare(&dir, "b.gcode", &overrides, "\n; guest B mode 7\n");
    fs::write(dir.join(WASM), &c).unwrap();
    let c_revision = revision(&c, &declaration);
    session.slice("c.gcode", &overrides, &c_revision, "reused");
    compare(&dir, "c.gcode", &overrides, "\n; guest C mode 7\n");

    let updated = [declaration.as_slice(), b"\n"].concat();
    atomic_replace(&dir.join(DECLARATION), &updated);
    let updated_revision = revision(&c, &updated);
    session.slice("declaration.gcode", &overrides, &updated_revision, "reused");
    compare(
        &dir,
        "declaration.gcode",
        &overrides,
        "\n; guest C mode 7\n",
    );

    let mut changed = selection(8);
    session.slice("option.gcode", &changed, &updated_revision, "built");
    compare(&dir, "option.gcode", &changed, "\n; guest C mode 8\n");
    changed["layer_height"] = json!("0.24");
    session.slice(
        "different-height.gcode",
        &changed,
        &updated_revision,
        "built",
    );
    compare(
        &dir,
        "different-height.gcode",
        &changed,
        "\n; guest C mode 8\n",
    );

    session.command(json!({"command": "detach"}), "detached", &Value::Null);
    session.start("stale.gcode", &overrides);
    session.started(&Value::Null);
    session.error(&Value::Null, "is not attached");
    assert!(!dir.join("stale.gcode").exists());
    session.slice("unattached.gcode", &json!({}), &Value::Null, "built");
    compare(&dir, "unattached.gcode", &json!({}), "");
    session.slice(
        "unattached-repeat.gcode",
        &json!({}),
        &Value::Null,
        "reused",
    );
    compare(&dir, "unattached-repeat.gcode", &json!({}), "");
    session.close();
}

#[test]
fn failed_native_candidates_preserve_the_destination_and_repair_in_session() {
    let dir = fixture();
    let declaration = declaration();
    let a_revision = revision(&guest('A'), &declaration);
    let overrides = selection(7);
    let mut session = Session::open(&dir);
    session.slice("published.gcode", &overrides, &a_revision, "built");
    let published = fs::read(dir.join("published.gcode")).unwrap();

    fs::remove_file(dir.join(DECLARATION)).unwrap();
    session.start("absent.gcode", &overrides);
    session.error(&a_revision, "plugin file");
    assert!(!dir.join("absent.gcode").exists());
    atomic_replace(&dir.join(DECLARATION), b"not a declaration");
    session.start("published.gcode", &overrides);
    session.error(&a_revision, "declaration");
    assert!(fs::read(dir.join("published.gcode")).unwrap() == published);
    atomic_replace(&dir.join(DECLARATION), &declaration);
    session.slice("pair-repaired.gcode", &overrides, &a_revision, "reused");
    assert!(fs::read(dir.join("pair-repaired.gcode")).unwrap() == published);

    let trap = wat::parse_str(GUEST.replace("(local $mode i32)", "(local $mode i32) unreachable"))
        .unwrap();
    atomic_replace(&dir.join(WASM), &trap);
    let trap_revision = revision(&trap, &declaration);
    session.start("published.gcode", &overrides);
    session.started(&trap_revision);
    session.error(&trap_revision, "WASM plugin");
    assert!(fs::read(dir.join("published.gcode")).unwrap() == published);

    fs::create_dir(dir.join("repaired")).unwrap();
    let repaired = guest('B');
    fs::write(dir.join("repaired/guest.wasm"), &repaired).unwrap();
    session.command(
        json!({"command": "configure", "wasm": "repaired/guest.wasm", "declaration": DECLARATION}),
        "configured",
        &trap_revision,
    );
    session.slice(
        "repaired.gcode",
        &overrides,
        &revision(&repaired, &declaration),
        "reused",
    );
    assert!(
        fs::read(dir.join("repaired.gcode"))
            .unwrap()
            .ends_with(b"\n; guest B mode 7\n")
    );
    session.close();
}

#[cfg(target_os = "linux")]
#[path = "plugin_reload/capture.rs"]
mod capture;
#[path = "plugin_reload/detach.rs"]
mod detach;
