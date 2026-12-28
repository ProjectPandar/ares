//! `record_exit_reson` (`OrcaSlicer.cpp:535-586` at v2.5.0-beta `345efec64`): the Linux-only
//! result.json of a failure or a success, with sorted keys and the tab-indented `dump(1, '\t')`
//! plus a trailing newline. Write failures are swallowed like the upstream `catch (...)`.

use std::{fs, path::Path};

use serde::Serialize;

/// One entry of `sliced_info.warnings` (`cli_record_warning`, `OrcaSlicer.cpp:505-518`).
#[derive(Clone)]
pub(super) enum CliWarning {
    /// `cli_report_config_substitutions` (`:520-534`): a value the 3MF load replaced.
    ConfigValueSubstituted {
        file: String,
        substitution: ares_core::ConfigSubstitution,
    },
    /// `OrcaSlicer.cpp:7150-7160`: noncritical PrintObject step warnings.
    SlicingWarningNonCritical { plate_id: u32, text: String },
}

/// One `sliced_plates` entry (`sliced_plate_info_t`, `OrcaSlicer.cpp:245-251`).
#[derive(Clone)]
pub(super) struct SlicedPlateEntry {
    pub(super) id: u32,
    pub(super) sliced_time: i64,
    pub(super) triangle_count: usize,
    pub(super) warning_message: String,
}

pub(super) struct ResultJson<'a> {
    pub(super) return_code: i32,
    pub(super) error_string: &'a str,
    pub(super) plate_index: u32,
    pub(super) layer_height: f64,
    pub(super) wall_loops: i32,
    pub(super) sparse_infill_density: f64,
    pub(super) strict_mode: bool,
    pub(super) upward_machines: &'a [String],
    pub(super) downward_machines: &'a [String],
    pub(super) sliced_count: Option<u32>,
    pub(super) sliced_plates: &'a [SlicedPlateEntry],
    pub(super) warnings: &'a [CliWarning],
}

