//! Cheap model-state fingerprint: any model edit (`data_changed`,
//! `GLGizmoMeasure.cpp:437-460`) drops the picks and cached partitions.

use crate::Project;

fn fnv(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}
fn num(hash: &mut u64, value: u64) {
    fnv(hash, &value.to_le_bytes());
}
fn real(hash: &mut u64, value: f64) {
    num(hash, value.to_bits());
}
fn text(hash: &mut u64, value: &str) {
    num(hash, value.len() as u64);
    fnv(hash, value.as_bytes());
}

fn hash_instance(hash: &mut u64, instance: &crate::project::ProjectInstance) {
    num(hash, u64::from(instance.instance_id()));
    for value in instance.transform().to_column_major() {
        real(hash, value);
    }
    match instance.assemble() {
        Some((transform, _)) => {
            num(hash, 1);
            for value in transform.to_column_major() {
                real(hash, value);
            }
        }
        None => num(hash, 0),
    }
    num(hash, u64::from(instance.printable()));
    num(hash, u64::from(instance.auto_drop()));
}

fn hash_mesh(hash: &mut u64, mesh: &crate::project::ProjectMesh) {
    num(hash, mesh.geometry_identity() as u64);
    num(hash, mesh.vertices().len() as u64);
    num(hash, mesh.triangles().len() as u64);
    for vertex in mesh
        .vertices()
        .first()
        .into_iter()
        .chain(mesh.vertices().last())
    {
        real(hash, vertex.x);
        real(hash, vertex.y);
        real(hash, vertex.z);
    }
    for tri in mesh
        .triangles()
        .first()
        .into_iter()
        .chain(mesh.triangles().last())
    {
        for index in tri {
            num(hash, u64::from(*index));
        }
    }
}

fn hash_volume(hash: &mut u64, volume: &crate::project::ProjectVolume) {
    num(hash, u64::from(volume.id()));
    text(hash, volume.name());
    for value in volume.transform().to_column_major() {
        real(hash, value);
    }
    hash_mesh(hash, volume.mesh());
}

pub(super) fn project_fingerprint(project: &Project, frame: crate::plater::SelectionFrame) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    num(
        &mut hash,
        matches!(frame, crate::plater::SelectionFrame::Assemble) as u64,
    );
    num(&mut hash, project.objects().len() as u64);
    for object in project.objects() {
        num(&mut hash, u64::from(object.id()));
        text(&mut hash, object.name());
        num(&mut hash, object.instances().len() as u64);
        for instance in object.instances() {
            hash_instance(&mut hash, instance);
        }
        num(&mut hash, object.volumes().len() as u64);
        for volume in object.volumes() {
            hash_volume(&mut hash, volume);
        }
    }
    hash
}
