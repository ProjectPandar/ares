use super::Mesh;
use crate::project::{
    PreciseSeamType, Transform3d,
    model_settings::{EmbossShape, MeshStatistics, Metadata, SourceProvenance, TextConfiguration},
};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project::export) struct Part {
    pub volume_type: crate::ProjectVolumeType,
    pub mesh: Mesh,
    pub transform: Transform3d,
    pub matrix: Transform3d,
    pub source_file: String,
    pub source_object: i32,
    pub source_volume: i32,
    pub precise_source_offsets: bool,
    pub metadata: Vec<Metadata>,
    pub precise_seam: Option<PreciseSeamType>,
    pub mesh_stat: Option<MeshStatistics>,
    pub emboss_shape: Option<EmbossShape>,
    pub text_configuration: Option<TextConfiguration>,
}

impl Part {
    pub(in crate::project::export) fn apply_loaded_source(&mut self, source: &SourceProvenance) {
        self.source_file.clone_from(&source.input_file);
        self.source_object = source.object_index;
        self.source_volume = source.volume_index;
        for (offset, loaded) in self.mesh.source_offset.iter_mut().zip(source.offset) {
            *offset = loaded.unwrap_or(*offset);
        }
        self.precise_source_offsets = true;
        let key = if source.converted_from_inches {
            "source_in_inches"
        } else if source.converted_from_meters {
            "source_in_meters"
        } else {
            return;
        };
        self.metadata.push(Metadata {
            key: key.into(),
            value: "1".into(),
        });
    }
    pub(in crate::project::export) fn strip_source_directory(&mut self) {
        // bbs_3mf.cpp:8249–8259,8374–8387: write the basename.
        if let Some(separator) = self.source_file.rfind(['/', '\\']) {
            self.source_file.replace_range(..=separator, "");
        }
    }
    pub(in crate::project::export) fn subtype(&self) -> &'static str {
        use crate::ProjectVolumeType::*;
        match self.volume_type {
            ModelPart => "normal_part",
            NegativeVolume => "negative_part",
            ParameterModifier => "modifier_part",
            SupportEnforcer => "support_enforcer",
            SupportBlocker => "support_blocker",
        }
    }
}
