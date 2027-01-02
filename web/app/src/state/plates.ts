import type {
  CoordinateType,
  InstanceKey,
  PlaterLayout,
  PlaterSession,
  ScaleEdit,
  Scene,
  SceneObject,
  SelectionMode,
  SelectionTransformOperation,
} from "@ares-slicer/wasm";
import type { InstanceRef } from "../viewport/instanceDrag";
import { setSliceResult } from "./actions";
import { invalidatedSlices, useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import { mergeWipeTowerNotices } from "./platesNotices";

/** `PartPlateList::MAX_PLATES_COUNT` (PartPlate.hpp:36, 682): "Add plate" stops there (Plater.cpp:11413-11416). */
export const MAX_PLATES = 36;

/**
 * `PartPlateList::select_plate` (PartPlate.cpp:4761): the plate becomes current and the preview
 * shows its latest slice (`update_slicing_context_to_current_plate`, Plater.cpp:18185-18189).
 */
export async function selectPlate(index: number) {
  const { plater, plateSlices, slice } = useApp.getState();
  if (!plater || slice.status === "slicing") return;
  const sliced = plateSlices[index];
  // Send the worker switch before any preview request and publish the plate at once,
  // so a menu action opened by the same click targets the new current plate.
  const selecting = plater.selectPlate(index);
  useApp.setState({ currentPlate: index });
  if (sliced?.toolpaths) await plater.preview(index + 1);
  if (useApp.getState().plater !== plater) return;
  useApp.setState({ currentPlate: index, allPlatesStats: false });
  // The worker runs requests in order, so an arrange after this reads the new current plate.
  const layout = await selecting;
  if (useApp.getState().plater !== plater) return;
  applySelectedLayout(layout, index);
  if (sliced) setSliceResult(sliced, sliced.elapsedMs);
  else useApp.setState({ slice: useApp.getState().plateErrors[index] ?? { status: "idle" } });
}

/**
 * The scene with an edit's instance matrices and plates, its objects in the layout's model order
 * (an arrange sorts them) looked up in `objects`; every slice result is stale.
 */
export function applyLayout(
  layout: PlaterLayout,
  currentPlate: number,
  objects: readonly SceneObject[] = useApp.getState().scene!.objects,
  refreshed?: Scene,
) {
  applyLayoutState(layout, currentPlate, objects, refreshed, true);
}

/** Plate selection keeps the other plates' cached slices. */
function applySelectedLayout(layout: PlaterLayout, currentPlate: number) {
  applyLayoutState(layout, currentPlate, useApp.getState().scene!.objects, undefined, false);
}

/** Applies a layout that leaves every plate's slice result as it was. */
export function applyLayoutKeepingSlices(layout: PlaterLayout, currentPlate: number) {
  applyLayoutState(layout, currentPlate, useApp.getState().scene!.objects, undefined, false);
}

/** Drops one plate's cached slice and error, and resets the slice status when it is the current plate. */
export function dropPlateSlice(plate: number) {
  useApp.setState(({ plateSlices, plateErrors, slice, currentPlate: current }) => {
    const { [plate]: _dropped, ...kept } = plateSlices;
    const { [plate]: _droppedError, ...errors } = plateErrors;
    const idle = current === plate && slice.status !== "slicing";
    return {
      plateSlices: kept,
      plateErrors: errors,
      ...(idle ? { slice: { status: "idle" as const } } : {}),
    };
  });
}

/** Another object order: only the moved object's plate loses its result (`GUI_ObjectList.cpp:2147`, `PartPlate.cpp:6490-6504`). */
export function applyReorderedLayout(layout: PlaterLayout, currentPlate: number, refreshed: Scene, plate: number) {
  applyLayoutState(layout, currentPlate, refreshed.objects, refreshed, false);
  dropPlateSlice(plate);
}

function applyLayoutState(
  layout: PlaterLayout,
  currentPlate: number,
  objects: readonly SceneObject[],
  refreshed: Scene | undefined,
  invalidate: boolean,
) {
  useApp.setState(({ scene, slice, wipeTowerNotices }) => ({
    scene: {
      ...(refreshed ?? scene!),
      format: scene?.format ?? refreshed?.format ?? "3mf",
      settings: scene?.settings ?? null,
      objects: layout.objects.map(
        ({
          id,
          instances,
          filament,
          enableSupport,
          usedFilaments,
          painted,
          options,
          layerConfigRanges,
          hasVariableLayer,
          layerHeightAllowed,
          volumes,
        }) => {
          const object = objects.find((candidate) => candidate.id === id)!;
          return {
            ...object,
            instances,
            filament,
            enableSupport,
            usedFilaments,
            painted,
            options,
            layerConfigRanges: layerConfigRanges ?? [],
            hasVariableLayer: hasVariableLayer ?? object.hasVariableLayer,
            layerHeightAllowed: layerHeightAllowed ?? object.layerHeightAllowed,
            volumes: object.volumes.map((volume, index) => ({ ...volume, ...volumes[index] })),
          };
        },
      ),
      plates: layout.plates,
      wipeTower: layout.wipeTower,
      printVolume: layout.printVolume,
      supportNormalZ: layout.supportNormalZ,
      filamentSlots: layout.filamentSlots,
      filamentSettings: layout.filamentSettings,
      plateRuleValues: layout.plateRuleValues ?? scene!.plateRuleValues,
    },
    currentPlate,
    ...(layout.spiralVaseNotices?.length ? { spiralVasePrompt: layout.spiralVaseNotices } : {}),
    ...(layout.wipeTowerNotices?.length
      ? { wipeTowerNotices: mergeWipeTowerNotices(wipeTowerNotices, layout.wipeTowerNotices) }
      : {}),
    ...(invalidate ? invalidatedSlices(slice) : {}),
  }));
}

async function runPlaterEdit(
  run: (plater: PlaterSession) => Promise<PlaterLayout | null>,
  options?: {
    snapshot?: string;
    nextPlate?: (layout: PlaterLayout, currentPlate: number) => number;
    beforeApply?: (layout: PlaterLayout) => void;
  },
) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot(options?.snapshot);
  try {
    const layout = await run(plater);
    if (useApp.getState().plater !== plater) return;
    if (!layout) {
      await discardSnapshot();
      return;
    }
    options?.beforeApply?.(layout);
    applyLayout(layout, options?.nextPlate ? options.nextPlate(layout, currentPlate) : currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

async function runSnapshottedEdit(run: (plater: PlaterSession) => Promise<PlaterLayout>) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  try {
    const layout = await run(plater);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** "Add plate" (Plater::priv::on_action_add_plate, Plater.cpp:10123-10136): appends a plate and selects it. */
export async function addPlate() {
  await runPlaterEdit(
    async (plater) => {
      const added = await plater.addPlate();
      return plater.selectPlate(added.plates.length - 1);
    },
    { nextPlate: (layout) => layout.plates.length - 1 },
  );
}

/**
 * Edit menu "Duplicate Current Plate" (`Plater::duplicate_plate`, `Plater.cpp:23698-23709`,
 * `PartPlate.cpp:6712-6737`): a new plate copies every object on the current plate shifted by
 * the plate-to-plate offset. The current plate stays.
 */
export async function duplicatePlate() {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  const layout = await plater.duplicatePlate();
  if (useApp.getState().plater !== plater) return;
  const refreshed = await plater.scene();
  if (useApp.getState().plater !== plater) return;
  applyLayout(layout, currentPlate, refreshed.objects, refreshed);
}

/**
 * "Delete plate" (Plater::delete_plate, Plater.cpp:18149-18171): later plates move up; a
 * current plate at or after the deleted one moves up with them (PartPlate.cpp:4619-4625).
 */
export async function deletePlate(index: number) {
  await runPlaterEdit((plater) => plater.deletePlate(index), {
    nextPlate: (_, currentPlate) => (currentPlate >= index && currentPlate > 0 ? currentPlate - 1 : currentPlate),
  });
}

/**
 * "Move plate to the front" (`Plater::select_plate_by_hover_id` action 7,
 * `Plater.cpp:23608-23620`; `PartPlateList::move_plate_to_index(index, 0)`): the moved plate's
 * slice and error move with it and plate 0 becomes current.
 */
export async function movePlate(index: number) {
  const { plater } = useApp.getState();
  if (!plater || index <= 0) return;
  takeSnapshot("Move plate to front");
  try {
    const layout = await plater.movePlate(index);
    if (useApp.getState().plater !== plater) return;
    if (!layout) {
      await discardSnapshot();
      return;
    }
    const remap = <T>(record: Record<number, T>) => {
      const next: Record<number, T> = {};
      for (const [key, value] of Object.entries(record)) {
        const old = Number(key);
        next[old === index ? 0 : old < index ? old + 1 : old] = value;
      }
      return next;
    };
    const { plateSlices, plateErrors } = useApp.getState();
    const slices = remap(plateSlices);
    const errors = remap(plateErrors);
    applyLayoutKeepingSlices(layout, 0);
    const moved = slices[0];
    useApp.setState({
      plateSlices: slices,
      plateErrors: errors,
      slice: moved ?? errors[0] ?? { status: "idle" },
      allPlatesStats: false,
    });
    if (moved?.toolpaths && useApp.getState().plater === plater) await plater.preview(1);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** The next mode in the ordered choices after the stored one; an unknown stored mode starts at Primary (Plater.cpp:23649-23663). */
export function nextPlateImexMode(choices: readonly string[], stored: string): string | null {
  if (!choices.length) return null;
  const index = choices.indexOf(stored);
  return choices[index < 0 ? 0 : (index + 1) % choices.length];
}

/**
 * `IMEXModesCtrl::on_mode_removed` (`Tab.cpp:6264-6301`): resets every plate whose stored mode is
 * one of the removed names to Primary, all under one `reset imex mode` snapshot (`PartPlate::reset_imex_mode`).
 */
export async function resetPlatesUsingImexModes(modes: readonly string[]) {
  const { plater, plateImex, currentPlate } = useApp.getState();
  if (!plater || modes.length === 0) return;
  const affected = (plateImex?.plates ?? [])
    .map((plate, index) => ({ index, stored: plate.stored }))
    .filter(({ stored }) => stored !== "" && stored !== "primary" && modes.includes(stored));
  if (affected.length === 0) return;
  takeSnapshot("reset imex mode");
  try {
    let layout: PlaterLayout | null = null;
    for (const { index } of affected) {
      if (useApp.getState().plater !== plater) {
        await discardSnapshot();
        return;
      }
      layout = await plater.setPlateImexMode(index, "primary");
    }
    if (layout && useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** Sets one plate's stored IDEX/IQEX mode; one snapshot per actual change, named like `Plater::select_plate_by_hover_id`. */
export async function setPlateImexMode(plate: number, mode: string) {
  const state = useApp.getState();
  if (!state.plater) return;
  const stored = state.plateImex?.plates[plate]?.stored ?? "primary";
  const next = mode === "" || mode === "primary" ? "primary" : mode;
  if (stored === next) return;
  await runPlaterEdit((plater) => plater.setPlateImexMode(plate, mode), { snapshot: "set imex mode" });
}

/** Sets one head's filament: one snapshot per actual change, named like `Plater::on_imex_ghost_click`'s commit. */
export async function setPlateImexHeadFilament(plate: number, head: number, slot: number) {
  const state = useApp.getState();
  if (!state.plater) return;
  const current = state.plateImex?.plates[plate]?.headFilamentMap ?? {};
  const selected = current[head] ?? state.plateImex?.headFilaments[head]?.[0];
  if (selected === slot) return;
  const map: Record<string, number> = { ...current, [head]: slot };
  await runPlaterEdit((plater) => plater.setPlateImexHeadFilamentMap(plate, map), {
    snapshot: "edit imex head filament",
  });
}

/** The plate's lock icon (Plater.cpp:23414-23419): toggles the plate's lock. */
export async function lockPlate(index: number, locked: boolean) {
  await runPlaterEdit((plater) => plater.lockPlate(index, locked));
}

type Vec3 = [number, number, number];

/** One `transformSelection` call for a whole selection (Selection::translate/rotate/scale_and_translate). */
export async function transformSelection(
  mode: SelectionMode,
  keys: readonly number[],
  operation: SelectionTransformOperation,
) {
  await runSnapshottedEdit((plater) => plater.transformSelection(mode, keys, operation));
}

/** A Group operations field edit: one snapshot and one `transformSelection` call (`GizmoObjectManipulation.cpp:317-470`). */
export async function editSelectionTransform(
  mode: SelectionMode,
  keys: readonly number[],
  operation: SelectionTransformOperation,
  snapshot: string,
) {
  await runPlaterEdit((plater) => plater.transformSelection(mode, keys, operation), { snapshot });
}

/** A canvas drag or move gizmo drag's total (Selection::translate, then GLCanvas3D::do_move). */
export async function moveInstance(target: InstanceRef, displacement: Vec3, coordinates: CoordinateType = "world") {
  await runSnapshottedEdit((plater) => plater.translate(target.object, target.instance, displacement, coordinates));
}

/** The instance's bounding sphere: the rotate gizmo's rings and the pivot of its drags (`Selection::get_bounding_sphere`). */
export function boundingSphere(target: InstanceRef) {
  return useApp.getState().plater!.boundingSphere(target.object, target.instance);
}

/** A rotate gizmo drag's total or a relative rotation, about world axes in radians (Selection::rotate, then GLCanvas3D::do_rotate). */
export async function rotateInstance(target: InstanceRef, radians: Vec3) {
  await runSnapshottedEdit((plater) => plater.rotate(target.object, target.instance, radians));
}

/** One undo snapshot for a keyboard selection move (`GLCanvas3D::apply_selection_move`). */
export async function translateInstances(
  keys: readonly InstanceKey[],
  displacement: Vec3,
  coordinates: CoordinateType = "world",
) {
  if (!keys.length) return;
  await runPlaterEdit(
    async (plater) => {
      let layout: PlaterLayout | null = null;
      for (const [object, instance] of keys)
        layout = await plater.translate(object, instance, displacement, coordinates);
      return layout;
    },
    { snapshot: "Tool move" },
  );
}

/** One undo snapshot for a keyboard selection rotation (`GLCanvas3D::apply_selection_rotate`). */
export async function rotateInstances(keys: readonly InstanceKey[], radians: Vec3) {
  if (!keys.length) return;
  await runPlaterEdit(
    async (plater) => {
      let layout: PlaterLayout | null = null;
      for (const [object, instance] of keys) layout = await plater.rotate(object, instance, radians);
      return layout;
    },
    { snapshot: "Tool Rotate" },
  );
}

/** A selected grouped face rotates down and the one instance is placed on the bed. */
export async function layOnFaceInstance(target: InstanceRef, normal: Vec3) {
  await runPlaterEdit((plater) => plater.layOnFace(target.object, target.instance, normal));
}

/** Auto-orients all objects, the selected object, or the current plate (`OrientJob`). */
export async function autoOrient(currentPlateOnly = false) {
  const state = useApp.getState();
  const { plater, scene, selectedObject, currentPlate, slice, loadingFile, arranging, orienting } = state;
  if (!plater || !scene?.objects.length || slice.status === "slicing" || loadingFile || arranging || orienting) return;
  const object = currentPlateOnly
    ? null
    : selectedObject === null
      ? null
      : scene.objects.findIndex(({ id }) => id === selectedObject);
  if (!currentPlateOnly && object === -1) return;
  takeSnapshot("Orient");
  useApp.setState({ orienting: true, orientError: undefined, plateInfoNotice: undefined });
  try {
    const layout = await plater.autoOrient(object, currentPlateOnly ? currentPlate : null);
    if (useApp.getState().plater === plater) {
      applyLayout(layout, currentPlate);
      useApp.setState({ plateInfoNotice: layout.plateInfoNotices?.at(-1) });
    }
  } catch (error) {
    if (useApp.getState().plater === plater) {
      await discardSnapshot();
      useApp.setState({ orientError: (error as Error).message });
    }
  } finally {
    useApp.setState({ orienting: false });
  }
}

/** A scale gizmo drag's total, relative world factors (Selection::scale_and_translate, then GLCanvas3D::do_scale). */
export async function scaleInstance(target: InstanceRef, factor: Vec3, coordinates: CoordinateType = "world") {
  await runSnapshottedEdit((plater) => plater.scale(target.object, target.instance, factor, coordinates));
}

/** A Position field edit in the chosen coordinates (GizmoObjectManipulation::change_position_value). */
export async function setInstancePosition(
  target: InstanceRef,
  axis: 0 | 1 | 2,
  value: number,
  coordinates: CoordinateType = "world",
) {
  await runPlaterEdit((plater) => plater.setPosition(target.object, target.instance, axis, value, coordinates));
}

/** "Add instance" / "Remove instance" (Plater::increase_instances / decrease_instances, Plater.cpp:19289-19364). */
export async function changeInstances(object: number, more: boolean) {
  await runPlaterEdit((plater) => (more ? plater.increaseInstances(object) : plater.decreaseInstances(object)));
}

/** "Delete" of one instance (Plater::remove_selected → ObjectList::del_subobject_from_object, GUI_ObjectList.cpp:2998-3073); the selection clears. */
export async function deleteInstance(object: number, instance: number) {
  await runPlaterEdit((plater) => plater.deleteInstance(object, instance), {
    beforeApply: () => useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] }),
  });
}

/** The object menu's "Delete" (Plater::priv::delete_object_from_model, Plater.cpp:10750-10791); the selection clears. */
export async function deleteObject(object: number) {
  await runPlaterEdit((plater) => plater.deleteObject(object), {
    beforeApply: () => useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] }),
  });
}

/** The object menu's "Center" (Plater::center_selection). */
export async function centerObject(object: number) {
  await runPlaterEdit((plater) => plater.centerObject(object));
}

/** The multi-selection menu's "Center" (Plater::center_selection): one shared displacement over the selected objects. */
export async function centerObjects(objects: readonly number[]) {
  await runPlaterEdit((plater) => plater.centerObjects(objects));
}

/** The multi-selection menu's "Align/Distribute" align items (`append_menu_item_align_distribute`): every selected instance shifts along the type's axis to the selection extremum (or, for the center types, the selection bbox center) of the align type. The Move gizmo panel's plate mode passes "plate": every selected instance shifts by the one shared displacement to the holding plate's box (`align_parent`, `GLGizmoAlignment.cpp:664-691`). */
async function alignObjects(
  alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
  objects: readonly number[],
  parent: "selection" | "plate" = "selection",
) {
  await runPlaterEdit((plater) => plater.align(alignType, objects, parent));
}

/** The menu's "Align left" (-X): the smallest left over the selection. */
export async function alignLeft(objects: readonly number[]) {
  await alignObjects("left", objects);
}

/** The menu's "Align left-right center" (X): every instance's bbox center moves to the selection bbox center on X. */
export async function alignCenterX(objects: readonly number[]) {
  await alignObjects("centerX", objects);
}

/** The menu's "Align right" (+X): the largest right over the selection. */
export async function alignRight(objects: readonly number[]) {
  await alignObjects("right", objects);
}

/** The menu's "Align front" (-Y): the smallest front over the selection. */
export async function alignFront(objects: readonly number[]) {
  await alignObjects("front", objects);
}

/** The menu's "Align front-back center" (Y): every instance's bbox center moves to the selection bbox center on Y. */
export async function alignCenterY(objects: readonly number[]) {
  await alignObjects("centerY", objects);
}

/** The menu's "Align back" (+Y): the largest back over the selection. */
export async function alignBack(objects: readonly number[]) {
  await alignObjects("back", objects);
}

/** The menu's "Align bottom" (-Z): the smallest bottom over the selection. */
export async function alignBottom(objects: readonly number[]) {
  await alignObjects("bottom", objects);
}

/** The menu's "Align top-bottom center" (Z): every instance's bbox center moves to the selection bbox center on Z. */
export async function alignCenterZ(objects: readonly number[]) {
  await alignObjects("centerZ", objects);
}

/** The menu's "Align top" (+Z): the largest top over the selection. */
export async function alignTop(objects: readonly number[]) {
  await alignObjects("top", objects);
}

/** The multi-selection menu's "Align/Distribute" distribute items (`append_menu_item_align_distribute`): the interior selected instances shift to equally spaced bbox centers on the type's axis; the endpoints never move. */
async function distributeObjects(distributeType: "x" | "y" | "z", objects: readonly number[]) {
  await runPlaterEdit((plater) => plater.distribute(distributeType, objects));
}

/** The menu's "Distribute left-right" (X): equally spaced bbox centers on X, endpoints fixed. */
export async function distributeX(objects: readonly number[]) {
  await distributeObjects("x", objects);
}

/** The menu's "Distribute front-back" (Y): equally spaced bbox centers on Y, endpoints fixed. */
export async function distributeY(objects: readonly number[]) {
  await distributeObjects("y", objects);
}

/** The menu's "Distribute top-bottom" (Z): equally spaced bbox centers on Z, endpoints fixed. */
export async function distributeZ(objects: readonly number[]) {
  await distributeObjects("z", objects);
}

/** The object/instance/multi-selection menu's "Drop" over selected instances. */
export async function dropObjects(selection: readonly InstanceKey[]) {
  await runPlaterEdit((plater) => plater.dropObjects(selection), { snapshot: "Move object" });
}

/** The Edit menu's "Delete All" (Plater::priv::delete_all_objects_from_model, Plater.cpp:10793-10822); the selection clears. */
/** The plate menu's "Delete All" (Selection::remove_curr_plate, Selection.cpp:507-525) on plate `index`, made current first; the selection clears. */
export async function deletePlateObjects(index: number) {
  const initial = useApp.getState().plater;
  if (!initial) return;
  await selectPlate(index);
  if (useApp.getState().plater !== initial) return;
  await runPlaterEdit((plater) => plater.deletePlateObjects(), {
    beforeApply: () => useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] }),
  });
}

