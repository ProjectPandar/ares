//! `TriangleMeshStats` health for the object list warning icon and tooltips
//! (`GUI_ObjectList.cpp:614-679`, `Model.cpp:2638-2670,2909-2916`).

use super::{ProjectObject, ProjectVolume, print_info};

/// Remaining open edges and repaired-error counter totals (`TriangleMeshStats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshHealth {
    pub open_edges: usize,
    pub repaired_errors: usize,
}

impl MeshHealth {
    /// `get_warning_icon_name`: an `obj_warning` icon for open edges or repaired errors.
    pub fn warning(&self) -> bool {
        self.open_edges > 0 || self.repaired_errors > 0
    }

    /// `get_mesh_errors_info` tooltip with the icon's repair hint.
    pub fn tooltip(&self) -> String {
        if !self.warning() {
            return String::new();
        }
        let repaired = format!(
            "{} {} repaired",
            self.repaired_errors,
            plural(self.repaired_errors, "error", "errors")
        );
        let mut tooltip = String::new();
        if self.repaired_errors > 0 {
            tooltip.push_str(&repaired);
            tooltip.push('\n');
        }
        if self.open_edges > 0 {
            tooltip.push_str("Remaining errors:\n\t");
            tooltip.push_str(&format!(
                "{} non-manifold {}",
                self.open_edges,
                plural(self.open_edges, "edge", "edges")
            ));
            tooltip.push('\n');
        }
        tooltip.push_str("\nClick the icon to repair model object");
        tooltip
    }

    /// `get_mesh_errors_info(sidebar_info)` text inside `<Error>`.
    pub fn info_errors(&self) -> String {
        let repaired = format!(
            "{} {} repaired",
            self.repaired_errors,
            plural(self.repaired_errors, "error", "errors")
        );
        if self.warning() == false {
            return String::new();
        }
        if self.open_edges == 0 {
            return repaired;
        }
        let remaining = format!(
            "Error: {} non-manifold {}.",
            self.open_edges,
            plural(self.open_edges, "edge", "edges")
        );
        if self.repaired_errors > 0 {
            format!("{remaining}\n{repaired}")
        } else {
            remaining
        }
    }
}

fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

fn repaired_count(stats: &crate::project::model_settings::MeshStatistics) -> usize {
    [
        stats.degenerate_facets,
        stats.edges_fixed,
        stats.facets_removed,
        stats.facets_reversed,
        stats.backwards_edges,
    ]
    .into_iter()
    .map(|value| value.max(0) as usize)
    .sum()
}

impl ProjectVolume {
    /// This volume's `mesh().stats()` health.
    pub fn mesh_health(&self) -> MeshHealth {
        let mesh = self.mesh();
        MeshHealth {
            open_edges: print_info::open_edges(mesh.triangles()),
            repaired_errors: repaired_count(mesh.repair_statistics()),
        }
    }
}

impl ProjectObject {
    /// `ModelObject::get_object_stl_stats`: sums the health of every volume.
    pub fn mesh_health(&self) -> MeshHealth {
        self.volumes()
            .iter()
            .fold(MeshHealth::default(), |mut total, volume| {
                let health = volume.mesh_health();
                total.open_edges += health.open_edges;
                total.repaired_errors += health.repaired_errors;
                total
            })
    }
}
