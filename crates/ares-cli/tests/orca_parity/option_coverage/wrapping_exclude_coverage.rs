pub(crate) use super::*;
pub(crate) use serde_json::json;

#[path = "wrapping_exclude_coverage/input.rs"]
mod input;
#[path = "wrapping_exclude_coverage/rejections.rs"]
mod rejections;

fn footprint(project: &[u8]) -> [f64; 4] {
    let loaded = ares_core::load_project(project).unwrap();
    assert_eq!(loaded.objects().len(), 1);
    let object = &loaded.objects()[0];
    assert_eq!(object.instances().len(), 1);
    assert_eq!(object.volumes().len(), 1);
    let volume = &object.volumes()[0];
    let transform = object.instances()[0].transform().then(volume.transform());
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for vertex in volume.mesh().vertices() {
        let point = transform.transform_point(*vertex);
        bounds[0] = bounds[0].min(point.x);
        bounds[1] = bounds[1].min(point.y);
        bounds[2] = bounds[2].max(point.x);
        bounds[3] = bounds[3].max(point.y);
    }
    bounds
}
