mod gcode_source;
mod preset_source;
mod print_source;
mod wire;

use std::fmt;

use super::option_group::OverlayOptionGroup;
use serde::{Deserialize, Deserializer, de::Visitor};

pub(crate) use gcode_source::ProjectGCodeSourceOptionsBuilder;
pub use gcode_source::{ProjectFilamentMapMode, ProjectGCodeSourceOptions};
pub use preset_source::ProjectPresetSourceOptions;
pub(crate) use preset_source::ProjectPresetSourceOptionsBuilder;
pub(crate) use print_source::ProjectPrintSourceOptionsBuilder;
pub use print_source::{ProjectBedType, ProjectPrimeVolumeMode, ProjectPrintSourceOptions};

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectRuntimeOptions {
    pub gcode: ProjectGCodeSourceOptions,
    pub print: ProjectPrintSourceOptions,
    pub preset: ProjectPresetSourceOptions,
}

impl Default for ProjectRuntimeOptions {
    fn default() -> Self {
        ProjectRuntimeOptionsBuilder::default().resolve()
    }
}

impl<'de> Deserialize<'de> for ProjectRuntimeOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(ProjectRuntimeVisitor)
    }
}

struct ProjectRuntimeVisitor;

impl<'de> Visitor<'de> for ProjectRuntimeVisitor {
    type Value = ProjectRuntimeOptions;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Orca project runtime options")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut builder = ProjectRuntimeOptionsBuilder::default();
        while let Some(key) = map.next_key::<String>()? {
            if !builder.deserialize_known_field(&key, &mut map)? {
                return Err(serde::de::Error::custom(format!(
                    "unknown Orca project runtime option {key}"
                )));
            }
        }
        Ok(builder.resolve())
    }
}

#[derive(Default)]
pub(crate) struct ProjectRuntimeOptionsBuilder {
    gcode: ProjectGCodeSourceOptionsBuilder,
    print: ProjectPrintSourceOptionsBuilder,
    preset: ProjectPresetSourceOptionsBuilder,
}

impl ProjectRuntimeOptionsBuilder {
    pub(crate) fn apply_present(self, target: &mut ProjectRuntimeOptions) {
        self.gcode.apply_present(&mut target.gcode);
        self.print.apply_present(&mut target.print);
        self.preset.apply_present(&mut target.preset);
    }

    pub(crate) fn overlay(&mut self, child: Self) {
        self.gcode.overlay(child.gcode);
        self.print.overlay(child.print);
        self.preset.overlay(child.preset);
    }

    pub(crate) fn is_known_field(key: &str) -> bool {
        ProjectGCodeSourceOptionsBuilder::is_known_field(key)
            || ProjectPrintSourceOptionsBuilder::is_known_field(key)
            || ProjectPresetSourceOptionsBuilder::is_known_field(key)
    }

    pub(crate) fn deserialize_known_field<'de, A>(
        &mut self,
        key: &str,
        map: &mut A,
    ) -> Result<bool, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        if self.gcode.deserialize_known_field(key, map)?
            || self.print.deserialize_known_field(key, map)?
        {
            Ok(true)
        } else {
            self.preset.deserialize_known_field(key, map)
        }
    }

    pub(crate) fn deserialize_known_value<'de, D>(
        &mut self,
        key: &str,
        deserializer: D,
    ) -> Result<bool, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if ProjectGCodeSourceOptionsBuilder::is_known_field(key) {
            self.gcode.deserialize_known_value(key, deserializer)
        } else if ProjectPrintSourceOptionsBuilder::is_known_field(key) {
            self.print.deserialize_known_value(key, deserializer)
        } else {
            self.preset.deserialize_known_value(key, deserializer)
        }
    }

    pub(crate) fn validate_known_value<'de, D>(key: &str, deserializer: D) -> Result<bool, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if ProjectGCodeSourceOptionsBuilder::is_known_field(key) {
            ProjectGCodeSourceOptionsBuilder::validate_known_value(key, deserializer)
        } else if ProjectPrintSourceOptionsBuilder::is_known_field(key) {
            ProjectPrintSourceOptionsBuilder::validate_known_value(key, deserializer)
        } else {
            ProjectPresetSourceOptionsBuilder::validate_known_value(key, deserializer)
        }
    }

    pub(crate) fn resolve(self) -> ProjectRuntimeOptions {
        ProjectRuntimeOptions {
            gcode: self.gcode.resolve(),
            print: self.print.resolve(),
            preset: self.preset.resolve(),
        }
    }
}
