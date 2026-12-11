//! Serialization of the paint summary document: nlohmann
//! `dump(2, ' ', false, error_handler_t::replace)` plus a newline, with
//! float formatting from the shared Grisu2 port (`json_float`).

use std::io::{self, Write};

use serde_json::ser::{Formatter, PrettyFormatter};

use super::paint_summary;
use crate::{SliceError, project::Project, project::json_float::PlateJsonFormatter};

/// The paint summary document serialized the way upstream prints it.
pub fn paint_summary_json(project: &Project, sources: &[String]) -> Result<String, SliceError> {
    let summary = paint_summary(project, sources)?;
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(
        &mut bytes,
        PrettyNlohmannFormatter(PrettyFormatter::with_indent(b"  ")),
    );
    serde::Serialize::serialize(&summary, &mut serializer)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    bytes.push(b'\n');
    Ok(String::from_utf8(bytes).expect("formatter emits valid UTF-8"))
}

/// Pretty structure from `PrettyFormatter`; float digits and exponent form
/// from the plate metadata formatter, which ports nlohmann `to_chars`.
struct PrettyNlohmannFormatter<'a>(PrettyFormatter<'a>);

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
