import { tenantRequest } from "./cloud";
import { selectPrinterModel } from "./presets";
import { useApp } from "./store";

/** Sidebar::sync_extruder_list's single-head device input. */
export async function syncPrinterNozzle(id: string) {
  const initial = useApp.getState();
  if (!initial.cloud) throw new Error("Sign in to Pandar Cloud before syncing nozzle information.");
  if (initial.slice.status === "slicing")
    throw new Error("Wait for slicing to finish before syncing nozzle information.");
  if (!initial.presetSelection?.printer || !initial.printerPanel?.bbl)
    throw new Error("Select a supported Bambu printer before syncing nozzle information.");
  if (initial.scene?.filamentSlots?.edited)
    throw new Error("Nozzle sync is unavailable after editing the project's filament slots.");

  const printer = (await tenantRequest(`/printers/${encodeURIComponent(id)}`)) as {
    compatibility?: { normalized_model?: string | null; nozzle_layout?: string | null };
    nozzle_temperatures?: Array<{ diameter_mm?: string | null; nozzle_type?: string | null }>;
  };
  const model = printer.compatibility?.normalized_model;
  if (!model || model !== initial.printerPanel.printerModel)
    throw new Error("The Hub printer model does not match the selected printer.");
  if (printer.compatibility?.nozzle_layout !== "single")
    throw new Error("Nozzle sync currently supports single-head Bambu printers only.");
  const nozzles = printer.nozzle_temperatures ?? [];
  if (nozzles.length !== 1) throw new Error("The Hub did not report exactly one nozzle.");
  const rawDiameter = nozzles[0].diameter_mm?.trim();
  const diameter = rawDiameter === undefined ? NaN : Number(rawDiameter);
  if (!rawDiameter || !Number.isFinite(diameter) || diameter <= 0)
    throw new Error("The Hub did not report a usable nozzle diameter.");

  const current = useApp.getState();
  if (
    current.cloud !== initial.cloud ||
    current.file !== initial.file ||
    current.scene !== initial.scene ||
    current.presetSelection !== initial.presetSelection ||
    current.slice.status === "slicing"
  )
    throw new Error("The session or project changed during nozzle sync. Try again.");

  await selectPrinterModel(
    initial.printerPanel.printerModel,
    { name: initial.presetSelection.printer, printer_variant: initial.printerPanel.printerVariant },
    rawDiameter,
  );
  const result = useApp.getState();
  if (result.compatible?.status === "error") throw new Error(result.compatible.error);
  return result.presetSelection?.printer ?? initial.presetSelection.printer;
}
