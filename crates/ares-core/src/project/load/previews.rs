use crate::SliceError;

use super::super::{
    PackagePath,
    model_settings::ModelSettings,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        Relationships, THUMBNAIL_RELATIONSHIP_TYPE,
    },
};

pub(super) fn validate_root_previews(relationships: &Relationships) -> Result<(), SliceError> {
    for relationship in relationships.relationships.iter().filter(|entry| {
        matches!(
            entry.relationship_type.as_str(),
            THUMBNAIL_RELATIONSHIP_TYPE
                | COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE
                | COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE
        )
    }) {
        PackagePath::entry(relationship.target.as_bytes())?;
    }
    Ok(())
}

pub(super) fn validate_plate_previews(settings: &ModelSettings) -> Result<(), SliceError> {
    for value in settings
        .plates
        .iter()
        .flat_map(|plate| &plate.metadata)
        .filter(|metadata| {
            matches!(
                metadata.key.as_str(),
                "thumbnail_file" | "thumbnail_no_light_file" | "top_file" | "pick_file"
            ) && !metadata.value.is_empty()
        })
        .map(|metadata| metadata.value.as_str())
    {
        PackagePath::root().resolve(value)?;
    }
    Ok(())
}
