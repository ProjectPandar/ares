/// One loaded plate on the unsliced saved route: its model instances as
/// (object index, instance ordinal, identify ID) triples in loaded order
/// — the sliced route's record shape (`sliced/records.rs`) — plus the
/// plate metadata the writer copies back (`bbs_3mf.cpp:8438-8449`;
/// per-instance records at `:8575-8605`).
pub(super) struct SavedPlate {
    pub(super) instances: Vec<(usize, u32, u32)>,
    pub(super) bed_type: Option<String>,
    pub(super) name: String,
    pub(super) locked: bool,
}

impl SavedPlate {
    pub(super) fn plain(instances: Vec<(usize, u32, u32)>) -> Self {
        Self {
            instances,
            bed_type: None,
            name: String::new(),
            locked: false,
        }
    }
}
