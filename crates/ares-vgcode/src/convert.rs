// Ports AGPL-licensed OrcaSlicer `src/slic3r/GUI/LibVGCode/LibVGCodeWrapper.cpp`
// `convert(const GCodeProcessorResult&, ...)` (`:191-268`) and the role / move
// type / color conversions it uses (`:46-146`).

use ares_core::ExtrusionRole;
use ares_core::gcode_processor::{CustomGCodeType, EMoveType, GCodeProcessorResult, MoveVertex};

use crate::{
    Color, DUMMY_COLOR, GCodeExtrusionRole, GCodeInputData, MoveType, OptionType, PathVertex,
    TimeMode, move_type_to_option,
};

/// `LibVGCodeWrapper::convert` with result-derived palettes from
/// `Plater.cpp:16927-16946` and `GUI_Preview.cpp:680-688` (G-code viewer path).
pub fn from_processor_result(result: &GCodeProcessorResult) -> GCodeInputData {
    let mut conversion = ProcessorConversion::new(result);
    for chunk in result.moves.chunks() {
        conversion.extend(chunk);
    }
    conversion.finish()
}

/// Chunk-wise `LibVGCodeWrapper::convert`; only the adjacent previous move is retained.
pub struct ProcessorConversion {
    data: GCodeInputData,
    previous: Option<MoveVertex>,
    move_id: usize,
    src_layer_id: Option<u32>,
    layer_id: u32,
    counts: [u32; MoveType::COUNT],
}

impl ProcessorConversion {
    pub fn new(result: &GCodeProcessorResult) -> Self {
        let tools_colors: Vec<_> = result
            .extruder_colors
            .iter()
            .map(|color| decode(color))
            .collect();
        let mut color_print_colors = tools_colors.clone();
        if !result.custom_gcode_per_print_z.is_empty() {
            color_print_colors.extend(
                result
                    .custom_gcode_per_print_z
                    .iter()
                    .filter(|item| item.kind == CustomGCodeType::ColorChange)
                    .map(|item| decode(&item.color)),
            );
            color_print_colors.push([128; 3]);
        }
        let moves = &result.moves;
        let mut path_starts = 0usize;
        let mut prev_move: Option<&MoveVertex> = None;
        let mut first_pair = true;
        for curr in moves {
            let Some(prev) = prev_move.replace(curr) else {
                continue;
            };
            if starts_path(prev, curr, move_type(curr.move_type), first_pair) {
                path_starts += 1;
            }
            first_pair = false;
        }
        let vertex_count = moves.len().saturating_sub(1) + path_starts;
        Self {
            data: GCodeInputData {
                spiral_vase_mode: result.spiral_vase_mode,
                vertices: Vec::with_capacity(vertex_count),
                tools_colors,
                color_print_colors,
            },
            previous: None,
            move_id: 0,
            src_layer_id: None,
            layer_id: 0,
            counts: [0; MoveType::COUNT],
        }
    }

    pub fn extend(&mut self, moves: &[MoveVertex]) {
        for curr in moves {
            let move_type = move_type(curr.move_type);
            if !curr.internal_only {
                self.counts[move_type.index()] += 1;
            }
            let previous = self.previous.replace(*curr);
            self.move_id += 1;
            let Some(prev) = previous else { continue };
            // LibVGCodeWrapper.cpp:259-277: renumber distinct layer_ids consecutively
            // from 0 so empty layers cannot leave gaps for Layers::update.
            if self.src_layer_id != Some(curr.layer_id) {
                if self.src_layer_id.is_some() {
                    self.layer_id += 1;
                }
                self.src_layer_id = Some(curr.layer_id);
            }
            if starts_path(&prev, curr, move_type, self.move_id == 2) {
                // Phantom vertex at the preceding position; its times stay zero.
                self.data.vertices.push(PathVertex {
                    position: prev.position,
                    actual_feedrate: prev.actual_feedrate,
                    times: [0.0; TimeMode::COUNT],
                    ..vertex(curr, move_type, self.layer_id)
                });
            }
            self.data
                .vertices
                .push(vertex(curr, move_type, self.layer_id));
        }
    }

    pub fn finish(self) -> GCodeInputData {
        self.data
    }

    /// Returns the converted input data alongside `move_type_counts` accumulated in the same pass.
    pub fn finish_with_counts(self) -> (GCodeInputData, [u32; MoveType::COUNT]) {
        (self.data, self.counts)
    }
}

fn starts_path(prev: &MoveVertex, curr: &MoveVertex, curr_type: MoveType, first: bool) -> bool {
    matches!(
        move_type_to_option(curr_type),
        None | Some(OptionType::Travels | OptionType::Wipes)
    ) && (first
        || prev.move_type != curr.move_type
        || prev.extrusion_role != curr.extrusion_role
        || prev.mm3_per_mm != curr.mm3_per_mm
        || prev.acceleration != curr.acceleration
        || prev.jerk != curr.jerk)
}

