pub(crate) fn add_split_plate_instances(
    plates: &mut [crate::project::domain::PlateMetadata],
    split: &[(u32, u32, u32)],
) {
    for plate in plates {
        let instances = plate.instances().to_vec();
        for [object_id, _, _] in instances {
            let added: Vec<_> = split
                .iter()
                .filter(|(source, _, _)| *source == object_id)
                .map(|&(_, new_id, label)| [new_id, 0, label])
                .collect();
            for instance in added {
                plate.add_instance(instance);
            }
        }
    }
}
