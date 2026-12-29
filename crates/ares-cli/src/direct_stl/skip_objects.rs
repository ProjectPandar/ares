pub(crate) fn matches_fresh_stl(ids: &[i32]) -> bool {
    // Model.hpp:1435 initializes the loaded ID of a fresh instance to zero.
    ids.contains(&0)
}
