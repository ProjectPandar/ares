// The project's filament slots and their edits (`Sidebar` filament rows, slic3r/GUI/Plater.cpp).
export interface FilamentSlots {
  /**
   * Each slot's primary colour, its `filament_multi_colour` colours (else the primary) and whether they are a
   * gradient (`filament_color_picker_value`, PresetComboBoxes.cpp:90-104).
   */
  slots: {
    preset: string;
    colour: string;
    colours: string[];
    gradient: boolean;
    isMixed: boolean;
    /** A mixed slot's `filament_mixed_gradient`. */
    mixedGradient: boolean;
    /** A mixed slot's `filament_mixed_gradient_range`. */
    mixedGradientRange: string;
    /** A mixed slot's `filament_mixed_gradient_curve`. */
    mixedGradientCurve: string;
    /** A mixed slot's `filament_mixed_gradient_per_part`. */
    mixedGradientPerPart: boolean;
    /** A gradient slot's component order reverses when the range's end is not below its start. */
    mixedGradientReversed: boolean;
    /** A mixed gradient slot's vertical fade, bottom-to-top. */
    gradientRamp: string[];
    components: number[];
    percentages: number[];
  }[];
  canAdd: boolean;
  canAddMixed: boolean;
  canRemove: boolean;
  edited: boolean;
  /** The session's stored colour keys, which `export_selections` (PresetBundle.cpp:4264-4273) writes verbatim. */
  palette: {
    filament_colour: string[];
    filament_multi_colour: string[];
    filament_colour_type: string[];
  };
}

export type FilamentSlotEdit =
  | { kind: "add" }
  /** Add Mixed Filament's OK: two physical slots and their whole percentages, 10 to 90, summing to 100. */
  | { kind: "add_mixed"; components: [number, number]; ratios: [number, number] }
  /**
   * Edit Mixed Filament's OK on a two-component mixed slot without a gradient: its new physical slots and whole
   * percentages, written in place.
   */
  | { kind: "edit_mixed"; slot: number; components: [number, number]; ratios: [number, number] }
  | { kind: "delete"; slot: number }
  | { kind: "merge"; source: number; target: number; confirmed?: boolean }
  /** The colour picker's selection: one colour, or 2 to 7 gradient colours, each `#RRGGBB` or `#RRGGBBAA`. */
  | { kind: "colour"; slot: number; colours: string[]; gradient: boolean }
  /** The colour picker's selection without recalculating the slot's flush transitions (disabled auto flush). */
  | { kind: "colour_keep_flush"; slot: number; colours: string[]; gradient: boolean }
  /** The Flushing volumes dialog's OK: a p x p matrix over the physical slots and a multiplier per nozzle. */
  | { kind: "flush"; matrices: number[][]; multipliers: number[] }
  /** `auto_calc_flushing_volumes` after a preset change: the slot's transitions, or every slot's without one. */
  | { kind: "recalculate"; slot?: number }
  /** The caller's selection took over `FlushingVolumes.stored`, so it holds the edits made so far. */
  | { kind: "taken_over" }
  /** Other presets replace the opened project's own, whose slot edits wait until `return_to_project`. */
  | { kind: "leave_project" }
  | { kind: "return_to_project" };
