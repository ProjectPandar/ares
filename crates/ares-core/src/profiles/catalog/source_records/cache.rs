use std::collections::BTreeMap;

use crate::{SliceError, SourceIdentity};

use super::LoadedPresetSources;

impl LoadedPresetSources {
    pub fn add_vendor_cache(
        &mut self,
        expected_id: &str,
        bytes: &[u8],
        identity: SourceIdentity,
    ) -> Result<(), SliceError> {
        let vendor = super::super::document::cache::decode(expected_id, bytes)?;
        super::super::filament_id_admission::validate_vendor_filament_ids(&self.catalog, &vendor)?;
        let paths: Vec<String> = vendor
            .index
            .machine_list
            .iter()
            .chain(&vendor.index.process_list)
            .chain(&vendor.index.filament_list)
            .map(|entry| entry.sub_path.clone())
            .collect();
        let identities = paths
            .iter()
            .map(|path| (path.as_str(), &identity))
            .collect::<BTreeMap<_, _>>();
        self.push_vendor_input(vendor, &identities)
    }
}
