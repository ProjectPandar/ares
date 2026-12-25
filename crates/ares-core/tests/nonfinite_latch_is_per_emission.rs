//! The non-finite emission latch belongs to one slice emission, not the thread.
//! A failed slice must not poison the next slice in the same process/thread.

use ares_core::{
    ConfigOverrides, GenerationMetadata, SliceError, SlicerContext, slice_project_plate,
};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/wipe-inward/enabled-inner-outer.3mf");

async fn slice(overrides: &ConfigOverrides) -> Result<Vec<u8>, SliceError> {
    slice_project_plate(
        PROJECT,
        GenerationMetadata::default(),
        None,
        overrides,
        SlicerContext::new(0),
    )
    .await
}

#[tokio::test]
async fn failed_nonfinite_slice_does_not_poison_the_next_slice() {
    let normal = ConfigOverrides::default();
    let expected = slice(&normal)
        .await
        .expect("normal baseline slice succeeds");
    let nil = ConfigOverrides::from_json(br#"{"outer_wall_speed":"nil"}"#).unwrap();
    let failed = slice(&nil).await.expect_err("nil outer wall speed refuses");
    assert!(
        matches!(failed, SliceError::NonFiniteFeedrate { .. }),
        "{failed:?}"
    );
    let after = slice(&normal).await.expect("next normal slice succeeds");
    assert!(after == expected, "next slice differs from normal baseline");
}
