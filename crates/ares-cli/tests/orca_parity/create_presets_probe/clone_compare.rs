use serde_json::{Value, json};

fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<_> = m.keys().collect();
            keys.sort();
            let parts: Vec<_> = keys
                .iter()
                .map(|k| format!("{:?}:{}", k, canonical(&m[*k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        _ => serde_json::to_string(v).unwrap(),
    }
}

#[test]
fn clone_documents_match_upstream() {
    let Some(bin) = super::probe_bin() else {
        return;
    };
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let (catalog, _, _) = super::compare::load_catalog(&root);
    let art = crate::artifacts::root_from_env().unwrap();
    let data = tempfile::Builder::new()
        .prefix("clone-prompts-data-")
        .tempdir_in(art)
        .unwrap();
    std::os::unix::fs::symlink(&root, data.path().join("system")).unwrap();
    let cases = [
        (
            "Bambu PLA Basic @BBL X1C",
            "Clone Inherit PLA",
            "Bambu Lab X1 Carbon 0.4 nozzle",
        ),
        (
            "Artillery PLA @Artillery M1 Pro 0.2 nozzle",
            "Clone Root PLA",
            "Artillery M1 Pro 0.2 nozzle",
        ),
        (
            "SeeMeCNC PLA",
            "Clone Multi PLA",
            "SeeMeCNC Artemis 0.4 nozzle",
        ),
    ];
    let mut diffs = Vec::new();
    for (source, name, printer) in cases {
        let probe = super::run_probe(
            &bin,
            &json!({
                "command": "bundle-clone", "data_dir": data.path(),
                "resources_dir": crate::runner::repo_root().join("OrcaSlicer/resources"),
                "user_dir": "default", "source": source, "vendor": "NewVendor",
                "printer": printer, "filament_type": "PLA", "name": name, "filament_id": "P123456"
            }),
        );
        if probe.get("error").is_some() || probe.get("failures").is_some() {
            diffs.push(format!("{name} | probe failed: {probe}"));
            continue;
        }
        let request = json!({"rows": [{"preset": source, "compatible_printer": printer, "decision": "ask"}],
            "name": name, "filament_id": "P123456", "vendor": "NewVendor", "filament_type": "PLA"});
        let req: ares_core::CloneFilamentPresetsRequest = serde_json::from_value(request).unwrap();
        let actual = ares_core::clone_presets_for_filament(&catalog, &req).unwrap();
        let actual_doc = actual.rows[0].document.as_ref().unwrap();
        let expected_doc = &probe["document"];
        if canonical(actual_doc) != canonical(expected_doc) {
            let a = actual_doc.as_object().unwrap();
            let e = expected_doc.as_object().unwrap();
            let keys: std::collections::BTreeSet<_> = a.keys().chain(e.keys()).cloned().collect();
            let mut bad = Vec::new();
            for k in keys {
                compare_clone_key(a, e, &k, &mut bad);
            }
            diffs.push(format!(
                "{name} | {} keys differ: {}",
                bad.len(),
                bad.join(" ; ")
            ));
        }
    }
    for d in diffs.iter().take(12) {
        eprintln!("DIFF {d}");
    }
    assert!(diffs.is_empty(), "clone differences: {}", diffs.len());
}

fn compare_clone_key(
    a: &serde_json::Map<String, serde_json::Value>,
    e: &serde_json::Map<String, serde_json::Value>,
    k: &str,
    bad: &mut Vec<String>,
) {
    let Some(av) = a.get(k) else {
        bad.push(format!("{k}: missing in ares"));
        return;
    };
    let Some(ev) = e.get(k) else {
        bad.push(format!("{k}: missing in probe"));
        return;
    };
    if av != ev {
        let av = serde_json::to_string(av).unwrap();
        let ev = serde_json::to_string(ev).unwrap();
        bad.push(format!(
            "{k}: ares={} probe={}",
            &av[..av.len().min(80)],
            &ev[..ev.len().min(80)]
        ));
    }
}
