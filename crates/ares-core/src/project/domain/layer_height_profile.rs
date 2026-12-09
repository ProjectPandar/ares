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

    pub(crate) fn set_layer_height_profile(&mut self, profile: Vec<f64>) {
        self.layer_height_profile = profile;
    }
}
