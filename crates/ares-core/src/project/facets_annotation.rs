//! Model.cpp::FacetsAnnotation and TriangleSelector::TriangleSplittingData.

use serde::{Deserialize, Deserializer};
use std::sync::atomic::{AtomicU64, Ordering};

mod selector;

pub(crate) const SELECTOR_MAX_STATE: u8 = 32;

pub(crate) use selector::{
    Selector as FacetSelector, ordinary_facets, remap_painting, strict_annotated_facets,
    strict_facets,
};

/// `ObjectBase::s_last_timestamp` (`ObjectID.hpp:135`).
static LAST_TIMESTAMP: AtomicU64 = AtomicU64::new(0);

/// True when one annotation entry is a single leaf node consuming the whole
/// entry (no split sides).
fn is_leaf_entry(entry: &[u8]) -> bool {
    let Some(&code) = entry.first() else {
        return false;
    };
    if code & 3 != 0 {
        return false;
    }
    let mut cursor = 1;
    leaf_state(code, entry, &mut cursor).is_some() && cursor == entry.len()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TriangleCodes(Vec<u8>);

impl TriangleCodes {
    /// Model.cpp:4164-4191: characters outside 0-9/A-F read as zero, the whole
    /// value is a row of one or more trees, and a truncated tree or invalid
    /// split code drops that triangle's paint.
    pub(crate) fn from_wire(text: &str) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let codes = text
            .bytes()
            .rev()
            .map(|digit| match digit {
                b'0'..=b'9' => digit - b'0',
                b'A'..=b'F' => digit - b'A' + 10,
                _ => 0,
            })
            .collect::<Vec<_>>();
        if !valid_trees(&codes) {
            return None;
        }
        Some(Self(codes))
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.0
    }
}

fn valid_trees(codes: &[u8]) -> bool {
    let mut cursor = 0;
    while cursor < codes.len() {
        let mut pending = 1usize;
        while pending > 0 {
            pending -= 1;
            let Some(&code) = codes.get(cursor) else {
                return false;
            };
            cursor += 1;
            let splits = code & 3;
            if splits != 0 {
                if splits != 3 && code >> 2 == 3 {
                    return false;
                }
                pending += usize::from(splits) + 1;
                continue;
            }
            if code >> 2 == 3 {
                let Some(&nibble) = codes.get(cursor) else {
                    return false;
                };
                cursor += 1;
                if nibble == 15 {
                    if cursor >= codes.len() {
                        return false;
                    }
                    cursor += 1;
                }
            }
        }
    }
    true
}

fn first_tree_end(codes: &[u8], start: usize) -> usize {
    let mut cursor = start;
    let mut pending = 1usize;
    while pending > 0 {
        pending -= 1;
        let code = codes[cursor];
        cursor += 1;
        let splits = code & 3;
        if splits != 0 {
            pending += usize::from(splits) + 1;
        } else if code >> 2 == 3 {
            let nibble = codes[cursor];
            cursor += 1;
            if nibble == 15 {
                cursor += 1;
            }
        }
    }
    cursor
}

impl<'de> Deserialize<'de> for TriangleCodes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self::from_wire(&text).unwrap_or_default())
    }
}

