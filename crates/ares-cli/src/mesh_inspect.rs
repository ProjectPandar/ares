//! `--inspect-mesh` action and the CLI-owned JSON producer (`MeshInspect.cpp:23-63`).

use std::{io, io::Write};

use ares_core::{
    Point3d, Project, ProjectObject, ProjectVolumeType, Transform3d, lay_on_face_planes,
};
use serde_json::{Map, Value, json};

use crate::{args::DirectSliceArgs, failure::CliFailure};

const NOTE: &str = "Lengths in mm. bbox_object and the plane normals and centers are in object coordinates: the parts as currently transformed, without the instance transformation. --ground-face-normal and --ground-face-point take values in these coordinates. area_mm2 uses instance 0's scale, bbox_world is instance 0 on the plate.";
const MAX_PLANES: usize = 8;

pub(super) fn run(
    mut args: DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let output = args.outputdir.clone().unwrap_or_default();
    let output = output.as_path();
    #[cfg(target_os = "linux")]
    let report = output.join("result.json");
    #[cfg(target_os = "linux")]
    let upward = crate::compatible_machine::admitted_upward(admission)?;
    let orient = crate::orientation::diagnostic(args.orient == Some(1));
    let (project, sources) = crate::inspect_load::load(&mut args, output, admission, orient)?;
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    crate::direct_stl::repetitions::admit(&mut args, &output.join("result.json"))?;
    write_project_summary(&project, &sources)?;
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict_enabled()),
        &upward,
        &[],
    );
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    Ok(())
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
