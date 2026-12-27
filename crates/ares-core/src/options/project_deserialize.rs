use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Deserializer, de::Visitor};

use crate::{ConfigOverrides, project::raw_settings::RawConfigValue};

use super::{
    ProjectSettings, project_settings::ProjectSettingsBuilder,
    typed_legacy::deserialize_project_field,
};

impl<'de> Deserialize<'de> for ProjectSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        ProjectSettingsBuilder::deserialize(deserializer).map(ProjectSettingsBuilder::resolve)
    }
}

impl<'de> Deserialize<'de> for ProjectSettingsBuilder {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(ProjectSettingsVisitor {
            apply_thumbnail: true,
            thumbnail_error_fatal: true,
            apply_legacy: true,
            overrides: None,
        })
    }
}

pub(crate) fn deserialize_config_values(
    input: RawConfigValue,
) -> Result<ProjectSettingsBuilder, String> {
    deserialize_config_map(input)
}

pub(crate) fn deserialize_config_map<'de, D>(
    deserializer: D,
) -> Result<ProjectSettingsBuilder, String>
where
    D: Deserializer<'de>,
{
    deserialize_config_map_with_options(deserializer, false, true, true, None)
}

/// Deserializes canonical fields that already ran `PrintConfigDef::handle_legacy`
/// once, without applying explicit legacy rules a second time.
pub(crate) fn deserialize_legacy_normalized_config_map<'de, D>(
    deserializer: D,
) -> Result<ProjectSettingsBuilder, String>
where
    D: Deserializer<'de>,
{
    deserializer
        .deserialize_map(ProjectSettingsVisitor {
            apply_thumbnail: true,
            thumbnail_error_fatal: true,
            apply_legacy: false,
            overrides: None,
        })
        .map_err(|error| error.to_string())
}

pub(crate) fn deserialize_config_map_with_overrides<'de, D>(
    deserializer: D,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String>
where
    D: Deserializer<'de>,
{
    deserialize_config_map_with_options(deserializer, false, true, true, Some(overrides))
}

pub(crate) fn deserialize_project_builder_with_overrides<'de, D>(
    deserializer: D,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String>
where
    D: Deserializer<'de>,
{
    deserialize_config_map_with_options(deserializer, true, false, true, Some(overrides))
}

fn deserialize_config_map_with_options<'de, D>(
    deserializer: D,
    apply_thumbnail: bool,
    thumbnail_error_fatal: bool,
    apply_legacy: bool,
    overrides: Option<&ConfigOverrides>,
) -> Result<ProjectSettingsBuilder, String>
where
    D: Deserializer<'de>,
{
    deserializer
        .deserialize_map(ProjectSettingsVisitor {
            apply_thumbnail,
            thumbnail_error_fatal,
            apply_legacy,
            overrides,
        })
        .map_err(|error| error.to_string())
}

struct ProjectSettingsVisitor<'a> {
    apply_thumbnail: bool,
    thumbnail_error_fatal: bool,
    apply_legacy: bool,
    overrides: Option<&'a ConfigOverrides>,
}

impl<'de> Visitor<'de> for ProjectSettingsVisitor<'_> {
    type Value = ProjectSettingsBuilder;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Orca project settings")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut builder = ProjectSettingsBuilder::default();

        while let Some(key) = map.next_key::<Cow<'de, str>>()? {
            let skip_legacy = self
                .overrides
                .is_some_and(|overrides| overrides.cli_print_option_skips_legacy(&key));
            if self.apply_legacy
                && !skip_legacy
                && deserialize_project_field(&mut builder, &key, &mut map)?
            {
                continue;
            }
            if builder.deserialize_known_field(&key, &mut map)? {
                continue;
            }
            // OrcaSlicer's config loader ignores unknown option keys
            // (`Config.cpp set_deserialize` catches UnknownOptionException);
            // 3MFs written by newer slicers must still load.
            map.next_value::<serde::de::IgnoredAny>()?;
        }

        if self.apply_thumbnail
            && !self
                .overrides
                .is_some_and(|overrides| overrides.contains_key("thumbnails"))
        {
            if self.thumbnail_error_fatal {
                builder.apply_thumbnail_composite::<A::Error>()?;
            } else {
                let _ = builder.apply_thumbnail_composite::<A::Error>();
            }
        }
        Ok(builder)
    }
}
