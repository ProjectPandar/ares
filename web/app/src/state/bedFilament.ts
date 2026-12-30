import type { BedFilamentMismatch } from "@ares-slicer/wasm";

/** `Preset` display name: explicit alias, else the name before ` @` (`Plater.cpp:23869-23883`). */
export function filamentDisplayName(name: string): string {
  const at = name.indexOf("@");
  return at < 0 ? name : name.slice(0, at).trimEnd();
}

/**
 * `Plater::post_process_string_object_exception` (`Plater.cpp:23855-23900`): the window
 * text built from the core bed/filament parameters, while the CLI keeps the raw message.
 */
export function formatBedFilamentMessage(params: BedFilamentMismatch, filamentName: string): string {
  const name = filamentDisplayName(filamentName);
  if (params.warning) {
    return (
      `Plate ${params.plate}: filament ${params.filament} (${name}) has a bed temperature of 0 on the ` +
      `${params.bed}. Filament presets use 0 for plates that do not suit the filament; if you did not ` +
      "set it on purpose, choose another plate.\n"
    );
  }
  return (
    `Plate ${params.plate}: ${params.bed} is not suggested for use printing filament ${params.filament} ` +
    `(${name}). If you still want to do this print job, please set this filament's bed temperature to a ` +
    "number that is not zero.\n"
  );
}