impl ResultJson<'_> {
    /// Writes result.json beside `output`. `warnings` and `strict_mode` are always written
    /// (`:573-574`).
    pub(super) fn write(&self, output: &Path) -> Result<(), serde_json::Error> {
        let downward = if self.downward_machines.is_empty() {
            String::new()
        } else {
            format!(
                "\t\"downward_compatible_machine\": {},\n",
                pretty(&self.downward_machines)?.replace('\n', "\n\t")
            )
        };
        let upward = if self.upward_machines.is_empty() {
            String::new()
        } else {
            format!(
                "\t\"upward_compatible_machine\": {},\n",
                pretty(&self.upward_machines)?.replace('\n', "\n\t")
            )
        };
        let body = format!(
            "{{\n{downward}\t\"error_string\": {},\n\t\"export_time\": 0,\n\t\"layer_height\": {:?},\n\t\
             \"plate_index\": {},\n\t\"prepare_time\": 0,\n\t\"return_code\": {},\n{}{}\t\
             \"sparse_infill_density\": {:?},\n\t\"strict_mode\": {},\n{upward}\t\
             \"wall_loops\": {},\n\t\"warnings\": {}\n}}\n",
            serde_json::to_string(self.error_string)?,
            self.layer_height,
            self.plate_index,
            self.return_code,
            self.sliced_count_entry()?,
            self.sliced_plates_entry()?,
            self.sparse_infill_density,
            self.strict_mode,
            self.wall_loops,
            self.warnings_array()?,
        );
        let directory = output
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let _ = fs::write(directory.join("result.json"), body);
        Ok(())
    }

    /// `j["sliced_count"]`, present once repetitions duplicated instances (`:8130`).
    fn sliced_count_entry(&self) -> Result<String, serde_json::Error> {
        let Some(count) = self.sliced_count else {
            return Ok(String::new());
        };
        Ok(format!(
            "\t\"sliced_count\": {},\n",
            serde_json::to_string(&count.to_string())?
        ))
    }

    /// `j["sliced_plates"]`, only present once a plate is pushed (`:560-569`).
    fn sliced_plates_entry(&self) -> Result<String, serde_json::Error> {
        if self.sliced_plates.is_empty() {
            return Ok(String::new());
        }
        let entries = self
            .sliced_plates
            .iter()
            .map(|plate| {
                Ok(format!(
                    "\t\t{{\n\t\t\t\"id\": {},\n\t\t\t\"sliced_time\": {},\n\t\t\t\
                     \"sliced_time_with_cache\": 0,\n\t\t\t\"triangle_count\": {},\n\t\t\t\
                     \"warning_message\": {}\n\t\t}}",
                    plate.id,
                    plate.sliced_time,
                    plate.triangle_count,
                    serde_json::to_string(&plate.warning_message)?
                ))
            })
            .collect::<Result<Vec<_>, serde_json::Error>>()?;
        Ok(format!(
            "\t\"sliced_plates\": [\n{}\n\t],\n",
            entries.join(",\n")
        ))
    }

    /// `j["warnings"]`: `[]`, or one sorted-key object per entry.
    fn warnings_array(&self) -> Result<String, serde_json::Error> {
        if self.warnings.is_empty() {
            return Ok("[]".to_owned());
        }
        let entries = self
            .warnings
            .iter()
            .map(|warning| match warning {
                CliWarning::ConfigValueSubstituted { file, substitution } => Ok(format!(
                    "\t\t{{\n\t\t\t\"class\": \"config_value_substituted\",\n\t\t\t\"file\": {},\n\t\t\t\
                     \"key\": {},\n\t\t\t\"new_value\": {},\n\t\t\t\"old_value\": {}\n\t\t}}",
                    serde_json::to_string(file)?,
                    serde_json::to_string(&substitution.key)?,
                    serde_json::to_string(&substitution.new_value)?,
                    serde_json::to_string(&substitution.old_value)?,
                )),
                CliWarning::SlicingWarningNonCritical { plate_id, text } => Ok(format!(
                    "\t\t{{\n\t\t\t\"class\": \"slicing_warning_non_critical\",\n\t\t\t\
                     \"plate_id\": {plate_id},\n\t\t\t\"text\": {}\n\t\t}}",
                    serde_json::to_string(text)?,
                )),
            })
            .collect::<Result<Vec<_>, serde_json::Error>>()?;
        Ok(format!("[\n{}\n\t]", entries.join(",\n")))
    }
}

impl SlicedPlateEntry {
    pub(super) fn from_plate(id: u32, plate: &ares_core::SlicedPlate) -> Self {
        Self {
            id,
            sliced_time: 0,
            triangle_count: plate.triangle_count,
            warning_message: plate
                .warnings
                .last()
                .map(|warning| warning.message.clone())
                .unwrap_or_default(),
        }
    }
}

pub(super) fn write_plate_batch(
    output: &Path,
    (plate_index, strict_mode): (u32, bool),
    mut warnings: Vec<CliWarning>,
    (upward_machines, downward_machines): (&[String], &[String]),
    completed: &[(u32, ares_core::SlicedPlate)],
) {
    let (layer_height, wall_loops, sparse_infill_density) =
        completed.last().map_or((0.0, 0, 0.0), |(_, plate)| {
            (
                plate.layer_height,
                plate.wall_loops,
                plate.sparse_infill_density,
            )
        });
    let sliced_plates = completed
        .iter()
        .map(|(id, plate)| SlicedPlateEntry::from_plate(*id, plate))
        .collect::<Vec<_>>();
    warnings.extend(
        completed
            .iter()
            .flat_map(|(id, plate)| slicing_warnings(*id, plate.warnings.clone())),
    );
    let _ = ResultJson {
        return_code: 0,
        error_string: "Success.",
        plate_index,
        layer_height,
        wall_loops,
        sparse_infill_density,
        strict_mode,
        upward_machines,
        downward_machines,
        sliced_count: completed.last().and_then(|(_, plate)| plate.sliced_count),
        sliced_plates: &sliced_plates,
        warnings: &warnings,
    }
    .write(output);
}

