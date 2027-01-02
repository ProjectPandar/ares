//! One plate of the plate grid: its origin and its instances.

use std::collections::BTreeSet;

use super::InstanceKey;
use crate::{ProcessPrintSequence, ProjectBedType};

#[derive(Clone, Debug)]
pub(in crate::plater) struct Plate {
    pub(in crate::plater) origin: [f64; 2],
    /// `PartPlate::get_plate_name` (`m_name`); empty when unset.
    pub(in crate::plater) name: String,
    pub(in crate::plater) instances: BTreeSet<InstanceKey>,
    /// `PartPlate::instance_outside_set` (`PartPlate.hpp`): instances kept in the plate
    /// membership but excluded from its printable instances.
    pub(in crate::plater) outside: BTreeSet<InstanceKey>,
    /// The loaded plate this one came from (its documents and per-plate data).
    pub(in crate::plater) source: Option<usize>,
    /// `PartPlate::m_locked` (`PartPlate.hpp:133`).
    pub(in crate::plater) locked: bool,
    /// The grouping the plate's dialog set, over the source plate's keys.
    pub(in crate::plater) grouping: Option<super::super::PlateGrouping>,
    /// The filament sequences the plate's dialog set, over the source plate's keys.
    pub(in crate::plater) sequences: Option<super::super::PlateSequences>,
    /// The plate's own `bed_type` key (`PartPlate::m_config`; `PartPlate.cpp:286-314`).
    pub(in crate::plater) bed_type: Option<ProjectBedType>,
    /// The plate's own `print_sequence` key (`PartPlate.cpp:326-358`).
    pub(in crate::plater) print_sequence: Option<ProcessPrintSequence>,
    /// The plate's own `spiral_mode` key (`PartPlate::m_config`; `PartPlate.cpp:575-596`).
    pub(in crate::plater) spiral_mode: Option<bool>,
    /// The plate's own `imex_parallel_mode` key (`PartPlate::m_config`; `PartPlate.cpp:459-499`),
    /// `None` when it is Primary/absent.
    pub(in crate::plater) imex_mode: Option<String>,
    /// The plate's own `imex_head_filament_map` key (`PartPlate.cpp:509-540`), raw string;
    /// `None` when absent.
    pub(in crate::plater) imex_head_filament_map: Option<String>,
}

impl Plate {
    /// A plate `PartPlateList::create_plate` adds: empty, unlocked, with no source.
    pub(in crate::plater) fn empty(origin: [f64; 2]) -> Self {
        Self {
            origin,
            name: String::new(),
            instances: BTreeSet::new(),
            outside: BTreeSet::new(),
            source: None,
            locked: false,
            grouping: None,
            sequences: None,
            bed_type: None,
            print_sequence: None,
            spiral_mode: None,
            imex_mode: None,
            imex_head_filament_map: None,
        }
    }
}
