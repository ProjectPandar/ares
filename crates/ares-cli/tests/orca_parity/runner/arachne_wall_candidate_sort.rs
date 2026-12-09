use super::{application, native_stream_case};
use serde_json::json;

#[test]
fn narrow_grid_follows_native_with_nearest_seams() {
    compare(
        "grid-5-neck-0.23-nearest",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-5-neck-0.23-nearest.3mf"
        ),
        "d5b64844d518e269f789bf1cae77c1a51a63cc2900eebaf4f7f7fab9eb2ce398",
        ("arachne", "nearest"),
    );
}

#[test]
fn broad_neck_grid_follows_native_with_nearest_seams() {
    compare(
        "grid-5-neck-0.48-nearest",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-5-neck-0.48-nearest.3mf"
        ),
        "0c53dd21fc07493c16f82755f7b44d024a9784f6c2625559af4849da1e2d0ec3",
        ("arachne", "nearest"),
    );
}

#[test]
fn narrow_grid_follows_native_with_aligned_seams() {
    compare(
        "grid-5-neck-0.23-aligned",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-5-neck-0.23-aligned.3mf"
        ),
        "b01568b78fb223adbf888b9b3f9c3333c328e7a80ac26004627678fa8a8c7c5c",
        ("arachne", "aligned"),
    );
}

#[test]
fn small_grid_preserves_native_wall_order() {
    compare(
        "grid-3-neck-0.23-nearest",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-3-neck-0.23-nearest.3mf"
        ),
        "7440cf876608ff2742790cd130bdddcaf570e3f64d9b077c234966ded942df81",
        ("arachne", "nearest"),
    );
}

#[test]
fn intermediate_neck_preserves_native_wall_order() {
    compare(
        "grid-5-neck-0.36-nearest",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-5-neck-0.36-nearest.3mf"
        ),
        "38671cc4a68bddd0ffeb7a7560a91b06409c9bad84dab3eca7fc687b83b4ae3a",
        ("arachne", "nearest"),
    );
}

#[test]
fn classic_grid_preserves_native_wall_order() {
    compare(
        "grid-5-neck-0.23-classic",
        include_bytes!(
            "../../../../../tests/parity/validation/arachne-wall-candidate-sort/grid-5-neck-0.23-classic.3mf"
        ),
        "a965de39352cc394e82841d4f1baf90ccc85b251a843a54c3bc76cf91be88c6f",
        ("classic", "aligned"),
    );
}

fn compare(label: &str, project: &[u8], sha: &str, (generator, seam): (&str, &str)) {
    for (key, value) in [
        ("wall_generator", generator),
        ("wall_sequence", "inner wall/outer wall"),
        ("wall_loops", "3"),
        ("seam_position", seam),
    ] {
        application::verify_value(project, key, &json!(value)).unwrap();
    }
    native_stream_case::check(
        (
            "arachne-wall-candidate-sort",
            &[
                "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19",
                "PerimeterGenerator.cpp:2952-2960 available-candidate sort",
                "PerimeterGenerator.cpp:2973-2980 strict distance comparison",
            ],
        ),
        label,
        project,
        sha,
        (false, |reference, _| {
            let first_layer = reference.native.split(";LAYER_CHANGE\n").nth(1).unwrap();
            assert!(first_layer.contains(";TYPE:Inner wall\n"));
            assert!(first_layer.contains(";TYPE:Outer wall\n"));
        }),
    );
}
