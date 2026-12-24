use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Default, Deserialize)]
pub(super) struct BambuFilamentIds {
    pub(super) filaments: BTreeMap<String, BambuFilamentId>,
}

#[derive(Deserialize)]
pub(super) struct BambuFilamentId {
    pub(super) bambu_id: String,
}
