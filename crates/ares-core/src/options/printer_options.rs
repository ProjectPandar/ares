mod gcode_source;
mod machine_envelope;
mod remaining;
mod wire;

use super::default_tolerance::PrintDefaults;
use super::option_group::OverlayOptionGroup;

pub(crate) use gcode_source::PrinterGCodeSourceOptionsBuilder;
pub use gcode_source::{
    ExtruderType, ExtruderTypes, ImexToolLayout, NozzleType, NullableInts, NullableNozzleTypes,
    PrinterGCodeSourceOptions, PrinterStructure, RetractLiftEnforces, WipeTowerType, ZHopType,
    ZHopTypes,
};
pub(crate) use machine_envelope::MachineEnvelopeOptionsBuilder;
pub use machine_envelope::{InputShaperType, MachineEnvelopeOptions};
pub(crate) use remaining::PrinterRemainingOptionsBuilder;
pub use remaining::{
    AuthorizationType, BedExcludeVolumeMode, BeltRotationAxis, DefaultBedType,
    ExtruderVariantLists, FanDirection, ImexVizTheme, NozzleVolumeType, NozzleVolumeTypes,
    NullableFloats, PrintHostType, PrinterModel, PrinterNotes, PrinterRemainingOptions, RemapAxis,
    ThumbnailDefinitions,
};

#[derive(Clone, Debug, PartialEq)]
pub struct PrinterOptions {
    pub machine: MachineEnvelopeOptions,
    pub gcode: PrinterGCodeSourceOptions,
    pub remaining: PrinterRemainingOptions,
}

impl PrinterOptions {
    pub(crate) fn keep_print_defaults(&mut self) {
        self.gcode.keep_print_defaults();
        self.remaining.keep_print_defaults();
    }
}

impl Default for PrinterOptions {
    fn default() -> Self {
        PrinterOptionsBuilder::default().resolve()
    }
}

impl<'de> serde::Deserialize<'de> for PrinterOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(PrinterVisitor)
    }
}

struct PrinterVisitor;

impl<'de> serde::de::Visitor<'de> for PrinterVisitor {
    type Value = PrinterOptions;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Orca printer options")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut builder = PrinterOptionsBuilder::default();
        while let Some(key) = map.next_key::<String>()? {
            if !builder.deserialize_known_field(&key, &mut map)? {
                return Err(serde::de::Error::custom(format!(
                    "unknown Orca printer option {key}"
                )));
            }
        }
        Ok(builder.resolve())
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct PrinterOptionsBuilder {
    machine: MachineEnvelopeOptionsBuilder,
    gcode: PrinterGCodeSourceOptionsBuilder,
    remaining: PrinterRemainingOptionsBuilder,
}

impl PrinterOptionsBuilder {
    pub(crate) fn apply_present(self, target: &mut PrinterOptions) {
        self.machine.apply_present(&mut target.machine);
        self.gcode.apply_present(&mut target.gcode);
        self.remaining.apply_present(&mut target.remaining);
    }

    pub(crate) fn overlay(&mut self, child: Self) {
        let Self {
            machine,
            gcode,
            remaining,
        } = child;
        self.machine.overlay(machine);
        self.gcode.overlay(gcode);
        self.remaining.overlay(remaining);
    }

    pub(crate) fn is_known_field(key: &str) -> bool {
        MachineEnvelopeOptionsBuilder::is_known_field(key)
            || PrinterGCodeSourceOptionsBuilder::is_known_field(key)
            || PrinterRemainingOptionsBuilder::is_known_field(key)
    }

    pub(crate) fn deserialize_known_field<'de, A>(
        &mut self,
        key: &str,
        map: &mut A,
    ) -> Result<bool, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        if self.machine.deserialize_known_field(key, map)?
            || self.gcode.deserialize_known_field(key, map)?
        {
            Ok(true)
        } else {
            self.remaining.deserialize_known_field(key, map)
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
        if MachineEnvelopeOptionsBuilder::is_known_field(key) {
            self.machine.deserialize_known_value(key, deserializer)
        } else if PrinterGCodeSourceOptionsBuilder::is_known_field(key) {
            self.gcode.deserialize_known_value(key, deserializer)
        } else {
            self.remaining.deserialize_known_value(key, deserializer)
        }
    }

    pub(crate) fn validate_known_value<'de, D>(key: &str, deserializer: D) -> Result<bool, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if MachineEnvelopeOptionsBuilder::is_known_field(key) {
            MachineEnvelopeOptionsBuilder::validate_known_value(key, deserializer)
        } else if PrinterGCodeSourceOptionsBuilder::is_known_field(key) {
            PrinterGCodeSourceOptionsBuilder::validate_known_value(key, deserializer)
        } else {
            PrinterRemainingOptionsBuilder::validate_known_value(key, deserializer)
        }
    }

    pub(crate) fn normalize_present_thumbnails(
        &mut self,
    ) -> Result<(), crate::ThumbnailParseError> {
        self.remaining.normalize_present_thumbnails()
    }

    pub(crate) fn present_thumbnails(&self) -> Option<&str> {
        self.remaining.present_thumbnails()
    }

    pub(crate) fn resolve(self) -> PrinterOptions {
        PrinterOptions {
            machine: self.machine.resolve(),
            gcode: self.gcode.resolve(),
            remaining: self.remaining.resolve(),
        }
    }
}
