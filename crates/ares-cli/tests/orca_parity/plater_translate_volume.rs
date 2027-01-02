//! Live-slice parity for `Project::translate_volume` (`align_parts` and `drop_parts`) on
//! `<component>`-shifted single-volume 3MFs
//! (`docs/architecture/2026-12-27-plater-translate-volume-live-slice.md`).

use ares_core::ConfigOverrides;
use ares_core::CoordinateType;
use ares_core::plater::{AlignParent, AlignType, PartsAlign, PartsSelectionMode};

use super::{assert_oracle_like_native, load};
use crate::runner::repo_root;

const PAINTED_GRADIENT: &str = "tests/parity/mixed-filament-runtime/painted-gradient.3mf";
const COMPONENT_CONTROL: &str = "tests/parity/3mf-import-production-components/control.3mf";

#[test]
fn align_parts_on_component_shifted_painted_3mf_slices_live_like_native() {
    let original = std::fs::read(repo_root().join(PAINTED_GRADIENT)).unwrap();
    let mut session = load(PAINTED_GRADIENT);
    session
        .align_parts(
            (0, 0),
            &[0],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    assert_oracle_like_native(
        "align-parts-component-painted-live",
        &mut session,
        original,
        1,
    );
}

#[test]
fn drop_parts_on_component_shifted_painted_3mf_slices_live_like_native() {
    let original = std::fs::read(repo_root().join(PAINTED_GRADIENT)).unwrap();
    let mut session = load(PAINTED_GRADIENT);
    session.toggle_auto_drop(&[0]).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, 5.0]).unwrap();
    session.drop_parts(&[(0, 0, 0)]).unwrap();
    assert_oracle_like_native(
        "drop-parts-component-painted-live",
        &mut session,
        original,
        1,
    );
}

#[test]
fn align_parts_on_production_component_3mf_slices_live_like_native() {
    let mut session = load(COMPONENT_CONTROL);
    session
        .align_parts(
            (0, 0),
            &[0],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(
        "align-parts-production-component-live",
        &mut session,
        saved,
        1,
    );
}

#[test]
fn drop_parts_on_production_component_3mf_slices_live_like_native() {
    let mut session = load(COMPONENT_CONTROL);
    session.toggle_auto_drop(&[0]).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, 5.0]).unwrap();
    session.drop_parts(&[(0, 0, 0)]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(
        "drop-parts-production-component-live",
        &mut session,
        saved,
        1,
    );
}
