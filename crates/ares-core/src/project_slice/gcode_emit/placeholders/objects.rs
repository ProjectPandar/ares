use super::super::motion::format::ostream_with_precision;
use super::super::value::{self, Value};

/// `PrintBase::update_object_placeholders` (`PrintBase.cpp:37-76`), invoked by
/// `GCode::do_export` (`GCode.cpp:3588`) and `PrintBase::output_filename` (`:88`).
pub(in crate::project_slice::gcode_emit) fn insert_object_placeholders(
    config: &mut value::Config,
    project: &crate::project::Project,
    fallback_input_file: Option<&str>,
) -> String {
    let mut first_name = None;
    let mut input_file: Option<String> = None;
    let mut instances = 0_i64;
    let mut scales = Vec::new();
    for object in project.objects() {
        let mut printable = None;
        for instance in object
            .instances()
            .iter()
            .filter(|instance| instance.is_printable())
        {
            instances += 1;
            printable = Some(instance);
        }
        let Some(instance) = printable else { continue };
        first_name.get_or_insert(object.name());
        if input_file.is_none() {
            let candidate = if object.name().is_empty() {
                let path = object.source_model_path();
                if !project.documents().source_filename.is_empty()
                    && (path.is_empty() || path.starts_with("3D/"))
                {
                    project.documents().source_filename.as_str()
                } else {
                    path
                }
            } else {
                object.name()
            };
            if !candidate.is_empty() {
                input_file = Some(candidate.to_owned());
            }
        }
        let [x, y, z] = crate::plater::transformation::scaling_factor(instance.transform())
            .map(|n| ostream_with_precision(n * 100.0, 17));
        scales.push(Value::String(format!("x:{x}% y:{y}% z:{z}%")));
    }
    config.insert("num_objects", Value::Integer(scales.len() as i64));
    config.insert("num_instances", Value::Integer(instances));
    config.insert("scale", Value::List(scales));
    config.insert(
        "first_object_name",
        Value::String(first_name.unwrap_or_default().to_owned()),
    );
    let name = input_file
        .as_deref()
        .or(fallback_input_file)
        .unwrap_or_default();
    if !name.is_empty() || fallback_input_file.is_some() {
        let file = name.rsplit('/').next().unwrap_or_default();
        let base = file.rsplit_once('.').map_or(file, |(base, _)| base);
        config.insert("input_filename", Value::String(format!("{base}.gcode")));
        config.insert("input_filename_base", Value::String(base.to_owned()));
        return base.to_owned();
    }
    String::new()
}
