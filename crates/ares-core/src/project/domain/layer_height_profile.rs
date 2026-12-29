use super::{Project, ProjectObject};

impl Project {
    pub(crate) fn set_object_layer_height_profile(&mut self, object: usize, profile: Vec<f64>) {
        self.objects[object].set_layer_height_profile(profile);
    }
}

impl ProjectObject {
    pub(crate) fn layer_height_profile(&self) -> &[f64] {
        &self.layer_height_profile
    }

    /// `ModelObject::layer_height_profile.get().size() > 4` (`ConfigManipulation.cpp:679-682`).
    pub fn has_variable_layer_height(&self) -> bool {
        self.layer_height_profile.len() > 4
    }

    pub(crate) fn set_layer_height_profile(&mut self, profile: Vec<f64>) {
        self.layer_height_profile = profile;
    }
}
