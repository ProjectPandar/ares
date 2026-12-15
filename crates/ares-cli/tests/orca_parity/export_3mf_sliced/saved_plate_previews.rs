use super::{comparator::Member, resaved};

const TWO_PLATES: &str = "validation/print-bed-two-plates.3mf";

fn names(entries: &[Member]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn unsliced_export_copies_second_plate_images_and_map() {
    resaved::compare_exports(TWO_PLATES, &[], |native, ares| {
        assert_eq!(names(native), names(ares));
        for (expected, actual) in native.iter().zip(ares) {
            assert!(expected.bytes == actual.bytes, "{}", expected.name);
        }
    });
}

#[test]
fn selecting_second_plate_regenerates_its_small_cover() {
    resaved::compare_exports(TWO_PLATES, &["--slice", "2"], |native, ares| {
        assert_eq!(names(native), names(ares));
        for (expected, actual) in native.iter().zip(ares) {
            if expected.name.ends_with(".png")
                || matches!(
                    expected.name.as_str(),
                    "Metadata/model_settings.config" | "_rels/.rels"
                )
            {
                assert!(expected.bytes == actual.bytes, "{}", expected.name);
            }
        }
    });
}