/// Stealth time (deferred by M853) stays zero.
fn vertex(curr: &MoveVertex, move_type: MoveType, layer_id: u32) -> PathVertex {
    PathVertex {
        position: curr.position,
        height: curr.height,
        width: curr.width,
        feedrate: curr.feedrate,
        actual_feedrate: curr.actual_feedrate,
        mm3_per_mm: curr.mm3_per_mm,
        fan_speed: curr.fan_speed,
        temperature: curr.temperature,
        role: role(curr.extrusion_role),
        move_type,
        gcode_id: curr.gcode_id,
        layer_id,
        extruder_id: curr.extruder_id,
        color_id: curr.cp_color_id,
        times: [curr.time, 0.0],
        layer_duration: 0.0,
        pressure_advance: curr.pressure_advance,
        acceleration: curr.acceleration,
        jerk: curr.jerk,
    }
}

/// GCodeViewer::load_as_preview `m_move_type_counts` (`GCodeViewer.cpp:1318-1324`):
/// processed moves by `MoveType` index, internal split moves skipped.
pub fn move_type_counts(
    moves: &ares_core::gcode_processor::ChunkedMoves,
) -> [u32; MoveType::COUNT] {
    let mut counts = [0; MoveType::COUNT];
    for m in moves {
        if !m.internal_only {
            counts[move_type(m.move_type).index()] += 1;
        }
    }
    counts
}

const fn move_type(move_type: EMoveType) -> MoveType {
    match move_type {
        EMoveType::Noop => MoveType::Noop,
        EMoveType::Retract => MoveType::Retract,
        EMoveType::Unretract => MoveType::Unretract,
        EMoveType::Seam => MoveType::Seam,
        EMoveType::ToolChange => MoveType::ToolChange,
        EMoveType::ColorChange => MoveType::ColorChange,
        EMoveType::PausePrint => MoveType::PausePrint,
        EMoveType::CustomGCode => MoveType::CustomGCode,
        EMoveType::Travel => MoveType::Travel,
        EMoveType::Wipe => MoveType::Wipe,
        EMoveType::Extrude => MoveType::Extrude,
    }
}

const fn role(role: ExtrusionRole) -> GCodeExtrusionRole {
    match role {
        ExtrusionRole::None => GCodeExtrusionRole::None,
        ExtrusionRole::Perimeter => GCodeExtrusionRole::Perimeter,
        ExtrusionRole::ExternalPerimeter => GCodeExtrusionRole::ExternalPerimeter,
        ExtrusionRole::OverhangPerimeter => GCodeExtrusionRole::OverhangPerimeter,
        ExtrusionRole::InternalInfill => GCodeExtrusionRole::InternalInfill,
        ExtrusionRole::SolidInfill => GCodeExtrusionRole::SolidInfill,
        ExtrusionRole::TopSolidInfill => GCodeExtrusionRole::TopSolidInfill,
        ExtrusionRole::BottomSurface => GCodeExtrusionRole::BottomSurface,
        ExtrusionRole::Ironing => GCodeExtrusionRole::Ironing,
        ExtrusionRole::BridgeInfill => GCodeExtrusionRole::BridgeInfill,
        ExtrusionRole::InternalBridgeInfill => GCodeExtrusionRole::InternalBridgeInfill,
        ExtrusionRole::GapFill => GCodeExtrusionRole::GapFill,
        ExtrusionRole::Skirt => GCodeExtrusionRole::Skirt,
        ExtrusionRole::Brim => GCodeExtrusionRole::Brim,
        ExtrusionRole::SupportMaterial => GCodeExtrusionRole::SupportMaterial,
        ExtrusionRole::SupportMaterialInterface => GCodeExtrusionRole::SupportMaterialInterface,
        ExtrusionRole::SupportTransition => GCodeExtrusionRole::SupportTransition,
        ExtrusionRole::WipeTower => GCodeExtrusionRole::WipeTower,
        ExtrusionRole::Custom => GCodeExtrusionRole::Custom,
        ExtrusionRole::Mixed => GCodeExtrusionRole::Mixed,
    }
}

/// `convert(const std::string&)` over `decode_color` (`Color.cpp:332-367`):
/// `#RRGGBB` / `#RRGGBBAA`, invalid digit pairs stay black, and the ORCA
/// minimum brightness clamps each channel to 48.
fn decode(color: &str) -> Color {
    let bytes = color.as_bytes();
    if !matches!(bytes.len(), 7 | 9) || bytes[0] != b'#' {
        return DUMMY_COLOR;
    }
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    std::array::from_fn(|i| {
        let value = match (digit(bytes[1 + 2 * i]), digit(bytes[2 + 2 * i])) {
            (Some(high), Some(low)) => f32::from(high * 16 + low) * INV_255,
            _ => 0.0,
        };
        ((value * 255.0) as u8).max(48)
    })
}

const INV_255: f32 = 1.0 / 255.0;
