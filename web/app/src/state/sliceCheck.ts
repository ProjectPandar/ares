import type { GCodeCheckResult } from "@ares-slicer/wasm";

/** `extruder_name_list` in `GLCanvas3D.cpp:12364` (in the UI, extruder means nozzle). */
const nozzleName = (extruderId: number) =>
  extruderId === 1 ? "left nozzle" : extruderId === 2 ? "right nozzle" : `Tool ${extruderId}`;

/** The original GLCanvas3D warning texts for the G-code check result (`GLCanvas3D.cpp:12388-12535`). */
export function sliceCheckMessages(check: GCodeCheckResult | undefined, isBblVendor: boolean): string[] {
  if (!check || check.errorCode === 0) return [];
  const messages: string[] = [];
  if (check.errorCode & 1) {
    for (const [extruder, entries] of Object.entries(check.printAreaErrorInfos)) {
      const extruderId = Number(extruder) + 1;
      const filaments = entries.map(([filament]) => filament + 1).join(", ");
      const name = isBblVendor ? nozzleName(extruderId) : `Tool ${extruderId}`;
      messages.push(
        entries.length === 1
          ? `Filament ${filaments} is placed in the ${name}, but the generated G-code path exceeds the printable range of the ${name}.`
          : `Filaments ${filaments} are placed in the ${name}, but the generated G-code path exceeds the printable range of the ${name}.`,
      );
    }
  }
  if (check.errorCode & 2) {
    for (const [extruder, entries] of Object.entries(check.printHeightErrorInfos)) {
      const extruderId = Number(extruder) + 1;
      const filamentIds = [...new Set(entries.map(([filament]) => filament + 1))].sort((a, b) => a - b);
      const filaments = filamentIds.join(", ");
      const name = nozzleName(extruderId);
      messages.push(
        filamentIds.length === 1
          ? `Filament ${filaments} is placed in the ${name}, but the generated G-code path exceeds the printable height of the ${name}.`
          : `Filaments ${filaments} are placed in the ${name}, but the generated G-code path exceeds the printable height of the ${name}.`,
      );
    }
    if (messages.length > 0) messages.push("Open wiki for more information.");
  }
  if (check.errorCode & 4) messages.push("A G-code path goes beyond plate boundaries.");
  if (check.errorCode & 8) messages.push("A G-code path goes beyond the max print height.");
  return messages;
}

/** `PartPlate::is_slice_result_ready_for_print` (`PartPlate.hpp:669-684`): any gcode check error blocks print/send. */
export function sliceReadyForPrint(check: GCodeCheckResult | undefined): boolean {
  return (check?.errorCode ?? 0) === 0;
}
