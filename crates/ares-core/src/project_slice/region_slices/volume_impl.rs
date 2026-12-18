use super::VolumeSlices;

impl VolumeSlices {
    pub(in crate::project_slice) const fn source_volume_index(&self) -> usize {
        self.source_volume_index
    }

    pub(in crate::project_slice) fn into_first_layer(mut self) -> Vec<crate::geometry::ExPolygon> {
        self.layers
            .first_mut()
            .map_or_else(Vec::new, std::mem::take)
    }

    pub(in crate::project_slice) fn volume_type(&self) -> crate::ProjectVolumeType {
        self.volume_type
    }
}

impl super::PostRegion {
    pub(in crate::project_slice) fn as_parts(
        &self,
    ) -> (usize, &crate::RegionOptions, &[super::RegionLayer]) {
        (self.id, &self.options, &self.layers)
    }
}
