/** The Publish dialog's key sets (`PublishSettings.cpp:270-368`, `PublishSettingsDialog.cpp:2375-2387`). */
export interface PublishKeyLists {
  /** Printer rows the dialog may show (`publishable_printer_keys`). */
  allowlist: string[];
  /** Structural keys the dialog never offers (`publish_structural_keys`). */
  denylist: string[];
  /** Project-level mixed-filament keys (`publish_mixed_keys`). */
  mixed_keys: string[];
  /** `full_keys_for_slot`: `Preset::filament_options()` minus the denylist plus `filament_colour`. */
  full_keys: string[];
  /** `print_options_with_variant`: process keys the dialog splits per extruder. */
  print_options_with_variant: string[];
}

/** The Publish dialog's gradient preview (`PublishSettingsDialog.cpp:630-641`). */
export interface GradientPreview {
  anchors: [number, number][];
  samples: number[];
}
