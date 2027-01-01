/**
 * PrintHostSendDialog's upload to the signed-in Pandar Hub (Plater::send_gcode, Plater.cpp:21228-21248).
 * A Bambu printer receives the plate's print-job `.gcode.3mf`; a Moonraker printer accepts only
 * `.gcode` (Hub `artifact_requires_gcode`).
 */
import { gcodeFileName } from "./actions";
import { type HubPrinter, tenantRequest } from "./cloud";
import { sliceReadyForPrint } from "./sliceCheck";
import { previewOnly } from "./previewOnly";
import { projectBytes } from "./saveProject";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** Calibration mode (Pandar `PrintCalibrationMode`): 0 off, 1 on, 2 auto. */
export type CalibrationMode = 0 | 1 | 2;

export interface PrintOptions {
  useAms: boolean;
  bedLeveling: CalibrationMode;
  flowCali: CalibrationMode;
  offsetCali: CalibrationMode;
  timelapse: boolean;
}

/** Why the current plate cannot be sent to `printer`, if it cannot. */
export function sendBlocker(printer: HubPrinter): string | undefined {
  if (previewOnly(useApp.getState())) return "Unavailable in preview mode.";
  const { slice, scene } = useApp.getState();
  if (slice.status !== "done") return "Slice the plate first.";
  if (!sliceReadyForPrint(slice.gcodeCheckResult))
    return "The generated G-code cannot be printed. Export the G-code file instead.";
  if (printer.printer_family === "bambu_lab" && scene!.plates.length > 1)
    return "Sending a multi-plate project to a Bambu printer is not supported yet.";
  return undefined;
}

/** Uploads the current plate to `printer` as a Hub print job. */
export async function sendPlate(printer: HubPrinter, options: PrintOptions) {
  if (previewOnly(useApp.getState())) throw new Error("Unavailable in preview mode.");
  const { slice, scene, currentPlate } = useApp.getState();
  if (slice.status !== "done") throw new Error("Slice the plate first.");
  if (!sliceReadyForPrint(slice.gcodeCheckResult))
    throw new Error("The generated G-code cannot be printed. Export the G-code file instead.");
  let file: Blob;
  let filename: string;
  let plateId: number;
  if (printer.printer_family === "moonraker") {
    file = new Blob([slice.gcode], { type: "text/x-gcode" });
    filename = gcodeFileName();
    plateId = scene!.plates[currentPlate]!.id;
  } else {
    const project = await projectBytes();
    if (!project) throw new Error("The project changed while it was being sent.");
    const archive = await slicer.exportPlateSlicedFile(project.bytes, `${project.stem}.3mf`, slice.gcode);
    file = new Blob([archive as Uint8Array<ArrayBuffer>], { type: "application/octet-stream" });
    filename = `${project.stem}.gcode.3mf`;
    plateId = 1;
  }
  const form = new FormData();
  form.set("file", file, filename);
  form.set("filename", filename);
  form.set("plate_id", String(plateId));
  form.set("use_ams", String(options.useAms));
  form.set("bed_leveling", String(options.bedLeveling !== 0));
  form.set("auto_bed_leveling", String(options.bedLeveling));
  form.set("flow_cali", String(options.flowCali !== 0));
  form.set("auto_flow_cali", String(options.flowCali));
  form.set("auto_offset_cali", String(options.offsetCali));
  form.set("timelapse", String(options.timelapse));
  await tenantRequest(`/printers/${encodeURIComponent(printer.id)}/jobs`, { method: "POST", body: form });
}
