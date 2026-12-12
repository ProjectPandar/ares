import type { PlaterLayout, ScaleEdit, SceneObject } from "@ares-slicer/wasm";
import type { InstanceRef } from "../viewport/instanceDrag";
import { setSliceResult } from "./actions";
import { invalidatedSlices, useApp } from "./store";
import { takeSnapshot } from "./undoRedo";

/** `PartPlateList::MAX_PLATES_COUNT` (PartPlate.hpp:36, 682): "Add plate" stops there (Plater.cpp:11413-11416). */
export const MAX_PLATES = 36;

/**
 * `PartPlateList::select_plate` (PartPlate.cpp:4761): the plate becomes current and the preview
 * shows its latest slice (`update_slicing_context_to_current_plate`, Plater.cpp:18185-18189).
 */
export async function selectPlate(index: number) {
  const { plater, plateSlices, slice } = useApp.getState();
  if (slice.status === "slicing") return;
  const sliced = plateSlices[index];
  if (sliced?.toolpaths) await plater!.preview(index + 1);
  useApp.setState({ currentPlate: index });
  // The worker runs requests in order, so an arrange after this reads the new current plate.
  await plater!.selectPlate(index);
  if (sliced) setSliceResult(sliced, sliced.elapsedMs);
  else useApp.setState({ slice: { status: "idle" } });
}

/**
 * The scene with an edit's instance matrices and plates, its objects in the layout's model order
 * (an arrange sorts them) looked up in `objects`; every slice result is stale.
 */
export function applyLayout(
  layout: PlaterLayout,
  currentPlate: number,
  objects: readonly SceneObject[] = useApp.getState().scene!.objects,
) {
  useApp.setState(({ scene, slice }) => ({
    scene: {
      ...scene!,
      objects: layout.objects.map(({ id, instances, filament, enableSupport, usedFilaments, mmPainted, volumes }) => {
        const object = objects.find((candidate) => candidate.id === id)!;
        return {
          ...object,
          instances,
          filament,
          enableSupport,
          usedFilaments,
          mmPainted,
          volumes: object.volumes.map((volume, index) => ({ ...volume, ...volumes[index] })),
        };
      }),
      plates: layout.plates,
      wipeTower: layout.wipeTower,
      filamentSlots: layout.filamentSlots,
      filamentSettings: layout.filamentSettings,
    },
    currentPlate,
    ...invalidatedSlices(slice),
  }));
}

/** "Add plate" (Plater::priv::on_action_add_plate, Plater.cpp:10123-10136): appends a plate and selects it. */
export async function addPlate() {
  const { plater } = useApp.getState();
  takeSnapshot();
  const added = await plater!.addPlate();
  const layout = await plater!.selectPlate(added.plates.length - 1);
  applyLayout(layout, layout.plates.length - 1);
}

/**
 * "Delete plate" (Plater::delete_plate, Plater.cpp:18149-18171): later plates move up; a
 * current plate at or after the deleted one moves up with them (PartPlate.cpp:4619-4625).
 */
export async function deletePlate(index: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.deletePlate(index);
  applyLayout(layout, currentPlate >= index && currentPlate > 0 ? currentPlate - 1 : currentPlate);
}

/** The plate's lock icon (Plater.cpp:23414-23419): toggles the plate's lock. */
export async function lockPlate(index: number, locked: boolean) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.lockPlate(index, locked);
  applyLayout(layout, currentPlate);
}

type Vec3 = [number, number, number];

/** A canvas drag or move gizmo drag's total (Selection::translate, then GLCanvas3D::do_move). */
export async function moveInstance(target: InstanceRef, displacement: Vec3) {
  const { plater, currentPlate } = useApp.getState();
  applyLayout(await plater!.translate(target.object, target.instance, displacement), currentPlate);
}

/** The instance's bounding sphere: the rotate gizmo's rings and the pivot of its drags (`Selection::get_bounding_sphere`). */
export function boundingSphere(target: InstanceRef) {
  return useApp.getState().plater!.boundingSphere(target.object, target.instance);
}

/** A rotate gizmo drag's total or a relative rotation, about world axes in radians (Selection::rotate, then GLCanvas3D::do_rotate). */
export async function rotateInstance(target: InstanceRef, radians: Vec3) {
  const { plater, currentPlate } = useApp.getState();
  applyLayout(await plater!.rotate(target.object, target.instance, radians), currentPlate);
}

/** A selected grouped face rotates down and the one instance is placed on the bed. */
export async function layOnFaceInstance(target: InstanceRef, normal: Vec3) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.layOnFace(target.object, target.instance, normal), currentPlate);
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
  takeSnapshot("Auto Orient");
  useApp.setState({ orienting: true, orientError: undefined });
  try {
    const layout = await plater.autoOrient(object, currentPlateOnly ? currentPlate : null);
    applyLayout(layout, currentPlate);
  } catch (error) {
    useApp.setState({ orientError: (error as Error).message });
  } finally {
    useApp.setState({ orienting: false });
  }
}

/** A scale gizmo drag's total, relative world factors (Selection::scale_and_translate, then GLCanvas3D::do_scale). */
export async function scaleInstance(target: InstanceRef, factor: Vec3) {
  const { plater, currentPlate } = useApp.getState();
  applyLayout(await plater!.scale(target.object, target.instance, factor), currentPlate);
}

