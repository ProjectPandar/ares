#![cfg(not(target_arch = "wasm32"))]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use ares_core::plugin::{CapabilityReference, PluginOption, PluginOptionKind, PluginOptionScope};
use ares_plugin_host::{
    PluginDeclaration, WatchedGCodeAttachment, load_gcode_plugin, load_js_plugin,
};
use serde_json::{Value, json};

const RUNNER: &[u8] =
    include_bytes!("../../../tools/gcode-js-runner/assets/ares-gcode-js-runner.wasm");

fn minimal_noop_wasm() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (memory (export "memory") 1)
            (func (export "ares_alloc_v1") (param i32) (result i32) i32.const 0)
            (func (export "ares_gcode_post_process_v1") (param i32 i32 i32 i32) (result i64)
                i64.const -1))"#,
    )
    .unwrap()
}

fn call_expansion_guest(helper_funcs: usize, calls_per_func: usize) -> Vec<u8> {
    let mut wat = String::from(
        r#"(module
            (memory (export "memory") 1)
            (func (export "ares_alloc_v1") (param i32) (result i32) i32.const 0)
            (func (export "ares_gcode_post_process_v1") (param i32 i32 i32 i32) (result i64)
                i64.const -1)
            (func $noop)"#,
    );
    for _ in 0..helper_funcs {
        wat.push_str("(func ");
        for _ in 0..calls_per_func {
            wat.push_str("call $noop ");
        }
        wat.push(')');
    }
    wat.push(')');
    wat::parse_str(&wat).unwrap()
}

fn declaration_json(options: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "reference": {
            "name": "Comment Tools",
            "uuid": "1c53a7e0-7ccf-4f59-9f05-3ee741486b16",
            "capability": "append-comment",
        },
        "version": "1.0.0",
        "options": options,
    }))
    .unwrap()
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "admission-hardening-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn metered_guest_expansion_exceeding_cap_is_rejected_before_compilation() {
    // 500 functions * 100 calls = 50,000 call ops (~103 KiB raw <= 1 MiB),
    // which expands > 2.5 MiB after per-call fuel and depth instrumentation.
    let wasm = call_expansion_guest(500, 100);
    assert!(wasm.len() < ares_plugin_host::MAX_MODULE_BYTES);
    let decl = PluginDeclaration::from_json(&declaration_json(json!([]))).unwrap();
    let error = load_gcode_plugin(&wasm, decl)
        .err()
        .expect("guest whose metered rewrite exceeds the cap must be rejected");
    assert!(
        error.to_string().contains("size limit"),
        "unexpected error: {error}"
    );
}

