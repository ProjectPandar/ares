import { importFile } from "./actions";
import { backupOwner, setRestarting } from "./autoBackup";
import { restoreRecoveryOwner } from "./restoreBackup";
import { importModelFile } from "./modelImport";
import { saveRecovery, takeRecovery } from "./persistence";
import { selectPrinter } from "./presets";
import { importStepFile } from "./stepImport";
import { useApp } from "./store";

// Upstream asks for an application restart after a HardCrash (BackgroundSlicingProcess.cpp:110-112);
// restarting the engine in place is Ares UI without an upstream counterpart.

/** Reloads the page for a new worker and module, keeping the current file and printer for recoverSession. */
export async function restartEngine() {
  const { file, presetSelection, projectHandle } = useApp.getState();
  setRestarting();
  if (file) await saveRecovery({ file, printer: presetSelection?.printer ?? null, owner: backupOwner, projectHandle });
  location.reload();
}

/**
 * Reopens the file an engine restart kept, from its original bytes. A project selects its own presets
 * when opened, so a printer chosen over them is selected again, and with it the process, filaments and
 * bed type the app config holds for it.
 */
export async function recoverSession() {
  const record = await takeRecovery();
  if (!record) return false;
  const { file, printer, owner, projectHandle } = record;
  if (await restoreRecoveryOwner(owner)) {
    if (projectHandle) useApp.setState({ projectHandle });
    return true;
  }
  if (file.kind === "single") await importFile(new File([file.bytes as Uint8Array<ArrayBuffer>], file.name));
  else if (file.kind === "model")
    await importModelFile(new File([file.bytes as Uint8Array<ArrayBuffer>], file.name), file.decisions);
  else if (file.kind === "step") await importStepFile({ name: file.name, bytes: file.bytes }, file.options);
  else {
    const { recoverModelBatch } = await import("./loadGeometry");
    await recoverModelBatch(
      file.files.map(({ name, bytes }) => new File([bytes as Uint8Array<ArrayBuffer>], name)),
      file.decisions ?? [],
      file.stepOptions,
      file.choices,
    );
  }
  if (printer !== null && useApp.getState().presetSelection?.printer !== printer) await selectPrinter(printer);
  if (projectHandle) useApp.setState({ projectHandle });
  return true;
}
