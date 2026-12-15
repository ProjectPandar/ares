use super::{comparator, resaved};

fn compare(fixture: &str, splits: usize, empty: usize) {
    resaved::compare_archives(fixture, &["--slice", "1"], |mut native, mut ares| {
        let models = native
            .iter()
            .filter(|entry| entry.name.starts_with("3D/Objects/"));
        assert_eq!(models.clone().count(), splits);
        assert_eq!(
            models
                .filter(|entry| !std::str::from_utf8(&entry.bytes)
                    .unwrap()
                    .contains("<mesh>"))
                .count(),
            empty
        );
        for entries in [&mut native, &mut ares] {
            entries.retain(|entry| {
                entry.name.starts_with("3D/")
                    || matches!(
                        entry.name.as_str(),
                        "_rels/.rels" | "Metadata/model_settings.config"
                    )
            });
        }
        comparator::compare_members(native, ares);
    });
}

#[test]
fn shared_mesh_keeps_an_empty_second_split() {
    compare(
        "imex-plate-routing/idex-primary-two-colours-standard.3mf",
        2,
        1,
    );
}

#[test]
fn two_later_objects_reference_the_first_split() {
    compare("planar-cut/distribute-three-objects.3mf", 3, 2);
}

#[test]
fn identical_seam_paint_reuses_the_mesh() {
    compare("saved-seam-painted/seamshared.3mf", 2, 1);
}

#[test]
fn distinct_meshes_keep_both_definitions() {
    compare("saved-seam-painted/seamdiffer.3mf", 2, 0);
}
