use crate::{GenerationMetadata, SliceError, SlicedPlate, SlicerContext};

use super::{CliPlatesRequest, slice_project_plates_to_sink};

#[derive(Debug)]
pub enum CliPlateFailureKind {
    Selection,
    Slice(Box<SliceError>),
}

#[derive(Debug)]
pub struct CliPlateFailure {
    pub kind: CliPlateFailureKind,
    pub plate: u32,
    pub report: Box<SlicedPlate>,
}

impl From<SliceError> for CliPlateFailure {
    fn from(error: SliceError) -> Self {
        Self {
            kind: CliPlateFailureKind::Slice(Box::new(error)),
            plate: 0,
            report: Box::default(),
        }
    }
}

/// Precheck every selected 3MF plate before publishing any G-code. The sink
/// receives each completed plate in Native's order; an error stops the run.
pub fn slice_cli_project_plates(
    input: &[u8],
    request: CliPlatesRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    mut publish: impl FnMut(u32, &[u8], &SlicedPlate) -> Result<(), SliceError>,
) -> Result<(), CliPlateFailure> {
    slice_project_plates_to_sink(
        (input, None),
        (request, false),
        metadata,
        context,
        (
            |_, _, _| Ok(Vec::new()),
            |plate, gcode, report, _| publish(plate, &gcode, report),
        ),
    )
}

/// Streaming counterpart to [`slice_cli_project_plates`]: creates a sink per
/// plate via the first callback, streams finalized G-code chunks directly into
/// it, and hands the completed sink to the second callback.
pub fn slice_cli_project_plates_to_sink<S: crate::GCodeSink>(
    input: &[u8],
    request: CliPlatesRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    (mut make_sink, mut on_complete): (
        impl FnMut(u32, &SlicedPlate) -> Result<S, SliceError>,
        impl FnMut(u32, S, &SlicedPlate) -> Result<(), SliceError>,
    ),
) -> Result<(), CliPlateFailure> {
    slice_project_plates_to_sink(
        (input, None),
        (request, false),
        metadata,
        context,
        (
            |plate, _, report| make_sink(plate, report),
            |plate, sink, report, _| on_complete(plate, sink, report),
        ),
    )
}

impl crate::CliPresetProject {
    pub fn slice_plates(
        self,
        request: CliPlatesRequest<'_>,
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
        mut publish: impl FnMut(u32, &[u8], &SlicedPlate) -> Result<(), SliceError>,
    ) -> Result<(), CliPlateFailure> {
        let (input, loaded) = self.into_parts();
        slice_project_plates_to_sink(
            (input.as_slice(), loaded),
            (request, false),
            metadata,
            context,
            (
                |_, _, _| Ok(Vec::new()),
                |plate, gcode, report, _| publish(plate, &gcode, report),
            ),
        )
    }

    pub fn slice_plates_to_sink<S: crate::GCodeSink>(
        self,
        request: CliPlatesRequest<'_>,
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
        (mut make_sink, on_complete): (
            impl FnMut(u32, &SlicedPlate) -> Result<S, SliceError>,
            impl FnMut(u32, S, &SlicedPlate) -> Result<(), SliceError>,
        ),
    ) -> Result<(), CliPlateFailure> {
        self.slice_plates_to_sink_with_count(
            request,
            metadata,
            context,
            (|plate, _, report| make_sink(plate, report), on_complete),
        )
    }

    /// Like `slice_plates_to_sink`, with the selected plate count at each sink creation.
    pub fn slice_plates_to_sink_with_count<S: crate::GCodeSink>(
        self,
        request: CliPlatesRequest<'_>,
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
        (make_sink, mut on_complete): (
            impl FnMut(u32, usize, &SlicedPlate) -> Result<S, SliceError>,
            impl FnMut(u32, S, &SlicedPlate) -> Result<(), SliceError>,
        ),
    ) -> Result<(), CliPlateFailure> {
        let (input, loaded) = self.into_parts();
        slice_project_plates_to_sink(
            (input.as_slice(), loaded),
            (request, false),
            metadata,
            context,
            (make_sink, |plate, sink, report, _| {
                on_complete(plate, sink, report)
            }),
        )
    }

    /// Like `slice_plates_to_sink_with_count`, recording moves for statistics.
    pub fn slice_plates_to_sink_with_count_recorded<S: crate::GCodeSink>(
        self,
        (request, record_moves): (CliPlatesRequest<'_>, bool),
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
        callbacks: (
            impl FnMut(u32, usize, &SlicedPlate) -> Result<S, SliceError>,
            impl FnMut(u32, S, &SlicedPlate, &crate::GCodeProcessorResult) -> Result<(), SliceError>,
        ),
    ) -> Result<(), CliPlateFailure> {
        let (input, loaded) = self.into_parts();
        slice_project_plates_to_sink(
            (input.as_slice(), loaded),
            (request, record_moves),
            metadata,
            context,
            callbacks,
        )
    }
}
