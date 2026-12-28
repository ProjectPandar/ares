/** `CustomGCode::Type` (CustomGCode.hpp:14-22). */
export type TickType = "ColorChange" | "PausePrint" | "ToolChange" | "Template" | "Custom" | "Unknown";

/** One `CustomGCode::Item` (CustomGCode.hpp:24-43) of a plate's set. */
export interface LayerTick {
  /** The slider's value at the tick's layer (`GetTicksValues`, IMSlider.cpp:255-270). */
  printZ: number;
  type: TickType;
  /** One-based filament id. */
  extruder: number;
  color: string;
  extra: string;
}

/** A plate's `CustomGCode::Info` (CustomGCode.hpp:82-92), its ticks in the file's order. */
export interface PlateTicks {
  mode: "Undef" | "SingleExtruder" | "MultiAsSingle" | "MultiExtruder";
  ticks: LayerTick[];
}

/**
 * A plate's ticks with the slider state the Preview computes for the plate
 * (`Preview::update_layers_slider_mode`, GUI_Preview.cpp:498-543): `mode` is the
 * mode a commit carries, `canChangeColour` the slider's `m_can_change_color`.
 */
export interface PlateSliderTicks extends PlateTicks {
  canChangeColour: boolean;
  /** One-based filament printing the whole plate, or -1 (`m_only_extruder`). */
  onlyExtruder: number;
  /** Print sequence is by object (`m_draw_mode == dmSequentialFffPrint`). */
  sequential: boolean;
  spiralVase: boolean;
  templateCustomGcode: string;
  machinePauseGcode: string;
}
