use super::VolumeSlices;

impl VolumeSlices {
    pub(in crate::project_slice) const fn source_volume_index(&self) -> usize {
        self.source_volume_index
    }

    pub(in crate::project_slice) fn into_layers(self) -> Vec<Vec<crate::geometry::ExPolygon>> {
        self.layers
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
