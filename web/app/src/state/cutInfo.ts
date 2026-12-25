/**
 * The answers for a part of a cut object (`ObjectList::del_from_cut_object`,
 * GUI_ObjectList.cpp:2969-2996).
 */
import type { PlaterLayout, PlaterSession } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { serialize } from "./clipboard";
import { useApp } from "./store";
import { takeSnapshot } from "./undoRedo";

function edit(id: number, snapshot: string, run: (plater: PlaterSession, object: number) => Promise<PlaterLayout>) {
  return serialize(async () => {
    const { plater, scene, slice, currentPlate } = useApp.getState();
    const object = scene?.objects.findIndex((item) => item.id === id) ?? -1;
    if (!plater || object < 0 || slice.status === "slicing") return;
    takeSnapshot(snapshot);
    const layout = await run(plater, object);
    const refreshed = await plater.scene();
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    // The pins of a cut are objects of their own, which go with the other connectors.
    const kept = (target: number | null) => refreshed.objects.some((item) => item.id === target);
    useApp.setState(({ selectedObject, selectedInstance, filamentSelection }) => ({
      selectedObject: kept(selectedObject) ? selectedObject : null,
      selectedInstance: kept(selectedObject) ? selectedInstance : null,
      filamentSelection: filamentSelection.filter((target) => kept(target.object)),
    }));
  });
}

/** `ObjectList::invalidate_cut_info_for_object` (GUI_ObjectList.cpp:3690-3708), by object id. */
export const invalidateCutInfo = (id: number) =>
  edit(id, "Invalidate cut info", (plater, object) => plater.invalidateCutInfo(object));

/** `ObjectList::delete_all_connectors_for_object` (GUI_ObjectList.cpp:3720-3754), by object id. */
export const deleteAllConnectors = (id: number) =>
  edit(id, "Delete all connectors", (plater, object) => plater.deleteAllConnectors(object));
