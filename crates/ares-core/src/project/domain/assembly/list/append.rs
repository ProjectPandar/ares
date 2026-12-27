use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::super::{
    AssemblyError, AssemblyFile, ProjectObject, basename, has_suffix, object, read_stl,
    set_volume_extruder,
};
use super::{HeightRange, Plate};
use crate::{
    MtlLookup, OrcaInt, ProjectVolume,
    options::{ObjectOptionOverrides, RegionOptionOverrides, deserialize_object_model_field},
    project::{
        domain::Point3d,
        layer_config_ranges::{LayerConfigRange, collect_decoded_ranges},
        obj::{self, colour},
    },
};

pub(crate) struct AppendTargets<'a> {
    pub(crate) objects: &'a mut Vec<ProjectObject>,
    pub(crate) volume_id: &'a mut u32,
    pub(crate) object_ids: &'a mut crate::project::domain::object_id::ObjectIdCounter,
    pub(crate) all_colours: &'a mut Vec<[f32; 4]>,
    pub(crate) rng: &'a mut colour::Rng,
    pub(crate) temp_index: &'a mut usize,
}

pub(crate) fn append_plate_objects(
    targets: AppendTargets<'_>,
    files: &HashMap<&str, AssemblyFile<'_>>,
    plate: &Plate,
    plate_index: usize,
    resolve_mtl: &dyn Fn(&str, &str) -> MtlLookup,
) -> Result<usize, AssemblyError> {
    let AppendTargets {
        objects,
        volume_id,
        object_ids,
        all_colours,
        rng,
        temp_index,
    } = targets;
    let mut used_filaments = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for (index, entry) in plate.objects.iter().enumerate() {
        let file = *files.get(entry.path.as_str()).ok_or_else(|| {
            AssemblyError::Missing(format!(
                "construct_assemble_list: directory {} not exist in plate {}",
                entry.path,
                plate_index + 1
            ))
        })?;
        let is_obj = has_suffix(file.path, "obj");
        if !has_suffix(file.path, "stl") && !is_obj {
            return Err(AssemblyError::Invalid(format!(
                "construct_assemble_list: unsupported file {}, plate index {}, object index {}",
                entry.path,
                plate_index + 1,
                index + 1
            )));
        }
        let stem = basename(file.path).rsplit_once('.').unwrap().0;
        let loaded = if is_obj {
            let file_resolver = |_: &str, name: &str| resolve_mtl(file.path, name);
            Some(
                obj::load(file.bytes, basename(file.path), &file_resolver).map_err(|error| {
                    AssemblyError::Data(format!("construct_assemble_list: {}: {error}", file.path))
                })?,
            )
        } else {
            None
        };
        let mut source = match &loaded {
            Some(loaded) => loaded.volume.clone(),
            None => read_stl(file, stem, *volume_id)?,
        };
        let (colored_extruder, skip_filament) = match loaded {
            Some(loaded) => apply_obj_colours(
                loaded,
                &mut source,
                &entry.path,
                ObjColourTargets {
                    used_filaments: &mut used_filaments,
                    all_colours,
                    rng,
                },
            )?,
            None => (None, false),
        };
        let (settings, config_edits) = object_settings(
            &entry.print_params,
            colored_extruder.unwrap_or(entry.filaments[0]),
        )?;
        let ranges = decode_height_ranges(&entry.height_ranges)?;
        if is_obj {
            object_ids.add_assemble_list_obj();
        } else {
            object_ids.add_assemble_list_stl();
        }
        let source_object_index = if is_obj { 0 } else { *temp_index as i32 };
        *temp_index += entry.count as usize;
        let volume_name = format!("{stem}_1");
        let sharing_key = *volume_id as i32;
        for copy in 0..entry.count as usize {
            if copy != 0 {
                // OrcaSlicer.cpp:1017 clones into temp_model before merge_or_add_object.
                object_ids.add_assemble_list_clone();
            }
            let mut volume = source.clone();
            volume.id = *volume_id;
            let [x, y, z] = entry.translation(copy);
            volume.transform = volume.transform.pretranslated(Point3d::new(x, y, z));
            volume.set_mesh_preparation(Point3d::new(0.0, 0.0, 0.0), volume.transform, sharing_key);
            *volume_id += 1;
            volume.name = volume_name.clone();
            volume.source_provenance.input_file = basename(file.path).to_owned();
            volume.source_provenance.object_index = source_object_index;
            volume.source_provenance.volume_index = 0;
            let group = repeat(&entry.assemble_index, copy).unwrap_or(0);
            let filament = repeat(&entry.filaments, copy).unwrap();
            if !skip_filament {
                used_filaments.insert(filament);
            }
            let mut settings = settings.clone();
            // OrcaSlicer.cpp:1019–1032 overwrites the inherited filament on clones.
            if copy != 0 && colored_extruder.is_none() {
                settings.1.extruder = Some(OrcaInt(filament));
            }
            // OrcaSlicer.cpp:732-760: merged volumes take the source object's
            // extruder config, including any print_params override.
            let extruder = if group > 0 {
                settings.1.extruder.map_or(filament, |value| value.0)
            } else {
                filament
            };
            if group > 0 {
                set_volume_extruder(&mut volume, extruder);
            }
            if group > 0
                && let Some(&target) = groups.get(&group)
            {
                let target: &mut ProjectObject = &mut objects[target];
                target.volumes.push(volume);
                continue;
            }
            let (source, name) = if group > 0 {
                // OrcaSlicer.cpp:740 creates an empty ModelObject; add_volume copies IDs.
                object_ids.add_object();
                groups.insert(group, objects.len());
                (String::new(), format!("assemble_{group}"))
            } else {
                // OrcaSlicer.cpp:756 clones the single-volume source object into model.
                object_ids.add_assemble_list_clone();
                (file.path.to_owned(), format!("{stem}_{}", copy + 1))
            };
            let mut object = object(
                objects.len() as u32 + 1,
                source,
                name,
                vec![volume],
                settings,
            );
            if group <= 0 {
                object.set_layer_config_ranges(ranges.clone());
            }
            object.config_edits = config_edits.clone();
            objects.push(object);
        }
    }
    for params in &plate.assembled_params {
        // Native retains the first record for each index (AssembleList.cpp:197).
        if let Some(target) = groups.remove(&params.assemble_index) {
            let object = &mut objects[target];
            apply_print_params(
                &params.print_params,
                &mut object.object_overrides,
                &mut object.region_overrides,
                Some(&mut object.config_edits),
            )?;
            object.set_layer_config_ranges(decode_height_ranges(&params.height_ranges)?);
        }
    }
    Ok(used_filaments.len())
}

