import type { PartVolumeType, PlaterLayout, PrimitiveShape } from "@ares-slicer/wasm";
import { storedConfig, saveConfig } from "./persistence";
import { applyRefreshed } from "./platerOps";
import { applySavedPrimitiveSize, askPrimitiveSize, formatSavedSize, PRIMITIVE_SHAPES } from "./primitiveSize";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export { PRIMITIVE_SHAPES };

/** The Add ... volume submenus in `ADD_VOLUME_MENU_ITEMS` order (`GUI_Factories.cpp:372-386`). */
export const ADD_VOLUME_TYPES: readonly { label: string; type: PartVolumeType }[] = [
  { label: "Add Part", type: "ModelPart" },
  { label: "Add Negative Part", type: "NegativeVolume" },
  { label: "Add Modifier", type: "ParameterModifier" },
  { label: "Add Support Blocker", type: "SupportBlocker" },
  { label: "Add Support Enforcer", type: "SupportEnforcer" },
  { label: "Add Precise Seam", type: "PreciseSeam" },
];

/** The part menu's Change Type entries (`GUI_Factories.cpp:918-929`). */
export const CHANGE_TYPES: readonly { label: string; type: PartVolumeType }[] = [
  { label: "Part", type: "ModelPart" },
  { label: "Negative Part", type: "NegativeVolume" },
  { label: "Modifier", type: "ParameterModifier" },
  { label: "Support Blocker", type: "SupportBlocker" },
  { label: "Support Enforcer", type: "SupportEnforcer" },
  { label: "Precise Seam", type: "PreciseSeam" },
];

/** The part menu's Precise Seam Type entries (`GUI_Factories.cpp:1526-1533`). */
export const PRECISE_SEAM_TYPES: readonly {
  label: string;
  type: PartVolumeType;
  wire: string;
}[] = [
  { label: "Seam Center", type: "PreciseSeamCenter", wire: "precise_seam_center" },
  { label: "Seam Left", type: "PreciseSeamLeft", wire: "precise_seam_left" },
  { label: "Seam Right", type: "PreciseSeamRight", wire: "precise_seam_right" },
  { label: "Seam Enforced", type: "PreciseSeamEnforced", wire: "precise_seam_enforced" },
  { label: "Seam Blocked", type: "PreciseSeamBlocked", wire: "precise_seam_blocked" },
  { label: "Seam Neutral", type: "PreciseSeamNeutral", wire: "precise_seam_neutral" },
];

/** `ObjectList::load_generic_subobject` (`GUI_ObjectList.cpp:2645-2753`). */
export async function addPart(objectId: number, instance: number, shape: PrimitiveShape, volumeType: PartVolumeType) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return;
  let fields;
  try {
    fields = await plater.primitiveSizeFields(shape);
  } catch (error) {
    useApp.setState({ partMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  if (useApp.getState().plater !== plater) return;
  const offered = applySavedPrimitiveSize(fields, storedConfig.primitiveSize?.[shape]);
  let values = offered.map((field) => field.value);
  if (storedConfig.enablePrimitiveSizeDialog !== false) {
    const result = await askPrimitiveSize(shape, offered);
    if (!result || useApp.getState().plater !== plater) return;
    values = result.values;
    if (result.dontShowAgain) saveConfig({ enablePrimitiveSizeDialog: false });
    if (result.saveDefault)
      saveConfig({ primitiveSize: { ...(storedConfig.primitiveSize ?? {}), [shape]: formatSavedSize(values) } });
  }
  try {
    await plater.checkPrimitiveSize(shape, values);
  } catch (error) {
    if (useApp.getState().plater === plater)
      useApp.setState({ partMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  const previous = new Set(scene.objects[object].volumes.map(({ id }) => id));
  takeSnapshot("Add primitive");
  try {
    const layout = await plater.addPart(object, instance, shape, values, volumeType);
    if (useApp.getState().plater !== plater) return;
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    const updated = refreshed.objects.find(({ id }) => id === objectId);
    const created = updated?.volumes.find(({ id }) => !previous.has(id));
    if (!updated || !created) {
      await discardSnapshot();
      return;
    }
    useApp.setState({
      selectedObject: objectId,
      selectedInstance: null,
      filamentSelection: [{ object: objectId, volume: created.id }],
    });
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ partMessage: error instanceof Error ? error.message : String(error) });
  }
}

/** `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6193`) over the selected volumes. */
export async function setPartType(targets: readonly { object: number; volume?: number }[], target: PartVolumeType) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const selection: [number, number][] = [];
  for (const item of targets) {
    if (item.volume === undefined) continue;
    const object = scene.objects.findIndex(({ id }) => id === item.object);
    if (object < 0) continue;
    const volume = scene.objects[object].volumes.findIndex(({ id }) => id === item.volume);
    if (volume >= 0 && !selection.some(([o, v]) => o === object && v === volume)) selection.push([object, volume]);
  }
  if (!selection.length) return;
  try {
    if (!(await plater.checkPartType(selection, target))) return;
  } catch (error) {
    if (useApp.getState().plater === plater)
      useApp.setState({ partMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  if (useApp.getState().plater !== plater) return;
  takeSnapshot("Change part type");
  let result: { changed: boolean; layout: import("@ares-slicer/wasm").PlaterLayout };
  try {
    result = await plater.setPartType(selection, target);
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ partMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  if (useApp.getState().plater !== plater) return;
  if (!result.changed) {
    await discardSnapshot();
    return;
  }
  await applyRefreshed(plater, result.layout, currentPlate);
}

/** Object menu "Load..." for a part (`ObjectList::load_subobject` / `load_modifier`). */
export async function addPartFiles(
  objectId: number,
  instance: number,
  volumeType: PartVolumeType,
  files: readonly File[],
) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return;
  const previous = new Set(scene.objects[object].volumes.map(({ id }) => id));
  takeSnapshot(volumeType === "ModelPart" ? "Load Part" : "Load Modifier");
  let layout: PlaterLayout | undefined;
  try {
    for (const file of files) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      layout = await plater.loadPartFile(object, instance, file.name, bytes, volumeType);
    }
    if (!layout || useApp.getState().plater !== plater) return;
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    const updated = refreshed.objects.find(({ id }) => id === objectId);
    const created = updated?.volumes.filter(({ id }) => !previous.has(id)) ?? [];
    useApp.setState({
      selectedObject: objectId,
      selectedInstance: null,
      filamentSelection: created.map(({ id }) => ({ object: objectId, volume: id })),
    });
  } catch {
    if (!layout) await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ partMessage: "Error! Failed to get the model data in the current file." });
  }
}
