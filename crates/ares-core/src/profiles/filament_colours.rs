//! Official filament colour library (`EncodedFilament.cpp`, OrcaSlicer 2.5.5).
use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::catalog::BambuFilamentIds;

/// `GFA00` is the preset lookup fallback in `PresetComboBoxes.cpp:933`.
pub const FALLBACK_FILAMENT_ID: &str = "GFA00";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FilamentColorType {
    Single,
    Multi,
    Gradient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentColourEntry {
    pub code: String,
    pub filament_type: String,
    pub color_type: FilamentColorType,
    pub colors: Vec<String>,
    pub names: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentColourLibrary {
    pub ids: BTreeMap<String, Vec<FilamentColourEntry>>,
    pub translate: BTreeMap<String, String>,
    pub fallback: String,
}

/// Parses the two official JSON files into the complete sorted table.
pub fn filament_colour_library_json(codes_json: &str, bambu_ids_json: &str) -> String {
    let library = FilamentColourLibrary::from_json(codes_json, bambu_ids_json);
    serde_json::to_string(&library).expect("filament colour library serializes")
}

impl FilamentColourLibrary {
    fn from_json(codes_json: &str, bambu_ids_json: &str) -> Self {
        let groups = parse_codes(codes_json);
        let translate = BambuFilamentIds::parse(bambu_ids_json.as_bytes()).into_translations();
        Self {
            ids: finish_groups(groups),
            translate,
            fallback: FALLBACK_FILAMENT_ID.to_owned(),
        }
    }
}

#[derive(Default, Deserialize)]
struct RawCodes {
    data: Option<Vec<RawEntry>>,
}

#[derive(Default, Deserialize)]
struct RawEntry {
    #[serde(default)]
    fila_id: String,
    #[serde(default)]
    fila_type: String,
    #[serde(default)]
    fila_color_code: String,
    #[serde(default)]
    fila_color: Vec<String>,
    #[serde(default)]
    fila_color_type: String,
    #[serde(default)]
    fila_color_name: BTreeMap<String, String>,
}

struct Group {
    filament_type: String,
    entries: Vec<EntryDraft>,
}

struct EntryDraft {
    entry: FilamentColourEntry,
    colors: Vec<Rgba>,
}

fn parse_codes(codes_json: &str) -> BTreeMap<String, Group> {
    let Some(data) = serde_json::from_str::<RawCodes>(codes_json)
        .ok()
        .and_then(|root| root.data)
    else {
        return BTreeMap::new();
    };
    let mut groups = BTreeMap::new();
    for row in data {
        let Some(entry) = parse_entry(row) else {
            continue;
        };
        let group = groups.entry(entry.0.clone()).or_insert_with(|| Group {
            filament_type: entry.1.entry.filament_type.clone(),
            entries: Vec::new(),
        });
        group.entries.push(entry.1);
    }
    groups
}

fn parse_entry(raw: RawEntry) -> Option<(String, EntryDraft)> {
    let colors = parse_colors(&raw.fila_color);
    if colors.is_empty() {
        return None;
    }
    let hex_colors = colors.iter().map(Rgba::hex).collect();
    let draft = EntryDraft {
        entry: FilamentColourEntry {
            code: raw.fila_color_code,
            filament_type: raw.fila_type,
            color_type: color_type(&raw.fila_color_type),
            colors: hex_colors,
            names: raw.fila_color_name,
        },
        colors,
    };
    Some((raw.fila_id, draft))
}

fn color_type(raw: &str) -> FilamentColorType {
    match raw {
        "多拼色" => FilamentColorType::Multi,
        "渐变色" => FilamentColorType::Gradient,
        _ => FilamentColorType::Single,
    }
}

fn parse_colors(raw: &[String]) -> Vec<Rgba> {
    let mut colors: Vec<Rgba> = raw
        .iter()
        .filter(|color| color.chars().count() > 3)
        .filter_map(|color| Rgba::parse(color))
        .collect();
    colors.sort_by(compare_colour);
    colors.dedup_by(|left, right| compare_colour(left, right) == Ordering::Equal);
    colors
}

fn finish_groups(groups: BTreeMap<String, Group>) -> BTreeMap<String, Vec<FilamentColourEntry>> {
    groups
        .into_iter()
        .map(|(id, mut group)| {
            group.entries.sort_by(compare_entries);
            group
                .entries
                .dedup_by(|left, right| compare_entries(left, right) == Ordering::Equal);
            let entries = group
                .entries
                .into_iter()
                .map(|mut draft| {
                    draft.entry.filament_type = group.filament_type.clone();
                    draft.entry
                })
                .collect();
            (id, entries)
        })
        .collect()
}

fn compare_entries(left: &EntryDraft, right: &EntryDraft) -> Ordering {
    left.colors
        .len()
        .cmp(&right.colors.len())
        .then_with(|| type_rank(left.entry.color_type).cmp(&type_rank(right.entry.color_type)))
        .then_with(|| {
            left.colors
                .iter()
                .zip(&right.colors)
                .map(|(a, b)| compare_colour(a, b))
                .find(|order| *order != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        })
}

fn type_rank(kind: FilamentColorType) -> u8 {
    match kind {
        FilamentColorType::Single => 0,
        FilamentColorType::Multi => 1,
        FilamentColorType::Gradient => 2,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Rgba {
    fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        let bytes = hex.as_bytes();
        if !matches!(bytes.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        Some(Self {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: if bytes.len() == 8 { channel(6)? } else { 255 },
        })
    }

    fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
    }

    fn hsv(&self) -> (f64, f64, f64) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let maxc = if r >= g && r >= b {
            r
        } else if g >= b {
            g
        } else {
            b
        };
        let minc = if r <= g && r <= b {
            r
        } else if g <= b {
            g
        } else {
            b
        };
        let delta = maxc - minc;
        let mut h = 0.0;
        let mut s = 0.0;
        if delta > 0.00001 {
            if maxc == r {
                h = 60.0 * (((g - b) / delta) % 6.0);
            } else if maxc == g {
                h = 60.0 * (((b - r) / delta) + 2.0);
            } else {
                h = 60.0 * (((r - g) / delta) + 4.0);
            }
            if h < 0.0 {
                h += 360.0;
            }
            s = delta / maxc;
        }
        (h, s, maxc)
    }
}

fn compare_colour(left: &Rgba, right: &Rgba) -> Ordering {
    let (lh, ls, lv) = left.hsv();
    let (rh, rs, rv) = right.hsv();
    lh.total_cmp(&rh)
        .then_with(|| ls.total_cmp(&rs))
        .then_with(|| lv.total_cmp(&rv))
        .then_with(|| left.a.cmp(&right.a))
}
