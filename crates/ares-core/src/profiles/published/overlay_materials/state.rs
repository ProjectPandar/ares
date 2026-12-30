use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::project_selection::PresetRecord;

use super::super::ConfigMap;

pub(super) struct MaterialState<'a> {
    pub(super) payload: &'a ConfigMap,
    pub(super) slots: &'a mut Vec<String>,
    pub(super) filaments: &'a mut Vec<ConfigMap>,
    pub(super) project: &'a mut ConfigMap,
    pub(super) records: &'a [PresetRecord],
    pub(super) extra_records: &'a mut Vec<PresetRecord>,
    pub(super) full_dedup: &'a mut BTreeMap<String, (String, ConfigMap)>,
    pub(super) skipped: &'a mut Vec<String>,
    pub(super) replacements: &'a mut Vec<String>,
    pub(super) mixed_final: &'a mut BTreeSet<usize>,
    pub(super) placeholders: BTreeSet<usize>,
}
