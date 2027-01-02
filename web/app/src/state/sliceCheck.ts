import type { GCodeCheckResult } from "@ares-slicer/wasm";

/** `extruder_name_list` in `GLCanvas3D.cpp:12364` (in the UI, extruder means nozzle). */
const nozzleName = (extruderId: number) =>
  extruderId === 1 ? "left nozzle" : extruderId === 2 ? "right nozzle" : `Tool ${extruderId}`;

/** `PartPlate::is_slice_result_ready_for_print` (`PartPlate.hpp:669-684`): any gcode check error blocks print/send. */
export function sliceReadyForPrint(check: GCodeCheckResult | undefined): boolean {
  return (
    check !== undefined &&
    !check.toolpathOutside &&
    check.errorCode === 0 &&
    check.filamentPrintableConflict.length === 0
  );
}

export type SliceCheckNoticeKind =
  "extruder-range" | "extruder-height" | "tool-height" | "toolpath-outside" | "bed-filament";

export interface SliceCheckNotice {
  kind: SliceCheckNoticeKind;
  text: string;
  link?: "wiki" | "regroup";
}

/** The native G-code check notices (`GLCanvas3D.cpp:12499-12649`, `12828-12844`). */
export function sliceCheckNotices(check: GCodeCheckResult | undefined, isBblVendor: boolean): SliceCheckNotice[] {
  if (!check) return [];
  const notices: SliceCheckNotice[] = [];
  if (check.errorCode & 1) {
    const lines: string[] = [];
    for (const [extruder, entries] of Object.entries(check.printAreaErrorInfos)) {
      const extruderId = Number(extruder) + 1;
      const filaments = entries.map(([filament]) => filament + 1).join(", ");
      const name = isBblVendor ? nozzleName(extruderId) : `Tool ${extruderId}`;
      lines.push(
        entries.length === 1
          ? `Filament ${filaments} is placed in the ${name}, but the generated G-code path exceeds the printable range of the ${name}.`
          : `Filaments ${filaments} are placed in the ${name}, but the generated G-code path exceeds the printable range of the ${name}.`,
      );
    }
    if (lines.length > 0)
      notices.push({
        kind: "extruder-range",
        text: `Error:\n${lines.join("\n")}`,
        ...(isBblVendor ? { link: "regroup" as const } : {}),
      });
  }
  if (check.errorCode & 2) {
    const lines: string[] = [];
    for (const [extruder, entries] of Object.entries(check.printHeightErrorInfos)) {
      const extruderId = Number(extruder) + 1;
      const filamentIds = [...new Set(entries.map(([filament]) => filament + 1))].sort((a, b) => a - b);
      const filaments = filamentIds.join(", ");
      const name = nozzleName(extruderId);
      lines.push(
        filamentIds.length === 1
          ? `Filament ${filaments} is placed in the ${name}, but the generated G-code path exceeds the printable height of the ${name}.`
          : `Filaments ${filaments} are placed in the ${name}, but the generated G-code path exceeds the printable height of the ${name}.`,
      );
    }
    if (lines.length > 0)
      notices.push({
        kind: "extruder-height",
        text: `Error:\n${lines.join("\n")}\nOpen wiki for more information.`,
      });
  }
  if (check.toolHeightOutside)
    notices.push({ kind: "tool-height", text: "Error:\nA G-code path goes beyond the max print height." });
  if (check.toolpathOutside)
    notices.push({ kind: "toolpath-outside", text: "Error:\nA G-code path goes beyond plate boundaries." });
  if (check.filamentPrintableConflict.length > 0) {
    const ids = check.filamentPrintableConflict.map((id) => `${id + 1} `).join("");
    const label = check.filamentPrintableConflict.length === 1 ? "Filament" : "Filaments";
    notices.push({
      kind: "bed-filament",
      text: `Error:\n${label} ${ids} cannot be printed directly on the surface of this plate.`,
      link: "wiki",
    });
  }
  return notices;
}
