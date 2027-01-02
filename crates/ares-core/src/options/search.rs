//! Settings search ported from OrcaSlicer 2.5.5 GUI:
//! `Search.cpp` (`OptionsSearcher::search`, `mark_string`), `SettingsIndex.cpp`
//! (`append_options`, `sort_options`), `fts_fuzzy_match.h`.
//! The catalog is assembled by the web from the existing PrintConfigDef +
//! layout files; labels/categories/modes are never duplicated here.

mod folding;
mod fuzzy;
pub(crate) use folding::fold_utf8_to_ascii;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog {
    #[serde(default = "one")]
    extruder_count: usize,
    entries: Vec<CatalogEntry>,
}

fn one() -> usize {
    1
}

#[derive(Deserialize)]
struct CatalogEntry {
    key: String,
    kind: String,
    label: String,
    group: String,
    category: String,
    #[serde(default)]
    line: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    tooltip: String,
    #[serde(default)]
    extruder: bool,
}

#[derive(Clone)]
struct SearchOption {
    /// Result option key (without the `#index` of an extruder entry).
    base_key: String,
    /// Upstream `Option::key` identity, including `#extruder`.
    identity: String,
    kind: &'static str,
    label: String,
    group: String,
    category: String,
    line: String,
    tooltip: String,
    extruder_index: Option<usize>,
    multi_category: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    key: String,
    kind: &'static str,
    label: String,
    marked: String,
    score: i32,
    group: String,
    category: String,
    page: String,
    line: String,
    tooltip: String,
    extruder_index: Option<usize>,
}

fn mode_rank(mode: &str) -> Option<u8> {
    match mode {
        "simple" => Some(0),
        "advanced" => Some(1),
        "expert" => Some(2),
        "develop" => Some(3),
        _ => None,
    }
}

fn kind_of(kind: &str) -> Option<&'static str> {
    match kind {
        "process" => Some("process"),
        "filament" => Some("filament"),
        "printer" => Some("printer"),
        _ => None,
    }
}

/// Searches the settings catalog JSON and returns the matched options JSON.
/// `mode` applies SettingsIndex's `option.mode <= mode` threshold; `kind` is
/// `all`, `process`, `filament` or `printer`. An empty query returns the whole
/// label-sorted list with score 0; whitespace-only queries match nothing.
pub fn search_settings(
    catalog_json: &str,
    query: &str,
    mode: &str,
    kind: &str,
) -> Result<String, String> {
    let mode = mode_rank(mode).ok_or_else(|| format!("unknown settings mode {mode}"))?;
    if kind != "all" && kind_of(kind).is_none() {
        return Err(format!("unknown settings kind {kind}"));
    }
    let catalog: Catalog =
        serde_json::from_str(catalog_json).map_err(|e| format!("invalid settings catalog: {e}"))?;
    let options = prepare(&catalog, mode)?;

    let mut found = Vec::new();
    if query.is_empty() {
        for option in &options {
            if kind != "all" && option.kind != kind {
                continue;
            }
            let label = compose_label(option);
            found.push(Found {
                key: option.base_key.clone(),
                kind: option.kind,
                marked: label.clone(),
                label,
                score: 0,
                group: option.group.clone(),
                category: option.category.clone(),
                page: option.category.clone(),
                line: option.line.clone(),
                tooltip: option.tooltip.clone(),
                extruder_index: option.extruder_index,
            });
        }
    } else {
        let pattern: Vec<char> = query.trim_start().chars().collect();
        for option in &options {
            if kind != "all" && option.kind != kind {
                continue;
            }
            let label = compose_label(option);
            let chars: Vec<char> = label.chars().collect();
            if let Some(hit) = fuzzy::fuzzy_match(&pattern, &chars)
                && hit.score > 90
            {
                found.push(Found {
                    key: option.base_key.clone(),
                    kind: option.kind,
                    marked: mark_label(&chars, &hit.matches),
                    label,
                    score: hit.score,
                    group: option.group.clone(),
                    category: option.category.clone(),
                    page: option.category.clone(),
                    line: option.line.clone(),
                    tooltip: option.tooltip.clone(),
                    extruder_index: option.extruder_index,
                });
            }
        }
        found.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.label.cmp(&b.label))
                .then_with(|| a.key.cmp(&b.key))
                .then_with(|| a.kind.cmp(b.kind))
                .then_with(|| a.category.cmp(&b.category))
                .then_with(|| a.extruder_index.cmp(&b.extruder_index))
        });
    }
    serde_json::to_string(&found).map_err(|e| e.to_string())
}

