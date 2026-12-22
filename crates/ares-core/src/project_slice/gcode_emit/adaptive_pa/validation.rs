//! `AdaptivePAProcessor.cpp:333-440`: adaptive PA model field trimming,
//! validation and measurement detection.

use std::fmt;

use super::number;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AdaptivePaModelError {
    line: usize,
    kind: ModelErrorKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ModelErrorKind {
    OnlyNumbersCommasDots,
    ThreeValues,
    MissingPa,
    MissingFlow,
    MissingAcceleration,
    PaMustBeLessThanTwo,
    FlowGreaterThanPa,
    AccelerationGreaterThanFlow,
    InvalidNumericValue,
}

impl AdaptivePaModelError {
    fn new(line: usize, kind: ModelErrorKind) -> Self {
        Self { line, kind }
    }
}

impl fmt::Display for AdaptivePaModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Line {}: ", self.line)?;
        formatter.write_str(match self.kind {
            ModelErrorKind::OnlyNumbersCommasDots => "only numbers, commas and dots are allowed",
            ModelErrorKind::ThreeValues => {
                "must contain exactly 3 comma-separated values (PA, flow, acceleration)"
            }
            ModelErrorKind::MissingPa => "missing PA value",
            ModelErrorKind::MissingFlow => "missing flow value",
            ModelErrorKind::MissingAcceleration => "missing acceleration value",
            ModelErrorKind::PaMustBeLessThanTwo => "PA value must be less than 2",
            ModelErrorKind::FlowGreaterThanPa => "flow value must be greater than PA value",
            ModelErrorKind::AccelerationGreaterThanFlow => {
                "acceleration value must be greater than flow value"
            }
            ModelErrorKind::InvalidNumericValue => "invalid numeric value",
        })
    }
}

// Matches `std::getline(stream, field, ',')`: a trailing delimiter does not
// produce a final empty field.
fn comma_fields(line: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let mut rest = line;
    while let Some((field, tail)) = rest.split_once(',') {
        fields.push(field);
        rest = tail;
    }
    if !rest.is_empty() {
        fields.push(rest);
    }
    fields
}

fn trim_adaptive_pa_model_fields(line: &str) -> String {
    let fields: Vec<_> = comma_fields(line)
        .into_iter()
        .map(|field| field.trim_matches(|c| matches!(c, ' ' | '\t' | '\r')))
        .collect();
    fields.join(",")
}

pub(crate) fn validate_adaptive_pa_model(model_str: &str) -> Result<(), AdaptivePaModelError> {
    if model_str.is_empty() {
        return Ok(());
    }
    for (index, raw_line) in model_str.split_terminator('\n').enumerate() {
        let line_number = index + 1;
        let line = trim_adaptive_pa_model_fields(raw_line);
        if line.is_empty() {
            continue;
        }
        if line
            .chars()
            .any(|c| !c.is_ascii_digit() && c != ',' && c != '.')
        {
            return Err(AdaptivePaModelError::new(
                line_number,
                ModelErrorKind::OnlyNumbersCommasDots,
            ));
        }
        if line.bytes().filter(|&byte| byte == b',').count() != 2 {
            return Err(AdaptivePaModelError::new(
                line_number,
                ModelErrorKind::ThreeValues,
            ));
        }
        let fields = comma_fields(&line);
        let parse = |value: &str| {
            number::parse(value).ok_or_else(|| {
                AdaptivePaModelError::new(line_number, ModelErrorKind::InvalidNumericValue)
            })
        };
        let pa_value = fields
            .first()
            .copied()
            .ok_or_else(|| AdaptivePaModelError::new(line_number, ModelErrorKind::MissingPa))?;
        let pa = parse(pa_value)?;
        let flow_value = fields
            .get(1)
            .copied()
            .ok_or_else(|| AdaptivePaModelError::new(line_number, ModelErrorKind::MissingFlow))?;
        let flow = parse(flow_value)?;
        let accel_value = fields.get(2).copied().ok_or_else(|| {
            AdaptivePaModelError::new(line_number, ModelErrorKind::MissingAcceleration)
        })?;
        let accel = parse(accel_value)?;
        if pa >= 2.0 {
            return Err(AdaptivePaModelError::new(
                line_number,
                ModelErrorKind::PaMustBeLessThanTwo,
            ));
        }
        if flow <= pa {
            return Err(AdaptivePaModelError::new(
                line_number,
                ModelErrorKind::FlowGreaterThanPa,
            ));
        }
        if accel <= flow {
            return Err(AdaptivePaModelError::new(
                line_number,
                ModelErrorKind::AccelerationGreaterThanFlow,
            ));
        }
    }
    Ok(())
}

pub(crate) fn adaptive_pa_model_has_measurements(model_str: &str) -> bool {
    model_str
        .split_terminator('\n')
        .any(|line| comma_fields(line).into_iter().any(number::strtod_nonzero))
}
