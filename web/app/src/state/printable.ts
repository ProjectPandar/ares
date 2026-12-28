import type { PlaterLayout, PlaterSession } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

async function runPrintableEdit(run: (plater: PlaterSession) => Promise<PlaterLayout>, snapshot?: string) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot(snapshot);
  try {
    const layout = await run(plater);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** The object menu's "Printable" toggle (`ObjectList::toggle_printable_state`, `GUI_ObjectList.cpp:7172-7227`). */
export async function togglePrintable(target: { object: number; instance?: number }) {
  await runPrintableEdit((plater) => plater.togglePrintable(target.object, target.instance));
}

/** The V shortcut's target (`GLCanvas3D.cpp:4231`): first filament-selection target, else the selected object/instance. */
export async function togglePrintableSelection() {
  const { scene, filamentSelection, selectedObject, selectedInstance } = useApp.getState();
  const first = filamentSelection[0];
  // A volume item first (`toggle_printable_state` returns for non-object/instance items).
  if (first?.volume !== undefined) return;
  const objectId = first?.object ?? selectedObject;
  if (!scene || objectId === null) return;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return;
  const instance = first ? first.instance : (selectedInstance ?? undefined);
  await togglePrintable({ object, instance });
}

/** The multi-selection menu's "Printable" setter (`Selection::set_printable`, `Selection.cpp:606-635`). */
export async function setPrintable(objects: readonly number[], value: boolean) {
  await runPrintableEdit((plater) => plater.setPrintable(objects, value));
}

/** The object menu's "Auto Drop" toggle (`ObjectList::toggle_auto_drop`, `GUI_ObjectList.cpp:7229-7266`): enabling grounds. */
export async function toggleAutoDrop(objects: readonly number[]) {
  await runPrintableEdit((plater) => plater.toggleAutoDrop(objects));
}

/** The multi-selection menu's "Auto Drop" setter (`Selection::set_auto_drop`, `Selection.cpp:658-685`): no grounding. */
export async function setAutoDrop(objects: readonly number[], value: boolean) {
  await runPrintableEdit(
    (plater) => plater.setAutoDrop(objects, value),
    value ? "Set Selection Auto-Drop Enabled" : "Set Selection Auto-Drop Disabled",
  );
}
