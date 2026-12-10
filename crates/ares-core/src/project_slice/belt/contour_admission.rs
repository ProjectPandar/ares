use crate::{SliceError, project::effective_config::types::ResolvedProjectObject};

use super::unsupported;

pub(super) fn admit<'a>(
    mut objects: impl Iterator<Item = &'a ResolvedProjectObject> + Clone,
) -> Result<(), SliceError> {
    if objects
        .clone()
        .flat_map(|object| &object.all_regions)
        .any(|region| region.zaa_enabled.0)
    {
        let witnessed_topology = objects.clone().count() == 1
            && objects.all(|object| object.all_regions.iter().any(|region| region.zaa_enabled.0));
        if !witnessed_topology {
            return Err(unsupported("contoured_toolpaths"));
        }
    }
    Ok(())
}
