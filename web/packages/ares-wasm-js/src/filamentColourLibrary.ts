/** Official filament colour table (`EncodedFilament.cpp`, OrcaSlicer 2.5.5). */
export type FilamentColorType = "single" | "multi" | "gradient";

export interface FilamentColourEntry {
  /** Displayed `fila_color_code`, for example `"10300"`. */
  code: string;
  filamentType: string;
  colorType: FilamentColorType;
  /** Lower-case `#rrggbbaa`, in the original FilamentColor set order (HSV, alpha). */
  colors: string[];
  /** Localized names keyed by the file's language code (`en`, `zh`, `de`, ...). */
  names: Record<string, string>;
}

export interface FilamentColourLibrary {
  /** Sorted colour entries for each `fila_id` in the colour-code JSON. */
  ids: Record<string, FilamentColourEntry[]>;
  /** Orca filament id (`OF...`) to Bambu id (`GF...`) translation. */
  translate: Record<string, string>;
  /** Filament id used when the selected preset cannot be resolved (`GFA00`). */
  fallback: string;
}
