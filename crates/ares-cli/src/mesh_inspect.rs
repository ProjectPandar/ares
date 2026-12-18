//! `--inspect-mesh` action and the CLI-owned JSON producer (`MeshInspect.cpp:23-63`).

use std::{fs, io, io::Write, path::Path};

use ares_core::{
    CliPresetProject, Point3d, Project, ProjectObject, ProjectVolumeType, Transform3d,
    lay_on_face_planes,
};
use serde_json::{Map, Value, json};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

const NOTE: &str = "Lengths in mm. bbox_object and the plane normals and centers are in object coordinates: the parts as currently transformed, without the instance transformation. --ground-face-normal and --ground-face-point take values in these coordinates. area_mm2 uses instance 0's scale, bbox_world is instance 0 on the plate.";
const MAX_PLANES: usize = 8;

pub(super) fn run(args: DirectSliceArgs) -> Result<(), CliFailure> {
    let output = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    #[cfg(target_os = "linux")]
    let report = output.join("result.json");
    if let Some(action) = incompatible_action(&args) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            format!("--inspect-mesh cannot be combined with --{action}\n"),
        ));
    }
    if args.inputs.is_empty() {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            "--inspect-mesh needs an input file or --load-assemble-list\n".to_owned(),
        ));
    }
    if args
        .inputs
        .iter()
        .all(|path| crate::input_extension(path).as_deref() == Some("stl"))
    {
        write_stl_models_summary(&args, output)?;
        #[cfg(target_os = "linux")]
        crate::result_json::write_action_result(
            &report,
            (0, "Success."),
            (0, args.strict),
            &[],
            &[],
        );
        return Ok(());
    }
    if args.inputs.len() != 1 {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            "--inspect-mesh accepts one input file\n".to_owned(),
        ));
    }

    let input_path = &args.inputs[0];
    let input = fs::read(input_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            CliFailure::missing_input(
                input_path,
                #[cfg(target_os = "linux")]
                &output.join("plate_1.gcode"),
            )
        } else {
            error.into()
        }
    })?;
    let extension = crate::input_extension(input_path);
    if extension.as_deref() == Some("3mf") {
        let admitted = CliPresetProject::open(&input, args.allow_newer_file).map_err(|error| {
            slice_error_to_failure(
                error,
                &output.join("plate_1.gcode"),
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        let project = admitted.project().ok_or_else(|| {
            CliFailure::from(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a saved 3MF project",
            ))
        })?;
        let resolved = crate::positional_warnings::resolve_input(input_path);
        write_project_summary(project, &[resolved.to_string_lossy().into_owned()])?;
    } else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--inspect-mesh requires .stl or .3mf input",
        )
        .into());
    }
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(&report, (0, "Success."), (0, args.strict), &[], &[]);
    Ok(())
}

