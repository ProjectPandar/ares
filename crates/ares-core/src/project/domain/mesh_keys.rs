use std::collections::BTreeMap;

use super::{Project, ProjectObject, ProjectVolume};

impl Project {
    pub(in crate::project) fn objects_mut(&mut self) -> &mut [ProjectObject] {
        &mut self.objects
    }
}

impl ProjectObject {
    pub(in crate::project) fn volumes_mut(&mut self) -> &mut [ProjectVolume] {
        &mut self.volumes
    }
}

impl ProjectVolume {
    pub(in crate::project) fn mesh_sharing_key_value(&self) -> i32 {
        self.mesh_preparation.key
    }

    pub(in crate::project) fn set_mesh_sharing_key(&mut self, key: i32) {
        self.mesh_preparation.key = key;
    }

    pub(crate) fn stl_source_offset(&self) -> [f32; 3] {
        if let [Some(x), Some(y), Some(z)] = self.source_provenance.offset {
            return [x as f32, y as f32, z as f32];
        }
        self.stl_conversion.map_or_else(
            || {
                let m = self.transform.to_column_major();
                [m[12] as f32, m[13] as f32, m[14] as f32]
            },
            |(_, offset)| offset,
        )
    }
}

pub(in crate::project) fn shared_key<K: Ord>(
    keys: &mut BTreeMap<K, i32>,
    next_key: &mut i32,
    old_key: K,
) -> i32 {
    if let Some(&key) = keys.get(&old_key) {
        return key;
    }
    let key = *next_key;
    *next_key += 1;
    keys.insert(old_key, key);
    key
}
