use super::{
    BeltBrimPlan, InstalledSupportLayer, OrderedExtrusionLayer, OrderingScope,
    PreparedPostClassicTraversal, ToolOrdering, collect_layers, finish_layers,
};
use crate::project_slice::gcode_emit::layers::Instance;

/// `GCode.cpp:3616,4640-4663`: sequential object traversal order sorted by
/// `(source_object_index, min source_instance)`.
pub(super) fn model_order(
    traversal: &PreparedPostClassicTraversal,
    instances: &[Vec<Instance>],
    object_count: usize,
) -> Vec<usize> {
    let mut order = (0..object_count).collect::<Vec<_>>();
    order.sort_by_key(|&object| {
        let source = traversal.objects[object]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity()
            .0;
        let instance = instances
            .get(object)
            .and_then(|copies| copies.iter().map(|copy| copy.source_instance).min())
            .unwrap_or(usize::MAX);
        (source, instance)
    });
    order
}

/// The ordering `GCode::do_export` keeps in scope (`GCode.cpp:3614-3654`).
pub(in crate::project_slice::gcode_emit) enum ExportOrdering {
    /// By layer: the ordering of the whole print.
    Print,
    /// By object: the cached selector plan of the last instance's object.
    Cached(usize),
    /// By object: built for the last instance.
    LastInstance(Box<ToolOrdering>),
}

impl ExportOrdering {
    pub(in crate::project_slice::gcode_emit) fn sequential(
        traversal: &PreparedPostClassicTraversal,
        objects: &[Vec<OrderedExtrusionLayer>],
        support: &[Vec<InstalledSupportLayer>],
        (instances, cached): (&[Vec<Instance>], bool),
    ) -> Result<Self, crate::SliceError> {
        // GCode.cpp:3313–3344,3614–3642 visits model instances, not transformation groups.
        let mut order = Vec::new();
        for (object, copies) in instances.iter().enumerate() {
            if !copies.is_empty() {
                let (source, group) = traversal.print_object_config(object);
                order.extend(
                    group
                        .instance_indices
                        .iter()
                        .map(|&copy| ((source.source_object_index, copy), object)),
                );
            }
        }
        order.sort_unstable_by_key(|&(model_order, _)| model_order);
        let (_, last) = order.pop().expect("printable instance");
        if cached {
            return Ok(Self::Cached(last));
        }
        let build = |object, seed_extruder| {
            super::build(
                traversal,
                objects,
                support,
                OrderingScope::ObjectPrescan {
                    object,
                    seed_extruder,
                },
            )
        };
        let mut seed = None;
        for (_, object) in order {
            seed = build(object, None)?.first_extruder;
            if seed.is_some() {
                break;
            }
        }
        build(last, seed).map(|ordering| Self::LastInstance(Box::new(ordering)))
    }

    pub(in crate::project_slice::gcode_emit) fn resolve<'a>(
        &'a self,
        print: &'a ToolOrdering,
        scoped: &'a [ToolOrdering],
    ) -> &'a ToolOrdering {
        match self {
            Self::Print => print,
            Self::Cached(object) => &scoped[*object],
            Self::LastInstance(ordering) => ordering,
        }
    }
}

/// Print.cpp:3683–3696: one per-instance listing pass supplies both the early
/// grouping input and the sorted unique print-wide and first-layer lists.
pub(in crate::project_slice::gcode_emit) struct Listing {
    pub(super) layers: Vec<super::LayerTools>,
    pub(super) used: Vec<usize>,
    pub(super) first: Vec<usize>,
}

pub(in crate::project_slice::gcode_emit) fn listing(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brims, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<Listing, crate::SliceError> {
    let mut layers = Vec::new();
    let mut used = Vec::new();
    let mut first = Vec::new();
    for object in model_order(traversal, instances, objects.len()) {
        let object_layers = collect_layers(
            traversal,
            objects,
            support,
            brims,
            OrderingScope::Object {
                object,
                seed_extruder: None,
            },
        )?
        .layers;
        if let Some(layer) = object_layers.first() {
            first.extend(layer.extruders.iter().copied());
        }
        for layer in &object_layers {
            used.extend(layer.extruders.iter().copied());
        }
        let copies = instances.get(object).map_or(1, Vec::len).max(1);
        for _ in 0..copies {
            layers.extend(object_layers.iter().map(|layer| super::LayerTools {
                extruders: layer.extruders.clone(),
                ..Default::default()
            }));
        }
    }
    used.sort_unstable();
    used.dedup();
    first.sort_unstable();
    first.dedup();
    Ok(Listing {
        layers,
        used,
        first,
    })
}

/// GCode.cpp:4640–4663 seeds each object's ordering with the last printing tool.
pub(in crate::project_slice::gcode_emit) fn build(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brims, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<Vec<ToolOrdering>, crate::SliceError> {
    let mut seed_extruder = None;
    let mut scoped = (0..objects.len()).map(|_| None).collect::<Vec<_>>();
    for object in model_order(traversal, instances, objects.len()) {
        let seeded = seed_extruder.is_some();
        let collected = collect_layers(
            traversal,
            objects,
            support,
            brims,
            OrderingScope::Object {
                object,
                seed_extruder,
            },
        )?;
        let ordering = finish_layers(traversal, collected, (true, seeded), None)?;
        if ordering.first_extruder.is_some() {
            seed_extruder = ordering.last_extruder();
        }
        scoped[object] = Some(ordering);
    }
    Ok(scoped
        .into_iter()
        .map(|ordering| ordering.expect("every print object is planned"))
        .collect())
}