struct ObjColourTargets<'a> {
    used_filaments: &'a mut BTreeSet<i32>,
    all_colours: &'a mut Vec<[f32; 4]>,
    rng: &'a mut colour::Rng,
}

fn apply_obj_colours(
    loaded: obj::LoadedObj,
    source: &mut ProjectVolume,
    path: &str,
    targets: ObjColourTargets<'_>,
) -> Result<(Option<i32>, bool), AssemblyError> {
    let ObjColourTargets {
        used_filaments,
        all_colours,
        rng,
    } = targets;
    let info = loaded.info;
    if !info.lost_material_name.is_empty() {
        return Err(AssemblyError::Data(format!(
            "construct_assemble_list: {} lost material {}",
            path, info.lost_material_name
        )));
    }
    let face_count = source.mesh().triangles().len();
    if !info.face_colors.is_empty() && info.face_colors.len() < face_count {
        return Err(AssemblyError::Data(format!(
            "construct_assemble_list: {} face colors {} smaller than {} faces",
            path,
            info.face_colors.len(),
            face_count
        )));
    }
    let (cluster_colors, facets) = if !info.vertex_colors.is_empty() {
        let mut ids = Vec::new();
        colour::convert_obj_cluster_colors(&info.vertex_colors, all_colours, 32, &mut ids, rng);
        let facets =
            colour::vertex_color_facets(&ids, source.mesh().vertices(), source.mesh().triangles());
        (Some(ids), facets)
    } else if !info.face_colors.is_empty() && !info.has_uv_png {
        let mut ids = Vec::new();
        colour::convert_obj_cluster_colors(&info.face_colors, all_colours, 32, &mut ids, rng);
        let facets = colour::face_color_facets(&ids, source.mesh().triangles());
        (Some(ids), facets)
    } else {
        (None, None)
    };
    if cluster_colors.is_none() {
        return Ok((None, false));
    }
    let Some((facets, first)) = facets else {
        return Err(AssemblyError::Data(format!(
            "construct_assemble_list: {} colour facets failed",
            path
        )));
    };
    let first = i32::from(first);
    used_filaments.insert(first);
    for (state, &used) in facets.used_states().iter().enumerate().skip(1) {
        if used {
            used_filaments.insert(state as i32);
        }
    }
    source.set_mmu_segmentation_facets(facets);
    set_volume_extruder(source, first);
    Ok((Some(first), true))
}

fn decode_height_ranges(source: &[HeightRange]) -> Result<Vec<LayerConfigRange>, AssemblyError> {
    collect_decoded_ranges(source.iter().map(|range| {
        LayerConfigRange::decode(
            f64::from(range.min_z),
            f64::from(range.max_z),
            range
                .range_params
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
            None,
        )
    }))
    .map_err(|error| AssemblyError::Data(error.to_string()))
}

fn repeat(values: &[i32], copy: usize) -> Option<i32> {
    values.get(copy).or_else(|| values.first()).copied()
}

type DecodedObjectSettings = (
    (ObjectOptionOverrides, RegionOptionOverrides),
    BTreeMap<String, Option<String>>,
);

fn object_settings(
    params: &BTreeMap<String, String>,
    filament: i32,
) -> Result<DecodedObjectSettings, AssemblyError> {
    let mut overrides = ObjectOptionOverrides::default();
    let mut region = RegionOptionOverrides {
        extruder: Some(OrcaInt(filament)),
        ..Default::default()
    };
    let mut edits = BTreeMap::new();
    apply_print_params(params, &mut overrides, &mut region, Some(&mut edits))?;
    Ok(((overrides, region), edits))
}

fn apply_print_params(
    params: &BTreeMap<String, String>,
    object: &mut ObjectOptionOverrides,
    region: &mut RegionOptionOverrides,
    mut edits: Option<&mut BTreeMap<String, Option<String>>>,
) -> Result<(), AssemblyError> {
    for (key, value) in params {
        let field =
            deserialize_object_model_field(key.clone(), value.clone(), object, region, None)
                .map_err(|error| AssemblyError::Data(error.to_string()))?;
        if let (Some(field), Some(edits)) = (field, edits.as_deref_mut()) {
            edits.insert(field.0, Some(field.1));
        }
    }
    Ok(())
}
