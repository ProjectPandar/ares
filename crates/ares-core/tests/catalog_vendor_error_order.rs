use ares_core::{PresetCatalogHandle, SliceError};

#[test]
fn from_json_reports_first_invalid_vendor() {
    let input = concat!(
        r#"{"vendors":["#,
        r#"{"id":1,"index":{"name":"Zero"},"files":{}},"#,
        r#"{"id":"One","index":1,"files":{}}"#,
        r#"],"imports":[]}"#
    );
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(32)
        .build()
        .expect("test thread pool");
    for repetition in 0..200 {
        let error = pool
            .install(|| PresetCatalogHandle::from_json(input).err())
            .expect("invalid vendor catalog must be rejected");
        let SliceError::InvalidInput(message) = error else {
            panic!("repetition {repetition}: unexpected error {error:?}");
        };
        assert!(
            message.contains("expected a string"),
            "repetition {repetition}: expected first vendor's error, got {message}"
        );
    }
}