/// A successful 3MF slice of one plate: `record_exit_reson(outfile_dir, 0, plate_to_slice, …)`
/// at the end of the run (`OrcaSlicer.cpp:8126-8136`). `plate_to_slice` is the selected plate.
pub(super) struct Success<'a> {
    pub(super) strict_mode: bool,
    pub(super) output: &'a Path,
    pub(super) plate: u32,
    pub(super) plate_index: u32,
    pub(super) sliced_plate: ares_core::SlicedPlate,
    pub(super) upward_machines: &'a [String],
    pub(super) downward_machines: &'a [String],
}

impl Success<'_> {
    pub(super) fn write(self, warnings: Vec<CliWarning>) {
        self.write_with_plate(true, warnings);
    }

    pub(super) fn write_report_only(self, warnings: Vec<CliWarning>) {
        self.write_with_plate(false, warnings);
    }

    pub(super) fn write_with_plate(self, include_plate: bool, mut warnings: Vec<CliWarning>) {
        let warning_message = self
            .sliced_plate
            .warnings
            .last()
            .map(|warning| warning.message.clone())
            .unwrap_or_default();
        warnings.extend(slicing_warnings(self.plate, self.sliced_plate.warnings));
        let sliced_plates = if include_plate {
            vec![SlicedPlateEntry {
                id: self.plate,
                sliced_time: 0,
                triangle_count: self.sliced_plate.triangle_count,
                warning_message,
            }]
        } else {
            Vec::new()
        };
        let _ = ResultJson {
            return_code: 0,
            error_string: "Success.",
            plate_index: self.plate_index,
            layer_height: self.sliced_plate.layer_height,
            wall_loops: self.sliced_plate.wall_loops,
            sparse_infill_density: self.sliced_plate.sparse_infill_density,
            strict_mode: self.strict_mode,
            upward_machines: self.upward_machines,
            downward_machines: self.downward_machines,
            sliced_count: self.sliced_plate.sliced_count,
            sliced_plates: &sliced_plates,
            warnings: &warnings,
        }
        .write(self.output);
    }
}

pub(super) fn substitution_records(
    file: &str,
    substitutions: impl IntoIterator<Item = ares_core::ConfigSubstitution>,
) -> impl Iterator<Item = CliWarning> {
    substitutions
        .into_iter()
        .map(move |substitution| CliWarning::ConfigValueSubstituted {
            file: file.to_owned(),
            substitution,
        })
}

pub(super) fn write_action_result(
    output: &Path,
    (return_code, error_string): (i32, &str),
    (plate_index, strict_mode): (u32, bool),
    upward_machines: &[String],
    warnings: &[CliWarning],
) {
    write_action_result_with_downward(
        output,
        (return_code, error_string),
        (plate_index, strict_mode),
        (upward_machines, &[]),
        warnings,
    );
}

pub(super) fn write_action_result_with_downward(
    output: &Path,
    (return_code, error_string): (i32, &str),
    (plate_index, strict_mode): (u32, bool),
    (upward_machines, downward_machines): (&[String], &[String]),
    warnings: &[CliWarning],
) {
    let _ = ResultJson {
        return_code,
        error_string,
        plate_index,
        strict_mode,
        layer_height: 0.0,
        wall_loops: 0,
        sparse_infill_density: 0.0,
        upward_machines,
        downward_machines,
        sliced_count: None,
        sliced_plates: &[],
        warnings,
    }
    .write(output);
}

pub(super) fn slicing_warnings(
    plate_id: u32,
    warnings: Vec<ares_core::PrintWarning>,
) -> impl Iterator<Item = CliWarning> {
    warnings
        .into_iter()
        .filter_map(move |warning| match warning.level {
            ares_core::WarningLevel::NonCritical => Some(CliWarning::SlicingWarningNonCritical {
                plate_id,
                text: warning.message,
            }),
            ares_core::WarningLevel::Critical => None,
        })
}

/// `value` as `serde_json` pretty-prints it with tab indentation.
fn pretty(value: &impl Serialize) -> Result<String, serde_json::Error> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes, formatter,
    ))?;
    Ok(String::from_utf8(bytes).expect("JSON serializer emits UTF-8"))
}
