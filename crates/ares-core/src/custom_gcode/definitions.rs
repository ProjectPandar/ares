//! The 155 custom G-code placeholder definitions (`PrintConfig.cpp:13350-13847`), one
//! table with the specific map (`s_CustomGcodeSpecificPlaceholders`).

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaceholderList {
    Specific,
    ReadOnlySlicingStates,
    ReadWriteSlicingStates,
    OtherSlicingStates,
    PrintStatistics,
    ObjectsInfo,
    Dimensions,
    Temperatures,
    Timestamps,
    OtherPresets,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaceholderType {
    None,
    Float,
    Floats,
    Int,
    Ints,
    String,
    Strings,
    Percent,
    Percents,
    FloatOrPercent,
    FloatsOrPercents,
    Point,
    Points,
    Point3,
    Bool,
    Bools,
    Enum,
    Enums,
    PointsGroups,
    IntsGroups,
}

impl PlaceholderType {
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::None => "coNone",
            Self::Float => "coFloat",
            Self::Floats => "coFloats",
            Self::Int => "coInt",
            Self::Ints => "coInts",
            Self::String => "coString",
            Self::Strings => "coStrings",
            Self::Percent => "coPercent",
            Self::Percents => "coPercents",
            Self::FloatOrPercent => "coFloatOrPercent",
            Self::FloatsOrPercents => "coFloatsOrPercents",
            Self::Point => "coPoint",
            Self::Points => "coPoints",
            Self::Point3 => "coPoint3",
            Self::Bool => "coBool",
            Self::Bools => "coBools",
            Self::Enum => "coEnum",
            Self::Enums => "coEnums",
            Self::PointsGroups => "coPointsGroups",
            Self::IntsGroups => "coIntsGroups",
        }
    }

    pub const fn is_scalar(self) -> bool {
        !matches!(
            self,
            Self::Floats
                | Self::Ints
                | Self::Strings
                | Self::Percents
                | Self::FloatsOrPercents
                | Self::Points
                | Self::Bools
                | Self::Enums
                | Self::PointsGroups
                | Self::IntsGroups
        )
    }

    /// `selection_changed` type text (`EditGCodeDialog.cpp:400-411`).
    pub fn display_type(self) -> String {
        let (base, vector) = match self {
            Self::None => ("none", false),
            Self::Float | Self::Floats => ("float", matches!(self, Self::Floats)),
            Self::Int | Self::Ints => ("integer", matches!(self, Self::Ints)),
            Self::String | Self::Strings => ("string", matches!(self, Self::Strings)),
            Self::Percent | Self::Percents => ("percent", matches!(self, Self::Percents)),
            Self::FloatOrPercent | Self::FloatsOrPercents => {
                ("float or percent", matches!(self, Self::FloatsOrPercents))
            }
            Self::Point | Self::Points => ("point", matches!(self, Self::Points)),
            Self::Bool | Self::Bools => ("bool", matches!(self, Self::Bools)),
            Self::Enum | Self::Enums => ("enum", matches!(self, Self::Enums)),
            Self::Point3 => ("undef", false),
            Self::PointsGroups | Self::IntsGroups => ("undef", true),
        };
        if vector {
            format!("{base}[]")
        } else {
            base.to_owned()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlaceholderDefinition {
    pub list: PlaceholderList,
    pub key: &'static str,
    pub kind: PlaceholderType,
    pub label: &'static str,
    pub full_label: &'static str,
    pub tooltip: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpecificPlaceholders {
    pub key: &'static str,
    pub placeholders: &'static [&'static str],
}

macro_rules! def {
    ($list:expr, $key:expr, $kind:expr, $label:expr, $full:expr, $tooltip:expr) => {
        PlaceholderDefinition {
            list: $list,
            key: $key,
            kind: $kind,
            label: $label,
            full_label: $full,
            tooltip: $tooltip,
        }
    };
}

#[rustfmt::skip]
pub(crate) const PLACEHOLDER_DEFINITIONS: &[PlaceholderDefinition] = &[
    def!(PlaceholderList::Specific, "clear_to_x0", PlaceholderType::Bool, "Clear path to X0", "", "Whether the nozzle can move to X0 at the current height without hitting another printed object."),
    def!(PlaceholderList::Specific, "curr_accumulated_mass", PlaceholderType::Float, "Current accumulated mass", "", "Accumulated printed mass at the current layer."),
    def!(PlaceholderList::Specific, "curr_layer_mass", PlaceholderType::Float, "Previous layer mass", "", "Same as previous_layer_mass. Bambu Studio uses this name."),
    def!(PlaceholderList::Specific, "curr_physical_extruder_id", PlaceholderType::Int, "Current physical extruder ID", "", "Index of the physical extruder active for the current layer. The index is zero-based (first extruder has index 0)."),
    def!(PlaceholderList::Specific, "curr_y_acceleration_limit", PlaceholderType::Float, "Current Y acceleration limit", "", "Current Y-axis acceleration limit after the bed-mass adjustment."),
    def!(PlaceholderList::Specific, "current_extruder_id", PlaceholderType::Int, "Current extruder ID", "", "Index of the currently active physical extruder. The index is zero-based (first extruder has index 0)."),
    def!(PlaceholderList::Specific, "current_filament_id", PlaceholderType::Int, "Current filament ID", "", "Index of the currently active filament. The index is zero-based (first filament has index 0)."),
    def!(PlaceholderList::Specific, "current_hotend", PlaceholderType::Int, "Current hotend", "", "Hotend of the outgoing filament, given as its zero-based extruder index. On Bambu printers it is -1, or the nozzle ID when a filament moves between nozzles across layers."),
    def!(PlaceholderList::Specific, "current_nozzle_id", PlaceholderType::Int, "Current nozzle ID", "", "Index of the currently active nozzle. The index is zero-based (first nozzle has index 0)."),
    def!(PlaceholderList::Specific, "extrusion_role", PlaceholderType::String, "Extrusion role", "", "The new extrusion role/type that is going to be used\nPossible values:\n[\"Perimeter\", \"ExternalPerimeter\", \"OverhangPerimeter\", \"InternalInfill\", \"SolidInfill\", \"TopSolidInfill\", \"BottomSurface\", \"BridgeInfill\", \"GapFill\", \"Ironing\", \"Skirt\", \"Brim\", \"SupportMaterial\", \"SupportMaterialInterface\", \"SupportTransition\", \"WipeTower\", \"Mixed\"]"),
    def!(PlaceholderList::Specific, "fan_speed", PlaceholderType::None, "", "", ""),
    def!(PlaceholderList::Specific, "farthest_point_timelapse_enabled", PlaceholderType::Bool, "Farthest-point timelapse enabled", "", "Whether farthest-point timelapse positioning is active."),
    def!(PlaceholderList::Specific, "filament_cooling_before_tower", PlaceholderType::Floats, "Filament cooling before tower", "", "Temperature drop before entering the wipe tower."),
    def!(PlaceholderList::Specific, "filament_extruder_id", PlaceholderType::Int, "Filament extruder ID", "", "In filament start G-code, the index of the filament that is being loaded. In filament end G-code, the index of the filament that is being unloaded. The index is zero-based (first filament has index 0). At a tool change, filament end G-code gets the extruder index instead, unless the Type 1 wipe tower does the tool change. Machine end G-code gets the value from the last filament end G-code at the end of the print."),
    def!(PlaceholderList::Specific, "filament_retract_length_nc", PlaceholderType::Float, "Filament nozzle-change retract length", "", "Nozzle-change retraction length of the outgoing filament."),
    def!(PlaceholderList::Specific, "filament_tower_interface_print_temp", PlaceholderType::Int, "Interface layer print temperature", "", "Print temperature for prime tower interface layer (where different materials meet)."),
    def!(PlaceholderList::Specific, "filament_tower_interface_purge_volume", PlaceholderType::Float, "Interface layer purge length", "", "Purge length for prime tower interface layer (where different materials meet)."),
    def!(PlaceholderList::Specific, "first_flush_volume", PlaceholderType::Float, "First flush volume", "", "First half of the planned purge length, in mm of filament."),
    def!(PlaceholderList::Specific, "first_layer_temperature", PlaceholderType::Ints, "First layer temperature", "", "First-layer nozzle temperatures indexed by filament."),
    def!(PlaceholderList::Specific, "flush_length", PlaceholderType::Float, "Flush length", "", "Total flush length."),
    def!(PlaceholderList::Specific, "flush_length_1", PlaceholderType::Float, "Flush Length 1", "", "The first flush length."),
    def!(PlaceholderList::Specific, "flush_length_2", PlaceholderType::Float, "Flush Length 2", "", "The second flush length."),
    def!(PlaceholderList::Specific, "flush_length_3", PlaceholderType::Float, "Flush Length 3", "", "The third flush length."),
    def!(PlaceholderList::Specific, "flush_length_4", PlaceholderType::Float, "Flush Length 4", "", "The fourth flush length."),
    def!(PlaceholderList::Specific, "flush_temperatures", PlaceholderType::Ints, "Flush temperatures", "", "Flush temperatures for each filament."),
    def!(PlaceholderList::Specific, "flush_volumetric_speeds", PlaceholderType::Floats, "Flush volumetric speeds", "", "Flush volumetric speeds for each filament."),
    def!(PlaceholderList::Specific, "has_timelapse_safe_pos", PlaceholderType::Bool, "Has timelapse safe position", "", "Whether a safe timelapse position was found."),
    def!(PlaceholderList::Specific, "is_prime_tower_interface", PlaceholderType::Bool, "Prime tower interface", "", "Whether the current purge is for the prime tower interface layer (where different materials meet)."),
    def!(PlaceholderList::Specific, "last_extrusion_role", PlaceholderType::String, "Last extrusion role", "", "The previously used extrusion role/type\nPossible values:\n[\"Perimeter\", \"ExternalPerimeter\", \"OverhangPerimeter\", \"InternalInfill\", \"SolidInfill\", \"TopSolidInfill\", \"BottomSurface\", \"BridgeInfill\", \"GapFill\", \"Ironing\", \"Skirt\", \"Brim\", \"SupportMaterial\", \"SupportMaterialInterface\", \"SupportTransition\", \"WipeTower\", \"Mixed\"]"),
    def!(PlaceholderList::Specific, "layer_num", PlaceholderType::Int, "Layer number", "", "Index of the current layer. The index is zero-based (first layer has index 0). Before the first layer starts, it is -1. In extrusion role change G-code, the index is one-based (first layer has index 1)."),
    def!(PlaceholderList::Specific, "layer_z", PlaceholderType::Float, "Layer Z", "", "Height of the current layer above the print bed, measured to the top of the layer."),
    def!(PlaceholderList::Specific, "long_retraction_when_cut", PlaceholderType::Bool, "Long retraction when cut", "", "Whether long retraction is used when cutting filament."),
    def!(PlaceholderList::Specific, "max_layer_z", PlaceholderType::Float, "Maximal layer Z", "", "Height of the last layer above the print bed."),
    def!(PlaceholderList::Specific, "most_used_physical_extruder_id", PlaceholderType::Int, "Most-used physical extruder ID", "", "Index of the physical extruder used most often on the current layer. The index is zero-based (first extruder has index 0)."),
    def!(PlaceholderList::Specific, "new_extruder_retracted_length", PlaceholderType::Float, "New extruder retracted length", "", "Retraction length still applied to the incoming extruder from when it was parked."),
    def!(PlaceholderList::Specific, "new_extruder_variant", PlaceholderType::String, "New extruder variant", "", "Extruder type and nozzle volume type of the incoming extruder, such as \"Direct Drive High Flow\"."),
    def!(PlaceholderList::Specific, "new_filament_e_feedrate", PlaceholderType::Int, "New filament e feedrate", "", "The new filament extruder feedrate."),
    def!(PlaceholderList::Specific, "new_filament_temp", PlaceholderType::Int, "New filament temp", "", "The new filament temp."),
    def!(PlaceholderList::Specific, "new_retract_length", PlaceholderType::Float, "New retract length", "", "The retraction length of the new filament."),
    def!(PlaceholderList::Specific, "new_retract_length_toolchange", PlaceholderType::Float, "New retract length toolchange", "", "The toolchange retraction length of the new filament."),
    def!(PlaceholderList::Specific, "next_extruder", PlaceholderType::Int, "Next extruder", "", "Index of the filament that is being loaded. The index is zero-based (first filament has index 0)."),
    def!(PlaceholderList::Specific, "next_filament_id", PlaceholderType::Int, "Next filament ID", "", "Index of the incoming filament. The index is zero-based (first filament has index 0)."),
    def!(PlaceholderList::Specific, "next_hotend", PlaceholderType::Int, "Next hotend", "", "Hotend of the incoming filament, given as its zero-based extruder index. On Bambu printers it is -1, or the nozzle ID when a filament moves between nozzles across layers."),
    def!(PlaceholderList::Specific, "next_nozzle_id", PlaceholderType::Int, "Next nozzle ID", "", "Index of the nozzle associated with the incoming filament. The index is zero-based (first nozzle has index 0)."),
    def!(PlaceholderList::Specific, "nozzle_diameter_at_nozzle_id", PlaceholderType::Floats, "Nozzle diameters", "", "Nozzle diameters indexed by nozzle ID."),
    def!(PlaceholderList::Specific, "nozzle_temperature", PlaceholderType::Ints, "Nozzle temperature", "", "Nozzle temperatures indexed by filament."),
    def!(PlaceholderList::Specific, "nozzle_temperature_initial_layer", PlaceholderType::Ints, "First layer nozzle temperature", "", "First-layer nozzle temperatures indexed by filament."),
    def!(PlaceholderList::Specific, "nozzle_volume_types", PlaceholderType::Strings, "Nozzle volume types", "", "Nozzle volume types indexed by nozzle ID, such as \"Standard\" or \"High Flow\"."),
    def!(PlaceholderList::Specific, "old_extruder_variant", PlaceholderType::String, "Old extruder variant", "", "Extruder type and nozzle volume type of the outgoing extruder, such as \"Direct Drive High Flow\"."),
    def!(PlaceholderList::Specific, "old_filament_e_feedrate", PlaceholderType::Int, "Old filament e feedrate", "", "The old filament extruder feedrate."),
    def!(PlaceholderList::Specific, "old_filament_temp", PlaceholderType::Int, "Old filament temp", "", "The old filament temp."),
    def!(PlaceholderList::Specific, "old_retract_length", PlaceholderType::Float, "Old retract length", "", "The retraction length of the previous filament."),
    def!(PlaceholderList::Specific, "old_retract_length_toolchange", PlaceholderType::Float, "Old retract length toolchange", "", "The toolchange retraction length of the previous filament."),
    def!(PlaceholderList::Specific, "outer_wall_volumetric_speed", PlaceholderType::Float, "Outer wall volumetric speed", "", "Volumetric speed used for the outer wall."),
    def!(PlaceholderList::Specific, "previous_extruder", PlaceholderType::Int, "Previous extruder", "", "Index of the filament that is being unloaded. The index is zero-based (first filament has index 0). At the start of the print, when no filament is loaded yet, it is -1."),
    def!(PlaceholderList::Specific, "previous_layer_mass", PlaceholderType::Float, "Previous layer mass", "", "Printed mass of the previous layer."),
    def!(PlaceholderList::Specific, "relative_e_axis", PlaceholderType::Bool, "Relative e-axis", "", "Indicates if relative positioning is being used."),
    def!(PlaceholderList::Specific, "retraction_distance_when_cut", PlaceholderType::Float, "Retraction distance when cut", "", "Retraction distance used when cutting filament."),
    def!(PlaceholderList::Specific, "second_flush_volume", PlaceholderType::Float, "Second flush volume", "", "Second half of the planned purge length, in mm of filament."),
    def!(PlaceholderList::Specific, "temperature", PlaceholderType::Ints, "Temperature", "", "Nozzle temperatures indexed by filament."),
    def!(PlaceholderList::Specific, "timelapse_inline_photo", PlaceholderType::Bool, "Timelapse inline photo", "", "Whether the photo is taken where the nozzle already is, without moving to a safe timelapse position first."),
    def!(PlaceholderList::Specific, "timelapse_pos_x", PlaceholderType::Int, "Timelapse position X", "", "Selected X position for timelapse capture."),
    def!(PlaceholderList::Specific, "timelapse_pos_y", PlaceholderType::Int, "Timelapse position Y", "", "Selected Y position for timelapse capture."),
    def!(PlaceholderList::Specific, "toolchange_count", PlaceholderType::Int, "Toolchange count", "", "The number of toolchanges throughout the print."),
    def!(PlaceholderList::Specific, "toolchange_z", PlaceholderType::Float, "Toolchange Z", "", "The Z position during the toolchange."),
    def!(PlaceholderList::Specific, "travel_point_1_x", PlaceholderType::Float, "Travel point 1 X", "", "The travel point 1 X."),
    def!(PlaceholderList::Specific, "travel_point_1_y", PlaceholderType::Float, "Travel point 1 Y", "", "The travel point 1 Y."),
    def!(PlaceholderList::Specific, "travel_point_2_x", PlaceholderType::Float, "Travel point 2 X", "", "The travel point 2 X."),
    def!(PlaceholderList::Specific, "travel_point_2_y", PlaceholderType::Float, "Travel point 2 Y", "", "The travel point 2 Y."),
    def!(PlaceholderList::Specific, "travel_point_3_x", PlaceholderType::Float, "Travel point 3 X", "", "The travel point 3 X."),
    def!(PlaceholderList::Specific, "travel_point_3_y", PlaceholderType::Float, "Travel point 3 Y", "", "The travel point 3 Y."),
    def!(PlaceholderList::Specific, "wipe_avoid_perimeter", PlaceholderType::Bool, "Avoid wipe perimeter", "", "Whether travel should avoid the wipe perimeter."),
    def!(PlaceholderList::Specific, "wipe_avoid_pos_x", PlaceholderType::Float, "Wipe tower avoidance X", "", "X position just beside the wipe tower that the nozzle moves to so it stays clear of the tower."),
    def!(PlaceholderList::Specific, "wipe_tower_center_pos_valid", PlaceholderType::Bool, "Wipe tower wait position valid", "", "Same as wipe_tower_wait_pos_valid. Bambu Studio uses this name."),
    def!(PlaceholderList::Specific, "wipe_tower_center_pos_x", PlaceholderType::Float, "Wipe tower wait position X", "", "Same as wipe_tower_wait_pos_x. Bambu Studio uses this name."),
    def!(PlaceholderList::Specific, "wipe_tower_center_pos_y", PlaceholderType::Float, "Wipe tower wait position Y", "", "Same as wipe_tower_wait_pos_y. Bambu Studio uses this name."),
    def!(PlaceholderList::Specific, "wipe_tower_wait_pos_valid", PlaceholderType::Bool, "Wipe tower wait position valid", "", "Whether the wait position is set, which is the case when the print has a wipe tower."),
    def!(PlaceholderList::Specific, "wipe_tower_wait_pos_x", PlaceholderType::Float, "Wipe tower wait position X", "", "X coordinate of the nozzle's wipe-tower wait position, 2 mm outside the tower edge."),
    def!(PlaceholderList::Specific, "wipe_tower_wait_pos_y", PlaceholderType::Float, "Wipe tower wait position Y", "", "Y coordinate of the nozzle's wipe-tower wait position."),
    def!(PlaceholderList::Specific, "x_after_toolchange", PlaceholderType::Float, "X after toolchange", "", "The X pos after toolchange."),
    def!(PlaceholderList::Specific, "y_after_toolchange", PlaceholderType::Float, "Y after toolchange", "", "The Y pos after toolchange."),
    def!(PlaceholderList::Specific, "z_after_toolchange", PlaceholderType::Float, "Z after toolchange", "", "The Z pos after toolchange."),
    def!(PlaceholderList::ReadOnlySlicingStates, "zhop", PlaceholderType::Float, "Current Z-hop", "", "Contains Z-hop present at the beginning of the custom G-code block."),
    def!(PlaceholderList::ReadWriteSlicingStates, "e_position", PlaceholderType::Floats, "Absolute E position", "", "Current position of the extruder axis. Only used with absolute extruder addressing."),
    def!(PlaceholderList::ReadWriteSlicingStates, "e_restart_extra", PlaceholderType::Floats, "Extra de-retraction", "", "Currently planned extra extruder priming after de-retraction."),
    def!(PlaceholderList::ReadWriteSlicingStates, "e_retracted", PlaceholderType::Floats, "Retraction", "", "Retraction state at the beginning of the custom G-code block. If the custom G-code moves the extruder axis, it should write to this variable so OrcaSlicer de-retracts correctly when it gets control back."),
    def!(PlaceholderList::ReadWriteSlicingStates, "position", PlaceholderType::Floats, "Position", "", "Position of the extruder at the beginning of the custom G-code block. If the custom G-code travels somewhere else, it should write to this variable so OrcaSlicer knows where it travels from when it gets control back."),
    def!(PlaceholderList::OtherSlicingStates, "curr_bed_type", PlaceholderType::String, "Current bed type", "", "Name of the currently selected bed plate type (e.g. 'Textured PEI Plate', 'Smooth High Temp Plate')."),
    def!(PlaceholderList::OtherSlicingStates, "current_extruder", PlaceholderType::Int, "Current extruder", "", "Zero-based index of currently used extruder."),
    def!(PlaceholderList::OtherSlicingStates, "current_object_idx", PlaceholderType::Int, "Current object index", "", "Specific for sequential printing. Zero-based index of currently printed object."),
    def!(PlaceholderList::OtherSlicingStates, "has_single_extruder_multi_material_priming", PlaceholderType::Bool, "Has single extruder MM priming", "", "Are the extra multi-material priming regions used in this print?"),
    def!(PlaceholderList::OtherSlicingStates, "has_wipe_tower", PlaceholderType::Bool, "Has wipe tower", "", "Whether or not wipe tower is being generated in the print."),
    def!(PlaceholderList::OtherSlicingStates, "imex_mode", PlaceholderType::String, "IDEX/IQEX active mode", "", "Name of the active IDEX/IQEX parallel print mode for this plate (e.g. 'primary', 'mirror', 'copy'). Empty string if IDEX/IQEX is not enabled."),
    def!(PlaceholderList::OtherSlicingStates, "imex_mode_gcode", PlaceholderType::String, "IDEX/IQEX active mode G-code", "", "The raw mode G-code template for the active IDEX/IQEX parallel print mode, after placeholder evaluation. Globals defined here flow into machine_start_gcode."),
    def!(PlaceholderList::OtherSlicingStates, "imex_mode_index", PlaceholderType::Int, "IDEX/IQEX active mode index", "", "Zero-based index of the active IDEX/IQEX parallel print mode within imex_mode_names."),
    def!(PlaceholderList::OtherSlicingStates, "in_head_wrap_detect_zone", PlaceholderType::Bool, "In head wrap detect zone", "", "Indicates if the first layer overlaps with the head wrap zone."),
    def!(PlaceholderList::OtherSlicingStates, "initial_extruder", PlaceholderType::Int, "Initial extruder", "", "Zero-based index of the first extruder used in the print. Same as initial_tool."),
    def!(PlaceholderList::OtherSlicingStates, "initial_no_support_extruder", PlaceholderType::Int, "Initial no support extruder", "", "Zero-based index of the first extruder used for printing without support. Same as initial_no_support_tool."),
    def!(PlaceholderList::OtherSlicingStates, "initial_tool", PlaceholderType::Int, "Initial tool", "", "Zero-based index of the first extruder used in the print. Same as initial_extruder."),
    def!(PlaceholderList::OtherSlicingStates, "is_extruder_used", PlaceholderType::Bools, "Is extruder used?", "", "Vector of booleans stating whether a given extruder is used in the print."),
    def!(PlaceholderList::OtherSlicingStates, "num_extruders", PlaceholderType::Int, "Number of extruders", "", "Total number of extruders, regardless of whether they are used in the current print."),
    def!(PlaceholderList::PrintStatistics, "extruded_volume", PlaceholderType::Floats, "Volume per extruder", "", "Total filament volume extruded per extruder during the entire print."),
    def!(PlaceholderList::PrintStatistics, "extruded_volume_total", PlaceholderType::Float, "Total volume", "", "Total volume of filament used during the entire print."),
    def!(PlaceholderList::PrintStatistics, "extruded_weight", PlaceholderType::Floats, "Weight per extruder", "", "Weight per extruder extruded during the entire print. Calculated from filament_density value in Filament Settings."),
    def!(PlaceholderList::PrintStatistics, "extruded_weight_total", PlaceholderType::Float, "Total weight", "", "Total weight of the print. Calculated from filament_density value in Filament Settings."),
    def!(PlaceholderList::PrintStatistics, "normal_print_time", PlaceholderType::String, "Print time (normal mode)", "", "Estimated print time when printed in normal mode (i.e. not in silent mode). Same as print_time."),
    def!(PlaceholderList::PrintStatistics, "print_time", PlaceholderType::String, "Print time (normal mode)", "", "Estimated print time when printed in normal mode (i.e. not in silent mode). Same as normal_print_time."),
    def!(PlaceholderList::PrintStatistics, "print_time_day", PlaceholderType::String, "Print time (days component)", "", "Estimated print time day component (normal mode). Replaced with actual value during post-processing."),
    def!(PlaceholderList::PrintStatistics, "print_time_hour", PlaceholderType::String, "Print time (hours component)", "", "Estimated print time hour component (normal mode). Replaced with actual value during post-processing."),
    def!(PlaceholderList::PrintStatistics, "print_time_minute", PlaceholderType::String, "Print time (minutes component)", "", "Estimated print time minute component (normal mode). Replaced with actual value during post-processing."),
    def!(PlaceholderList::PrintStatistics, "print_time_sec", PlaceholderType::String, "Print time (seconds component)", "", "Estimated print time second component (normal mode). Replaced with actual value during post-processing."),
    def!(PlaceholderList::PrintStatistics, "print_time_total_sec", PlaceholderType::String, "Print time (total seconds)", "", "Total estimated print time in seconds. Replaced with actual value during post-processing."),
    def!(PlaceholderList::PrintStatistics, "silent_print_time", PlaceholderType::String, "Print time (silent mode)", "", "Estimated print time when printed in silent mode."),
    def!(PlaceholderList::PrintStatistics, "total_cost", PlaceholderType::Float, "Total cost", "", "Total cost of all material used in the print. Calculated from filament_cost value in Filament Settings."),
    def!(PlaceholderList::PrintStatistics, "total_layer_count", PlaceholderType::Int, "Total layer count", "", "Number of layers in the entire print."),
    def!(PlaceholderList::PrintStatistics, "total_toolchanges", PlaceholderType::Int, "Total tool changes", "", "Number of tool changes during the print."),
    def!(PlaceholderList::PrintStatistics, "total_weight", PlaceholderType::Float, "Total weight", "", "Total weight of the print. Calculated from filament_density value in Filament Settings."),
    def!(PlaceholderList::PrintStatistics, "total_wipe_tower_cost", PlaceholderType::Float, "Total wipe tower cost", "", "Total cost of the material wasted on the wipe tower. Calculated from filament_cost value in Filament Settings."),
    def!(PlaceholderList::PrintStatistics, "total_wipe_tower_filament", PlaceholderType::Float, "Total wipe tower filament", "", "Total length of filament used on the wipe tower, in mm."),
    def!(PlaceholderList::PrintStatistics, "used_filament", PlaceholderType::Float, "Used filament", "", "Total length of filament used in the print."),
    def!(PlaceholderList::PrintStatistics, "used_filament_length", PlaceholderType::String, "Filament length (meters)", "", "Total filament length used in meters. Replaced with actual value during post-processing."),
    def!(PlaceholderList::ObjectsInfo, "input_filename", PlaceholderType::String, "Full input filename", "", "Source filename of the first object."),
    def!(PlaceholderList::ObjectsInfo, "input_filename_base", PlaceholderType::String, "Input filename without extension", "", "Source filename of the first object, without extension."),
    def!(PlaceholderList::ObjectsInfo, "num_instances", PlaceholderType::Int, "Number of instances", "", "Total number of object instances in the print, summed over all objects."),
    def!(PlaceholderList::ObjectsInfo, "num_objects", PlaceholderType::Int, "Number of objects", "", "Total number of objects in the print."),
    def!(PlaceholderList::ObjectsInfo, "plate_name", PlaceholderType::String, "Plate name", "", "Name of the plate sliced."),
    def!(PlaceholderList::ObjectsInfo, "scale", PlaceholderType::Strings, "Scale per object", "", "Contains a string with the information about what scaling was applied to the individual objects. Indexing of the objects is zero-based (first object has index 0).\nExample: 'x:100% y:50% z:100%'."),
    def!(PlaceholderList::Dimensions, "first_layer_center_no_wipe_tower", PlaceholderType::Floats, "First layer center without wipe tower", "", "The vector has two elements: X and Y coordinate of the point. Values in mm."),
    def!(PlaceholderList::Dimensions, "first_layer_height", PlaceholderType::Float, "First layer height", "", "Height of the first layer."),
    def!(PlaceholderList::Dimensions, "first_layer_print_convex_hull", PlaceholderType::Points, "First layer convex hull", "", "Vector of points of the first layer convex hull. Each element has the following format:'[x, y]' (x and y are floating-point numbers in mm)."),
    def!(PlaceholderList::Dimensions, "first_layer_print_max", PlaceholderType::Floats, "Top-right corner of the first layer bounding box", "", "The vector has two elements: X and Y coordinate of the point. Values in mm."),
    def!(PlaceholderList::Dimensions, "first_layer_print_min", PlaceholderType::Floats, "Bottom-left corner of the first layer bounding box", "", "The vector has two elements: X and Y coordinate of the point. Values in mm."),
    def!(PlaceholderList::Dimensions, "first_layer_print_size", PlaceholderType::Floats, "Size of the first layer bounding box", "", "The vector has two elements: X and Y dimension of the bounding box. Values in mm."),
    def!(PlaceholderList::Dimensions, "print_bed_max", PlaceholderType::Floats, "Top-right corner of print bed bounding box", "", "The vector has two elements: X and Y coordinate of the point. Values in mm."),
    def!(PlaceholderList::Dimensions, "print_bed_min", PlaceholderType::Floats, "Bottom-left corner of print bed bounding box", "", "The vector has two elements: X and Y coordinate of the point. Values in mm."),
    def!(PlaceholderList::Dimensions, "print_bed_size", PlaceholderType::Floats, "Size of the print bed bounding box", "", "The vector has two elements: X and Y dimension of the bounding box. Values in mm."),
    def!(PlaceholderList::Temperatures, "bed_temperature", PlaceholderType::Ints, "Bed temperature", "", "Vector of bed temperatures for each extruder/filament."),
    def!(PlaceholderList::Temperatures, "bed_temperature_initial_layer", PlaceholderType::Ints, "First layer bed temperature", "", "Vector of first layer bed temperatures for each extruder/filament. Provides the same value as first_layer_bed_temperature."),
    def!(PlaceholderList::Temperatures, "bed_temperature_initial_layer_single", PlaceholderType::Int, "First layer bed temperature (initial extruder)", "", "First layer bed temperature for the initial extruder. Same as bed_temperature_initial_layer[initial_extruder]"),
    def!(PlaceholderList::Temperatures, "chamber_minimal_temperature", PlaceholderType::Ints, "Chamber minimal temperature", "", "Vector of minimal chamber temperatures for each extruder/filament."),
    def!(PlaceholderList::Temperatures, "chamber_temperature", PlaceholderType::Ints, "Chamber temperature", "", "Vector of chamber temperatures for each extruder/filament."),
    def!(PlaceholderList::Temperatures, "first_layer_bed_temperature", PlaceholderType::Ints, "First layer bed temperature", "", "Vector of first layer bed temperatures for each extruder/filament. Provides the same value as bed_temperature_initial_layer."),
    def!(PlaceholderList::Temperatures, "first_layer_temperature", PlaceholderType::Ints, "First layer temperature", "", "Vector of first layer temperatures for each extruder/filament."),
    def!(PlaceholderList::Temperatures, "overall_chamber_temperature", PlaceholderType::Int, "Overall chamber temperature", "", "Overall chamber temperature. This value is the maximum chamber temperature of any extruder/filament used."),
    def!(PlaceholderList::Timestamps, "day", PlaceholderType::Int, "Day", "", ""),
    def!(PlaceholderList::Timestamps, "hour", PlaceholderType::Int, "Hour", "", ""),
    def!(PlaceholderList::Timestamps, "minute", PlaceholderType::Int, "Minute", "", ""),
    def!(PlaceholderList::Timestamps, "month", PlaceholderType::Int, "Month", "", ""),
    def!(PlaceholderList::Timestamps, "second", PlaceholderType::Int, "Second", "", ""),
    def!(PlaceholderList::Timestamps, "timestamp", PlaceholderType::String, "Timestamp", "", "String containing current time in yyyyMMdd-hhmmss format."),
    def!(PlaceholderList::Timestamps, "year", PlaceholderType::Int, "Year", "", ""),
    def!(PlaceholderList::OtherPresets, "filament_preset", PlaceholderType::String, "Filament preset name", "", "Names of the filament presets used for slicing. The variable is a vector containing one name for each extruder."),
    def!(PlaceholderList::OtherPresets, "physical_printer_preset", PlaceholderType::String, "Physical printer name", "", "Name of the physical printer used for slicing."),
    def!(PlaceholderList::OtherPresets, "print_preset", PlaceholderType::String, "Print preset name", "", "Name of the print preset used for slicing."),
    def!(PlaceholderList::OtherPresets, "printer_preset", PlaceholderType::String, "Printer preset name", "", "Name of the printer preset used for slicing."),
];

#[rustfmt::skip]
static SPECIFIC_PLACEHOLDERS: &[SpecificPlaceholders] = &[
    SpecificPlaceholders { key: "before_layer_change_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z"] },
    SpecificPlaceholders { key: "change_extrusion_role_gcode", placeholders: &["layer_num", "layer_z", "extrusion_role", "last_extrusion_role"] },
    SpecificPlaceholders { key: "change_filament_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "next_extruder", "previous_extruder", "current_hotend", "next_hotend", "current_nozzle_id", "next_nozzle_id", "current_filament_id", "next_filament_id", "old_extruder_variant", "new_extruder_variant", "nozzle_diameter_at_nozzle_id", "nozzle_volume_types", "filament_retract_length_nc", "new_extruder_retracted_length", "outer_wall_volumetric_speed", "fan_speed", "first_flush_volume", "flush_length_1", "flush_length_2", "flush_length_3", "flush_length_4", "flush_length", "flush_volumetric_speeds", "flush_temperatures", "filament_cooling_before_tower", "wipe_avoid_perimeter", "wipe_avoid_pos_x", "is_prime_tower_interface", "filament_tower_interface_purge_volume", "filament_tower_interface_print_temp", "wipe_tower_wait_pos_x", "wipe_tower_wait_pos_y", "wipe_tower_wait_pos_valid", "wipe_tower_center_pos_x", "wipe_tower_center_pos_y", "wipe_tower_center_pos_valid", "temperature", "nozzle_temperature", "first_layer_temperature", "nozzle_temperature_initial_layer", "new_filament_e_feedrate", "new_filament_temp", "new_retract_length", "new_retract_length_toolchange", "old_filament_e_feedrate", "old_filament_temp", "old_retract_length", "old_retract_length_toolchange", "relative_e_axis", "second_flush_volume", "toolchange_count", "toolchange_z", "travel_point_1_x", "travel_point_1_y", "travel_point_2_x", "travel_point_2_y", "travel_point_3_x", "travel_point_3_y", "x_after_toolchange", "y_after_toolchange", "z_after_toolchange"] },
    SpecificPlaceholders { key: "filament_change_extrusion_role_gcode", placeholders: &["layer_num", "layer_z", "extrusion_role", "last_extrusion_role"] },
    SpecificPlaceholders { key: "filament_end_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "filament_extruder_id", "current_filament_id", "current_extruder_id", "current_nozzle_id", "nozzle_diameter_at_nozzle_id", "nozzle_volume_types", "retraction_distance_when_cut", "long_retraction_when_cut", "temperature", "nozzle_temperature", "first_layer_temperature", "nozzle_temperature_initial_layer"] },
    SpecificPlaceholders { key: "filament_start_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "filament_extruder_id", "current_filament_id", "current_extruder_id", "current_nozzle_id", "nozzle_diameter_at_nozzle_id", "nozzle_volume_types", "retraction_distance_when_cut", "long_retraction_when_cut", "temperature", "nozzle_temperature", "first_layer_temperature", "nozzle_temperature_initial_layer"] },
    SpecificPlaceholders { key: "file_start_gcode", placeholders: &[] },
    SpecificPlaceholders { key: "layer_change_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "most_used_physical_extruder_id", "current_filament_id", "current_nozzle_id", "curr_y_acceleration_limit", "curr_accumulated_mass", "previous_layer_mass", "curr_layer_mass"] },
    SpecificPlaceholders { key: "machine_end_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "filament_extruder_id", "current_filament_id", "current_extruder_id", "current_nozzle_id", "nozzle_diameter_at_nozzle_id", "nozzle_volume_types"] },
    SpecificPlaceholders { key: "machine_pause_gcode", placeholders: &[] },
    SpecificPlaceholders { key: "machine_start_gcode", placeholders: &[] },
    SpecificPlaceholders { key: "printing_by_object_gcode", placeholders: &[] },
    SpecificPlaceholders { key: "process_change_extrusion_role_gcode", placeholders: &["layer_num", "layer_z", "extrusion_role", "last_extrusion_role"] },
    SpecificPlaceholders { key: "template_custom_gcode", placeholders: &[] },
    SpecificPlaceholders { key: "time_lapse_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "most_used_physical_extruder_id", "curr_physical_extruder_id", "timelapse_pos_x", "timelapse_pos_y", "has_timelapse_safe_pos", "timelapse_inline_photo", "farthest_point_timelapse_enabled", "clear_to_x0"] },
    SpecificPlaceholders { key: "wrapping_detection_gcode", placeholders: &["layer_num", "layer_z", "max_layer_z", "most_used_physical_extruder_id", "curr_physical_extruder_id"] },
];

pub fn custom_gcode_definition_table() -> &'static [PlaceholderDefinition] {
    PLACEHOLDER_DEFINITIONS
}

/// `custom_gcode_specific_placeholders()` (`PrintConfig.cpp:13710-13713`), in its map order.
pub fn custom_gcode_specific_placeholders() -> &'static [SpecificPlaceholders] {
    SPECIFIC_PLACEHOLDERS
}

pub(crate) fn definition_for(
    list: PlaceholderList,
    key: &str,
) -> Option<&'static PlaceholderDefinition> {
    PLACEHOLDER_DEFINITIONS
        .iter()
        .find(|def| def.list == list && def.key == key)
}
