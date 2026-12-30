//! Run ares-core settings search over a catalog/query file (same input as
//! tools/chain-probe/settings-search.nix) and print the probe-shaped JSON.
//! Usage: settings_search <catalog.json> <queries.json> [out.json]

use serde_json::{Value, json};
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || args.len() > 4 {
        eprintln!("usage: settings_search <catalog.json> <queries.json> [out.json]");
        std::process::exit(2);
    }
    let catalog = std::fs::read_to_string(&args[1]).expect("catalog");
    let queries: Value = serde_json::from_str(&std::fs::read_to_string(&args[2]).expect("queries"))
        .expect("query json");
    let mut results = Vec::new();
    for item in queries["queries"].as_array().expect("queries array") {
        let query = item["query"].as_str().expect("query");
        let mode = item["mode"].as_str().unwrap_or("expert");
        let kind = item["kind"].as_str().unwrap_or("all");
        let matches: Value = serde_json::from_str(
            &ares_core::search_settings(&catalog, query, mode, kind).expect("search"),
        )
        .expect("results json");
        results.push(json!({
            "query": query,
            "category": item["category"].as_str().unwrap_or(""),
            "mode": mode,
            "kind": kind,
            "matches": matches,
        }));
    }
    let output = json!({
        "sourcePin": "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a",
        "queryCount": results.len(),
        "results": results,
    });
    let text = serde_json::to_string_pretty(&output).expect("serialize");
    if let Some(path) = args.get(3) {
        std::fs::write(path, text + "\n").expect("write");
    } else {
        std::io::stdout()
            .write_all(text.as_bytes())
            .expect("stdout");
        println!();
    }
}