fn prepare(catalog: &Catalog, mode: u8) -> Result<Vec<SearchOption>, String> {
    let mut options = Vec::new();
    let count = catalog.extruder_count.max(1);
    for entry in &catalog.entries {
        let raw_mode = if entry.mode.is_empty() {
            "simple"
        } else {
            &entry.mode
        };
        let entry_mode = mode_rank(raw_mode)
            .ok_or_else(|| format!("unknown option mode {} for {}", entry.mode, entry.key))?;
        if entry_mode > mode {
            continue;
        }
        let kind = kind_of(&entry.kind)
            .ok_or_else(|| format!("unknown option kind {} for {}", entry.kind, entry.key))?;
        if entry.label.is_empty() || entry.group.is_empty() || entry.category.is_empty() {
            continue;
        }
        if entry.extruder {
            push_extruder(&mut options, entry, kind, count);
        } else {
            push_plain(&mut options, entry, kind);
        }
    }
    options.sort_by(|a, b| {
        a.label
            .cmp(&b.label)
            .then_with(|| a.identity.cmp(&b.identity))
            .then_with(|| a.kind.cmp(b.kind))
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.extruder_index.cmp(&b.extruder_index))
    });
    mark_multi_category(&mut options);
    Ok(options)
}

fn push_extruder(
    options: &mut Vec<SearchOption>,
    entry: &CatalogEntry,
    kind: &'static str,
    count: usize,
) {
    for index in 0..count {
        options.push(SearchOption {
            base_key: entry.key.clone(),
            identity: format!("{}#{index}", entry.key),
            kind,
            label: entry.label.clone(),
            group: entry.group.clone(),
            category: if count > 1 {
                format!("Extruder {}", index + 1)
            } else {
                "Extruder".to_owned()
            },
            line: entry.line.clone(),
            tooltip: entry.tooltip.clone(),
            extruder_index: Some(index),
            multi_category: false,
        });
    }
}

fn push_plain(options: &mut Vec<SearchOption>, entry: &CatalogEntry, kind: &'static str) {
    options.push(SearchOption {
        base_key: entry.key.clone(),
        identity: entry.key.clone(),
        kind,
        label: entry.label.clone(),
        group: entry.group.clone(),
        category: entry.category.clone(),
        line: entry.line.clone(),
        tooltip: entry.tooltip.clone(),
        extruder_index: None,
        multi_category: false,
    });
}

fn mark_multi_category(options: &mut [SearchOption]) {
    let mut categories: HashMap<(String, String, &'static str), (String, bool)> = HashMap::new();
    for option in options.iter() {
        let key = (option.label.clone(), option.group.clone(), option.kind);
        let category = option.category.clone();
        let entry = categories
            .entry(key)
            .or_insert_with(|| (category.clone(), false));
        if entry.0 != category {
            entry.1 = true;
        }
    }
    for option in options.iter_mut() {
        let key = (option.label.clone(), option.group.clone(), option.kind);
        option.multi_category = categories.get(&key).is_some_and(|(_, multiple)| *multiple);
    }
}

fn compose_label(opt: &SearchOption) -> String {
    let mut out = String::new();
    let mut previous: Option<&str> = None;
    let parts = [
        opt.multi_category.then_some(opt.category.as_str()),
        Some(opt.group.as_str()),
        Some(opt.label.as_str()),
    ];
    for part in parts.into_iter().flatten() {
        if previous != Some(part) {
            if out.chars().count() > 2 {
                out.push_str(" : ");
            }
            out.push_str(part);
            previous = Some(part);
        }
    }
    out
}

fn mark_label(chars: &[char], matches: &[usize]) -> String {
    if matches.is_empty() {
        return chars.iter().collect();
    }
    let mut out = String::new();
    let mut cursor = 0;
    let mut i = 0;
    while i < matches.len() {
        let start = matches[i];
        out.extend(&chars[cursor..start]);
        let mut end = start;
        while i + 1 < matches.len() && matches[i + 1] == end + 1 {
            i += 1;
            end = matches[i];
        }
        out.push_str("<b>");
        out.extend(&chars[start..=end]);
        out.push_str("</b>");
        cursor = end + 1;
        i += 1;
    }
    out.extend(&chars[cursor..]);
    out
}
