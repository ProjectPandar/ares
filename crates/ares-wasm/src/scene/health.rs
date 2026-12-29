use serde::Serialize;

/// `TriangleMeshStats` health with the native object-list warning texts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneHealth {
    pub(crate) open_edges: usize,
    pub(crate) repaired_errors: usize,
    pub(crate) warning: bool,
    pub(crate) warning_tooltip: String,
    pub(crate) info_errors: String,
}

impl SceneHealth {
    pub(crate) fn of(health: ares_core::MeshHealth) -> Self {
        Self {
            open_edges: health.open_edges,
            repaired_errors: health.repaired_errors,
            warning: health.warning(),
            warning_tooltip: health.tooltip(),
            info_errors: health.info_errors(),
        }
    }

    pub(crate) fn none() -> Self {
        Self::of(ares_core::MeshHealth::default())
    }
}
