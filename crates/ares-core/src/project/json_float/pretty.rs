//! Pretty JSON with the nlohmann `dump` float formatting (`MeshInspect.cpp:63`,
//! `save_mesh_summary` and plate metadata).

use std::io::{self, Write};

use serde_json::ser::{Formatter, PrettyFormatter};

use super::PlateJsonFormatter;

/// Pretty JSON with the nlohmann `dump` float formatting (`MeshInspect.cpp:63`,
/// `save_mesh_summary` and plate metadata).
pub struct PrettyNlohmannFormatter<'a>(pub PrettyFormatter<'a>);

/// Pretty-prints a value the way nlohmann `dump(2, ' ', false)` writes it:
/// serde_json's indentation and separators with nlohmann's Grisu2 float text.
pub(crate) fn write_pretty<W: ?Sized + Write, T: serde::Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), serde_json::Error> {
    let mut serializer = serde_json::Serializer::with_formatter(
        writer,
        PrettyNlohmannFormatter(PrettyFormatter::with_indent(b"  ")),
    );
    value.serialize(&mut serializer)
}

impl Formatter for PrettyNlohmannFormatter<'_> {
    fn write_f64<W>(&mut self, writer: &mut W, value: f64) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        <PlateJsonFormatter as Formatter>::write_f64(&mut PlateJsonFormatter, writer, value)
    }

    fn write_f32<W>(&mut self, writer: &mut W, value: f32) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        <PlateJsonFormatter as Formatter>::write_f32(&mut PlateJsonFormatter, writer, value)
    }

    fn begin_array<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.begin_array(writer)
    }

    fn end_array<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.end_array(writer)
    }

    fn begin_array_value<W>(&mut self, writer: &mut W, first: bool) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.begin_array_value(writer, first)
    }

    fn end_array_value<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.end_array_value(writer)
    }

    fn begin_object<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.begin_object(writer)
    }

    fn end_object<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.end_object(writer)
    }

    fn begin_object_key<W>(&mut self, writer: &mut W, first: bool) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.begin_object_key(writer, first)
    }

    fn begin_object_value<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.begin_object_value(writer)
    }

    fn end_object_value<W>(&mut self, writer: &mut W) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        self.0.end_object_value(writer)
    }
}

/// Pretty-print `value` with nlohmann `dump` float formatting.
pub fn pretty_json_with_nlohmann_floats<T: serde::Serialize>(
    value: &T,
    indent: &[u8],
) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(
        &mut bytes,
        PrettyNlohmannFormatter(PrettyFormatter::with_indent(indent)),
    );
    value.serialize(&mut serializer)?;
    Ok(bytes)
}