#[test]
fn invalid_declaration_options_are_rejected_at_load_for_wasm_and_js() {
    let wasm = minimal_noop_wasm();
    let invalid_cases = [
        (
            "duplicate key in same scope",
            json!([
                {"key": "mode", "scope": "print", "label": "A", "tooltip": "",
                 "kind": {"type": "integer", "default": 1, "range": {"min": 1, "max": 5}}},
                {"key": "mode", "scope": "print", "label": "B", "tooltip": "",
                 "kind": {"type": "boolean", "default": true}},
            ]),
        ),
        (
            "integer default outside range",
            json!([
                {"key": "mode", "scope": "print", "label": "Mode", "tooltip": "",
                 "kind": {"type": "integer", "default": 9, "range": {"min": 1, "max": 5}}},
            ]),
        ),
        (
            "integer inverted range",
            json!([
                {"key": "mode", "scope": "print", "label": "Mode", "tooltip": "",
                 "kind": {"type": "integer", "default": 3, "range": {"min": 5, "max": 1}}},
            ]),
        ),
        (
            "number default outside range",
            json!([
                {"key": "ratio", "scope": "filament", "label": "Ratio", "tooltip": "",
                 "kind": {"type": "number", "default": 2.5, "range": {"min": 0.5, "max": 1.5}}},
            ]),
        ),
        (
            "number inverted range",
            json!([
                {"key": "ratio", "scope": "filament", "label": "Ratio", "tooltip": "",
                 "kind": {"type": "number", "default": 1.0, "range": {"min": 2.0, "max": 0.5}}},
            ]),
        ),
        (
            "enum default absent from choices",
            json!([
                {"key": "mode", "scope": "printer", "label": "Mode", "tooltip": "",
                 "kind": {"type": "enum", "default": "turbo", "choices": ["quiet", "fast"]}},
            ]),
        ),
        (
            "enum with empty choices",
            json!([
                {"key": "mode", "scope": "printer", "label": "Mode", "tooltip": "",
                 "kind": {"type": "enum", "default": "", "choices": []}},
            ]),
        ),
    ];

    for (label, options) in invalid_cases {
        let bytes = declaration_json(options);
        assert!(
            PluginDeclaration::from_json(&bytes).is_err(),
            "PluginDeclaration::from_json must reject {label}"
        );
        assert!(
            load_js_plugin(RUNNER, "function gcodePostProcess() {}", &bytes).is_err(),
            "load_js_plugin must reject {label}"
        );
    }

    // Rust-constructed declarations with non-finite number values must also fail admission.
    for kind in [
        PluginOptionKind::Number {
            default: f64::NAN,
            range: None,
        },
        PluginOptionKind::Number {
            default: 1.0,
            range: Some(0.0..=f64::INFINITY),
        },
    ] {
        let decl = PluginDeclaration {
            reference: CapabilityReference {
                name: "Comment Tools".into(),
                uuid: "1c53a7e0-7ccf-4f59-9f05-3ee741486b16".into(),
                capability: "append-comment".into(),
            },
            version: "1.0.0".into(),
            options: vec![PluginOption {
                key: "ratio".into(),
                scope: PluginOptionScope::Print,
                label: "Ratio".into(),
                tooltip: String::new(),
                kind,
            }],
        };
        assert!(
            load_gcode_plugin(&wasm, decl).is_err(),
            "load_gcode_plugin must reject non-finite number options"
        );
    }

    // Same key across distinct scopes remains valid.
    let multi_scope = declaration_json(json!([
        {"key": "mode", "scope": "print", "label": "Mode", "tooltip": "",
         "kind": {"type": "integer", "default": 2, "range": {"min": 1, "max": 5}}},
        {"key": "mode", "scope": "printer", "label": "Mode", "tooltip": "",
         "kind": {"type": "enum", "default": "fast", "choices": ["quiet", "fast"]}},
    ]));
    let parsed = PluginDeclaration::from_json(&multi_scope).expect("distinct scopes stay valid");
    load_gcode_plugin(&wasm, parsed).expect("valid declaration loads cleanly");
}

#[test]
fn hot_reload_capture_preserves_accepted_revision_on_invalid_option_declaration() {
    let dir = TempDir::new("reload");
    let wasm_path = dir.0.join("guest.wasm");
    let decl_path = dir.0.join("guest.json");
    let valid_decl = declaration_json(json!([
        {"key": "mode", "scope": "print", "label": "Mode", "tooltip": "",
         "kind": {"type": "integer", "default": 2, "range": {"min": 1, "max": 5}}},
    ]));
    fs::write(&wasm_path, minimal_noop_wasm()).unwrap();
    fs::write(&decl_path, &valid_decl).unwrap();

    let watched = WatchedGCodeAttachment::new(wasm_path.clone(), decl_path.clone()).unwrap();
    let (accepted, _) = watched
        .capture(None)
        .unwrap()
        .expect("initial capture admits valid pair");

    for bad_options in [
        json!([
            {"key": "mode", "scope": "print", "label": "Mode", "tooltip": "",
             "kind": {"type": "integer", "default": 99, "range": {"min": 1, "max": 5}}},
        ]),
        json!([
            {"key": "mode", "scope": "print", "label": "A", "tooltip": "",
             "kind": {"type": "boolean", "default": true}},
            {"key": "mode", "scope": "print", "label": "B", "tooltip": "",
             "kind": {"type": "boolean", "default": false}},
        ]),
    ] {
        fs::write(&decl_path, declaration_json(bad_options)).unwrap();
        assert!(
            watched.capture(Some(&accepted)).is_err(),
            "invalid candidate declaration must fail capture without replacing accepted revision"
        );
    }

    fs::write(&decl_path, &valid_decl).unwrap();
    assert!(
        watched.capture(Some(&accepted)).unwrap().is_none(),
        "restoring the original declaration matches the preserved accepted revision"
    );
}
