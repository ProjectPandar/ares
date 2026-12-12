use crate::{Project, SliceError, project::effective_config::types::ResolvedProjectObject};

use super::{admission::unsupported, model_parts};

pub(super) fn admit<'a>(
    project: &Project,
    mut objects: impl Iterator<Item = &'a ResolvedProjectObject> + Clone,
    placements: usize,
) -> Result<(), SliceError> {
    if objects
        .clone()
        .flat_map(|object| &object.all_regions)
        .any(|region| region.zaa_enabled.0)
    {
        let witnessed_topology = objects.clone().count() == 1
            && placements == 2
            && objects.all(|object| {
                let source = &project.objects()[object.source_object_index];
                source.volumes().len() == 1
                    && model_parts(source).count() == 1
                    && object.all_regions.len() == 1
                    && object.all_regions[0].zaa_enabled.0
            });
        if !witnessed_topology {
            return Err(unsupported("contoured_toolpaths"));
        }
    }
    Ok(())
}