export async function deleteAllObjects() {
  await runPlaterEdit((plater) => plater.deleteAllObjects(), {
    beforeApply: () => useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] }),
  });
}

/** "Set number of instances" (Plater::set_number_of_copies, Plater.cpp:19386-19406); 0 can remove the object. */
export async function setNumberOfCopies(object: number, num: number) {
  await runPlaterEdit((plater) => plater.setNumberOfCopies(object, num), {
    beforeApply: (layout) => {
      if (!layout.objects.some(({ id }) => id === useApp.getState().selectedObject))
        useApp.setState({ selectedObject: null });
    },
  });
}

/** The object menu's "Mirror" along an axis (Plater::mirror). */
export async function mirrorInstance(target: InstanceRef, axis: 0 | 1 | 2) {
  await runPlaterEdit((plater) => plater.mirror(target.object, target.instance, axis));
}

/** The object menu's "Scale to build volume" (Plater::scale_selection_to_fit_print_volume). */
export async function scaleToFit(target: InstanceRef) {
  await runPlaterEdit((plater) => plater.scaleToFit(target.object, target.instance));
}

/** A Scale field edit in percent (GizmoObjectManipulation::change_scale_value). */
export async function setInstanceScale(target: InstanceRef, edit: ScaleEdit, coordinates: CoordinateType = "world") {
  await runPlaterEdit((plater) => plater.setScale(target.object, target.instance, edit, coordinates));
}

/** A Size field edit in millimetres (GizmoObjectManipulation::change_size_value). */
export async function setInstanceSize(target: InstanceRef, edit: ScaleEdit, coordinates: CoordinateType = "world") {
  await runPlaterEdit((plater) => plater.setSize(target.object, target.instance, edit, coordinates));
}

/** `reset_scale_value` (GizmoObjectManipulation.cpp:609-616): one snapshot, then the three Scale axes set to 100. */
export async function resetInstanceScale(target: InstanceRef, uniform: boolean, coordinates: CoordinateType = "world") {
  await runPlaterEdit(
    async (plater) => {
      let layout: PlaterLayout | null = null;
      for (const axis of [0, 1, 2] as const)
        layout = await plater.setScale(target.object, target.instance, { axis, value: 100, uniform }, coordinates);
      return layout;
    },
    { snapshot: "Reset scale" },
  );
}

/** An absolute rotation field edit in degrees (GizmoObjectManipulation::change_absolute_rotation_value). */
export async function setInstanceRotation(target: InstanceRef, axis: 0 | 1 | 2, degrees: number) {
  await runPlaterEdit((plater) => plater.setAbsoluteRotation(target.object, target.instance, axis, degrees));
}