/** A Position field edit in world coordinates (GizmoObjectManipulation::change_position_value). */
export async function setInstancePosition(target: InstanceRef, axis: 0 | 1 | 2, value: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setPosition(target.object, target.instance, axis, value), currentPlate);
}

/** "Add instance" / "Remove instance" (Plater::increase_instances / decrease_instances, Plater.cpp:19289-19364). */
export async function changeInstances(object: number, more: boolean) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await (more ? plater!.increaseInstances(object) : plater!.decreaseInstances(object)), currentPlate);
}

/** "Delete" of one instance (Plater::remove_selected → ObjectList::del_subobject_from_object, GUI_ObjectList.cpp:2998-3073); the selection clears. */
export async function deleteInstance(object: number, instance: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.deleteInstance(object, instance);
  useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  applyLayout(layout, currentPlate);
}

/** The object menu's "Delete" (Plater::priv::delete_object_from_model, Plater.cpp:10750-10791); the selection clears. */
export async function deleteObject(object: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.deleteObject(object);
  useApp.setState({ selectedObject: null });
  applyLayout(layout, currentPlate);
}

/** Splits one object into its disconnected model components. */
export async function splitToObjects(object: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.splitToObjects(object);
  useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  applyLayout(layout, currentPlate);
}

/** Splits one model-part volume into disconnected parts in its owning object. */
export async function splitToParts(object: number, volume: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.splitToParts(object, volume), currentPlate);
}

/** The object menu's "Center" (Plater::center_selection). */
export async function centerObject(object: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.centerObject(object), currentPlate);
}

/** The multi-selection menu's "Center" (Plater::center_selection): one shared displacement over the selected objects. */
export async function centerObjects(objects: readonly number[]) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.centerObjects(objects), currentPlate);
}

/** The multi-selection menu's "Align/Distribute" align items (`append_menu_item_align_distribute`): every selected instance shifts along the type's axis to the selection extremum (or, for the center types, the selection bbox center) of the align type. */
async function alignObjects(
  alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
  objects: readonly number[],
) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.align(alignType, objects), currentPlate);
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
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.distribute(distributeType, objects), currentPlate);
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

/** The object menu's "Drop" (Plater::drop_selection). */
export async function dropObject(object: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.dropObject(object), currentPlate);
}

/** The object menu's "Printable" toggle (`ObjectList::toggle_printable_state`, `GUI_ObjectList.cpp:7172-7227`). */
export async function togglePrintable(target: { object: number; instance?: number }) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.togglePrintable(target.object, target.instance), currentPlate);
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
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setPrintable(objects, value), currentPlate);
}

/** The object menu's "Auto Drop" toggle (`ObjectList::toggle_auto_drop`, `GUI_ObjectList.cpp:7229-7266`): enabling grounds. */
export async function toggleAutoDrop(objects: readonly number[]) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.toggleAutoDrop(objects), currentPlate);
}

/** The multi-selection menu's "Auto Drop" setter (`Selection::set_auto_drop`, `Selection.cpp:658-685`): no grounding. */
export async function setAutoDrop(objects: readonly number[], value: boolean) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setAutoDrop(objects, value), currentPlate);
}

/** The Edit menu's "Delete All" (Plater::priv::delete_all_objects_from_model, Plater.cpp:10793-10822); the selection clears. */
/** The plate menu's "Delete All" (Selection::remove_curr_plate, Selection.cpp:507-525) on plate `index`, made current first; the selection clears. */
export async function deletePlateObjects(index: number) {
  await selectPlate(index);
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.deletePlateObjects();
  useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  applyLayout(layout, currentPlate);
}

export async function deleteAllObjects() {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.deleteAllObjects();
  useApp.setState({ selectedObject: null });
  applyLayout(layout, currentPlate);
}

/** "Set number of instances" (Plater::set_number_of_copies, Plater.cpp:19386-19406); 0 can remove the object. */
export async function setNumberOfCopies(object: number, num: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  const layout = await plater!.setNumberOfCopies(object, num);
  if (!layout.objects.some(({ id }) => id === useApp.getState().selectedObject))
    useApp.setState({ selectedObject: null });
  applyLayout(layout, currentPlate);
}

/** The object menu's "Mirror" along an axis (Plater::mirror). */
export async function mirrorInstance(target: InstanceRef, axis: 0 | 1 | 2) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.mirror(target.object, target.instance, axis), currentPlate);
}

/** The object menu's "Scale to build volume" (Plater::scale_selection_to_fit_print_volume). */
export async function scaleToFit(target: InstanceRef) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.scaleToFit(target.object, target.instance), currentPlate);
}

/** A Scale field edit in percent (GizmoObjectManipulation::change_scale_value). */
export async function setInstanceScale(target: InstanceRef, edit: ScaleEdit) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setScale(target.object, target.instance, edit), currentPlate);
}

/** A Size field edit in millimetres (GizmoObjectManipulation::change_size_value). */
export async function setInstanceSize(target: InstanceRef, edit: ScaleEdit) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setSize(target.object, target.instance, edit), currentPlate);
}

/** An absolute rotation field edit in degrees (GizmoObjectManipulation::change_absolute_rotation_value). */
export async function setInstanceRotation(target: InstanceRef, axis: 0 | 1 | 2, degrees: number) {
  const { plater, currentPlate } = useApp.getState();
  takeSnapshot();
  applyLayout(await plater!.setAbsoluteRotation(target.object, target.instance, axis, degrees), currentPlate);
}