fn write_stl_models_summary(args: &DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    let settings_files = crate::preset_sources::read_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
    )?;
    let filament_files = crate::preset_sources::read_preset_files(
        args.load_filaments.as_deref().unwrap_or_default(),
    )?;
    let settings = crate::preset_sources::as_load_settings_files(&settings_files);
    let filaments = crate::preset_sources::as_load_settings_files(&filament_files);
    let loaded_sources = crate::preset_sources::sources_for_slice(
        None,
        settings.iter().chain(&filaments).copied(),
        output,
        #[cfg(target_os = "linux")]
        0,
    )?;
    let mut inputs: Vec<(Vec<u8>, String)> = Vec::with_capacity(args.inputs.len());
    let mut sources: Vec<String> = Vec::with_capacity(args.inputs.len());
    for input_path in &args.inputs {
        let input = fs::read(input_path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CliFailure::missing_input(
                    input_path,
                    #[cfg(target_os = "linux")]
                    &output.join("plate_1.gcode"),
                )
            } else {
                error.into()
            }
        })?;
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl")
            .to_owned();
        inputs.push((input, filename));
        let resolved = crate::positional_warnings::resolve_input(input_path);
        sources.push(resolved.to_string_lossy().into_owned());
    }
    let refs: Vec<(&[u8], &str)> = inputs
        .iter()
        .map(|(input, filename)| (input.as_slice(), filename.as_str()))
        .collect();
    let project =
        ares_core::load_cli_inspect_project(&refs, Some(&loaded_sources), &settings, &filaments)
            .map_err(|error| {
                slice_error_to_failure(
                    error,
                    &output.join("plate_1.gcode"),
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
    write_project_summary(&project, &sources)
}

fn write_project_summary(project: &Project, sources: &[String]) -> Result<(), CliFailure> {
    let mut objects = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        objects.push(object_summary(object));
    }
    let root = json!({
        "sources": sources,
        "note": NOTE,
        "objects": objects,
    });
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer_pretty(&mut stdout, &root)?;
    stdout.write_all(b"\n")?;
    stdout.flush()?;
    Ok(())
}

fn object_summary(object: &ProjectObject) -> Value {
    let mut summary = Map::new();
    summary.insert("name".to_owned(), Value::String(object.name().to_owned()));
    summary.insert(
        "triangle_count".to_owned(),
        json!(
            object
                .volumes()
                .iter()
                .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
                .map(|volume| volume.mesh().triangles().len())
                .sum::<usize>()
        ),
    );
    summary.insert("instance_count".to_owned(), json!(object.instances().len()));
    summary.insert("bbox_object".to_owned(), bounding_box(object, None));
    if let Some(instance) = object.instances().first() {
        let instance_transform = instance.transform();
        let planes = lay_on_face_planes(object, instance_transform.without_translation());
        let mut plane_values = Vec::with_capacity(planes.len().min(MAX_PLANES));
        for plane in planes.iter().take(MAX_PLANES) {
            plane_values.push(json!({
                "normal": plane.normal,
                "area_mm2": (f64::from(plane.area) * 1000.0).round() / 1000.0,
                "center": point(plane.center),
            }));
        }
        let offset = instance_transform.to_column_major();
        summary.insert(
            "bbox_world".to_owned(),
            bounding_box(object, Some(instance_transform)),
        );
        summary.insert(
            "instance_offset".to_owned(),
            json!([offset[12], offset[13], offset[14]]),
        );
        summary.insert("plane_count".to_owned(), json!(planes.len()));
        summary.insert("planes".to_owned(), Value::Array(plane_values));
    }
    Value::Object(summary)
}

fn bounding_box(object: &ProjectObject, instance: Option<Transform3d>) -> Value {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let transform = instance
            .unwrap_or(Transform3d::IDENTITY)
            .then(volume.transform());
        for vertex in volume.mesh().vertices() {
            merge(&mut min, &mut max, transform.transform_point(*vertex));
        }
    }
    json!({
        "min": min,
        "max": max,
        "size": [
            max[0] - min[0],
            max[1] - min[1],
            max[2] - min[2],
        ],
    })
}

fn merge(min: &mut [f64; 3], max: &mut [f64; 3], point: Point3d) {
    for axis in 0..3 {
        let value = [point.x, point.y, point.z][axis];
        min[axis] = min[axis].min(value);
        max[axis] = max[axis].max(value);
    }
}

fn point(point: Point3d) -> [f64; 3] {
    [point.x, point.y, point.z]
}

fn incompatible_action(args: &DirectSliceArgs) -> Option<&'static str> {
    [
        (args.selection.is_some(), "slice"),
        (args.inspect_paint.is_some(), "inspect-paint"),
        (args.info, "info"),
        (args.export_settings.is_some(), "export-settings"),
        (args.export_3mf.is_some(), "export-3mf"),
        (args.export_statistics, "export-statistics"),
        (args.convert_unit, "convert-unit"),
        (args.arrange.requested(), "arrange"),
    ]
    .into_iter()
    .find_map(|(present, action)| present.then_some(action))
}
