use super::super::{EffectivePlate, MeshResources};
use crate::PresetCatalogHandle;

pub(super) struct PackageOptions<'a> {
    pub(super) min_save: bool,
    pub(super) full_saved_cli_slice: bool,
    // The loaded archive already carries sliced plate members and Native
    // re-emits the applied plate map for them (`bbs_3mf.cpp:8512-8515`);
    // unsliced inputs stay silent. See `plate_maps`.
    pub(super) preserve_saved_plate_metadata: bool,
    pub(super) catalog: Option<&'a PresetCatalogHandle>,
    pub(super) mesh_resources: Option<MeshResources>,
    pub(super) arranged: bool,
    pub(super) stored_members: Vec<(String, Vec<u8>)>,
    pub(super) model_metadata: Vec<(String, String)>,
    pub(super) plate_settings: Vec<EffectivePlate>,
    pub(super) custom_gcodes: Option<Vec<u8>>,
}