// TriangleSelector.cpp:1855–1870: F escapes into the second extension nibble.
fn leaf_state(code: u8, codes: &[u8], cursor: &mut usize) -> Option<u8> {
    let inline = code >> 2;
    if inline != 3 {
        return Some(inline);
    }
    let extension = *codes.get(*cursor)?;
    *cursor += 1;
    if extension == 15 {
        let high = *codes.get(*cursor)?;
        *cursor += 1;
        Some(high + 18)
    } else {
        Some(extension + 3)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FacetsAnnotation {
    pub(crate) mapping: Vec<(usize, usize)>,
    pub(crate) codes: Vec<u8>,
    /// `ObjectWithTimestamp::timestamp`: changes with the data; 0 until the data is first set.
    timestamp: u64,
}

/// `FacetsAnnotation::equals` (Model.cpp:4167-4171): the data, not the timestamp.
impl PartialEq for FacetsAnnotation {
    fn eq(&self, other: &Self) -> bool {
        self.mapping == other.mapping && self.codes == other.codes
    }
}

/// TriangleSelector.cpp:1840-1870: a leaf's state, extended past 2 by the 0b11 nibble.
fn push_state(codes: &mut Vec<u8>, state: u8) {
    match state {
        0..=2 => codes.push(state << 2),
        3..=17 => codes.extend([12, state - 3]),
        _ => codes.extend([12, 15, state - 18]),
    }
}

impl FacetsAnnotation {
    pub(crate) fn timestamp(&self) -> u64 {
        self.timestamp
    }

    fn touch(&mut self) {
        self.timestamp = LAST_TIMESTAMP.fetch_add(1, Ordering::Relaxed) + 1;
    }

    /// Model.cpp:4091-4100 `FacetsAnnotation::set`: stores `data` when it differs.
    pub(crate) fn set(&mut self, data: Self) -> bool {
        if *self == data {
            return false;
        }
        self.mapping = data.mapping;
        self.codes = data.codes;
        self.touch();
        true
    }

    pub(crate) fn remap_states(&mut self, remap: impl Fn(u8) -> u8) {
        let mut codes = Vec::with_capacity(self.codes.len());
        for index in 0..self.mapping.len() {
            let start = self.mapping[index].1;
            let end = self
                .mapping
                .get(index + 1)
                .map_or(self.codes.len(), |entry| entry.1);
            self.mapping[index].1 = codes.len();
            let first_end = first_tree_end(&self.codes, start);
            let mut cursor = start;
            while cursor < first_end {
                let code = self.codes[cursor];
                cursor += 1;
                if code & 3 != 0 {
                    codes.push(code);
                    continue;
                }
                let state = remap(
                    leaf_state(code, &self.codes, &mut cursor).expect("validated facet state"),
                );
                push_state(&mut codes, state);
            }
            codes.extend_from_slice(&self.codes[first_end..end]);
        }
        if codes != self.codes {
            self.codes = codes;
            self.touch();
        }
    }

    /// Model.cpp:4112-4134 `FacetsAnnotation::get_triangle_as_string`: the code nibbles in hexadecimal, last first.
    pub(crate) fn triangle_as_string(&self, triangle: usize) -> Option<String> {
        let index = self
            .mapping
            .binary_search_by_key(&triangle, |entry| entry.0)
            .ok()?;
        let end = self
            .mapping
            .get(index + 1)
            .map_or(self.codes.len(), |entry| entry.1);
        Some(
            self.codes[self.mapping[index].1..end]
                .iter()
                .rev()
                .map(|&code| {
                    char::from_digit(u32::from(code), 16)
                        .unwrap()
                        .to_ascii_uppercase()
                })
                .collect(),
        )
    }

    fn entry(&self, triangle: usize) -> Option<&[u8]> {
        let index = self
            .mapping
            .binary_search_by_key(&triangle, |entry| entry.0)
            .ok()?;
        let end = self
            .mapping
            .get(index + 1)
            .map_or(self.codes.len(), |entry| entry.1);
        Some(&self.codes[self.mapping[index].1..end])
    }

    /// Rebuild this annotation over replacement faces from exact-cleanup
    /// provenance groups (output face -> source faces). A group contributes
    /// its entry only when every painted member carries the same single-leaf
    /// entry; splits and conflicts return `None`.
    pub(crate) fn remap_onto(&self, provenance: &[Vec<usize>]) -> Option<Self> {
        let mut annotation = Self::default();
        for (triangle, group) in provenance.iter().enumerate() {
            let entry = self.group_leaf_entry(group)?;
            if let Some(entry) = entry {
                annotation.mapping.push((triangle, annotation.codes.len()));
                annotation.codes.extend_from_slice(entry);
            }
        }
        if !annotation.mapping.is_empty() {
            annotation.touch();
        }
        Some(annotation)
    }

    fn group_leaf_entry(&self, group: &[usize]) -> Option<Option<&[u8]>> {
        let mut entry: Option<&[u8]> = None;
        for &source in group {
            let Some(source_entry) = self.entry(source) else {
                continue;
            };
            if !is_leaf_entry(source_entry)
                || entry.is_some_and(|existing| existing != source_entry)
            {
                return None;
            }
            entry = Some(source_entry);
        }
        Some(entry)
    }

    pub(crate) fn used_states(&self) -> [bool; SELECTOR_MAX_STATE as usize + 1] {
        let mut states = [false; SELECTOR_MAX_STATE as usize + 1];
        let mut cursor = 0;
        while let Some(&code) = self.codes.get(cursor) {
            cursor += 1;
            if code & 3 != 0 {
                continue;
            }
            let state = leaf_state(code, &self.codes, &mut cursor).expect("validated facet state");
            if let Some(used) = states.get_mut(usize::from(state)) {
                *used = true;
            }
        }
        states
    }

    pub(crate) fn from_mapping_codes(mapping: Vec<(usize, usize)>, codes: Vec<u8>) -> Self {
        let mut annotation = Self {
            mapping,
            codes,
            timestamp: 0,
        };
        if !annotation.mapping.is_empty() {
            annotation.touch();
        }
        annotation
    }

    /// `Model::set_triangle_from_string` (Model.cpp:4138-4154): hex string
    /// characters are stored in reverse nibble order.
    pub(crate) fn from_triangle_strings(
        entries: impl IntoIterator<Item = (usize, String)>,
    ) -> Self {
        let mut annotation = Self::default();
        for (triangle, text) in entries {
            if text.is_empty() {
                continue;
            }
            annotation.mapping.push((triangle, annotation.codes.len()));
            annotation
                .codes
                .extend(text.bytes().rev().map(|digit| match digit {
                    b'0'..=b'9' => digit - b'0',
                    b'A'..=b'F' => digit - b'A' + 10,
                    b'a'..=b'f' => digit - b'a' + 10,
                    _ => 0,
                }));
        }
        if !annotation.mapping.is_empty() {
            annotation.touch();
        }
        annotation
    }
}
