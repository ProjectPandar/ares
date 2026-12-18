use std::{ops::Deref, sync::LazyLock};

pub struct CachedCatalog(&'static ares_core::PresetCatalogHandle);

impl Deref for CachedCatalog {
    type Target = ares_core::PresetCatalogHandle;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

pub fn catalog() -> CachedCatalog {
    static CATALOG: LazyLock<ares_core::PresetCatalogHandle> =
        LazyLock::new(
            || match std::env::var_os("ARES_PARITY_PROJECT_PRESET_CATALOG") {
                Some(path) => ares_core::PresetCatalogHandle::from_json(
                    &std::fs::read_to_string(path).unwrap(),
                )
                .unwrap(),
                None => ares_core::PresetCatalogHandle::default(),
            },
        );
    CachedCatalog(&CATALOG)
}
