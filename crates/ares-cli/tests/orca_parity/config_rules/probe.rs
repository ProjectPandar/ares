use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::cases::Case;
use super::compare::compare;
use super::probe_case::{case_json, rust_outcome};

const CHUNK: usize = 250;

fn run_chunk(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let input = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
    {
        let mut writer = std::io::BufWriter::new(input.as_file());
        for case in cases {
            serde_json::to_writer(&mut writer, &case_json(case))
                .map_err(|error| error.to_string())?;
            writer.write_all(b"\n").map_err(|error| error.to_string())?;
        }
        writer.flush().map_err(|error| error.to_string())?;
    }
    let output = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
    let status = Command::new(probe)
        .stdin(File::open(input.path()).map_err(|error| error.to_string())?)
        .stdout(
            output
                .as_file()
                .try_clone()
                .map_err(|error| error.to_string())?,
        )
        .stderr(std::process::Stdio::inherit())
        .status()
        .map_err(|error| format!("spawn probe: {error}"))?;
    if !status.success() {
        return Err(format!("probe exited with {status}"));
    }
    let reader = BufReader::new(File::open(output.path()).map_err(|error| error.to_string())?);
    let mut outputs = reader.lines();
    let mut errors = Vec::new();
    for case in cases {
        let line = outputs
            .next()
            .ok_or_else(|| format!("probe output ended before {}", case.label))?
            .map_err(|error| error.to_string())?;
        let probe: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        let outcome = match rust_outcome(case) {
            Ok(outcome) => outcome,
            Err(error) => {
                errors.push(format!(
                    "{}: {error}; case config {:?} facts {:?}",
                    case.label, case.config, case.facts
                ));
                continue;
            }
        };
        if let Err(error) = compare(&probe, &outcome) {
            errors.push(format!(
                "{}: {error}\n  config={:?}\n  facts={:?}",
                case.label, case.config, case.facts
            ));
        }
    }
    if outputs.next().is_some() {
        return Err("probe emitted more lines than cases".to_owned());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        let total = errors.len();
        errors.truncate(12);
        if total > 12 {
            errors.push(format!("... {} more mismatches in this chunk", total - 12));
        }
        Err(errors.join("\n"))
    }
}

pub fn check_cases(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let mut errors = Vec::new();
    for (chunk_index, chunk) in cases.chunks(CHUNK).enumerate() {
        if let Err(error) = run_chunk(probe, chunk) {
            errors.push(format!("chunk {chunk_index}: {error}"));
            if errors.len() >= 4 {
                break;
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
