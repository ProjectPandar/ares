//! `GCode.cpp:7077–7083,6421–6433`: support-role filament attribution and candidates.

use super::*;

pub(super) fn tools(
    traversal: &PreparedPostClassicTraversal,
    object: usize,
    support: Option<&InstalledSupportLayer>,
    tools: &LayerTools,
) -> Vec<(usize, ExtrusionRole)> {
    let Some(layer) = support else {
        return Vec::new();
    };
    super::super::super::tool_buckets::support::selectors(
        layer.support_fills.iter().map(|entity| entity.role()),
        super::super::super::super::tool_ordering::object_options(traversal, object),
        traversal,
        &tools.extruders,
        [
            tools.wiping.support_tool(object, false),
            tools.wiping.support_tool(object, true),
        ],
    )
}

pub(super) fn collect(
    maximum: &mut Maximum,
    support: Option<&InstalledSupportLayer>,
    tools: &[(usize, ExtrusionRole)],
    (object, copy, shift): Placement,
) {
    let mut collect = |polyline: &Polyline3, role: ExtrusionRole, collection, leaf| {
        if !matches!(
            role,
            ExtrusionRole::SupportMaterial
                | ExtrusionRole::SupportMaterialInterface
                | ExtrusionRole::SupportTransition
        ) {
            return;
        }
        let &(filament, _) = tools
            .iter()
            .find(|(_, selected)| {
                *selected == ExtrusionRole::Mixed
                    || *selected == role
                    || (*selected == ExtrusionRole::SupportMaterial
                        && role == ExtrusionRole::SupportTransition)
            })
            .expect("candidate support role has a filament");
        maximum.collect(
            polyline,
            shift,
            filament,
            (object, copy, usize::MAX, collection, leaf),
        );
    };
    if let Some(layer) = support {
        let mut leaf = 0;
        for entity in &layer.support_fills {
            entity.for_each_path(&mut |path| {
                collect(&path.polyline, path.role, 0, leaf);
                leaf += 1;
            });
        }
    }
}
