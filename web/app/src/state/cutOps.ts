import type { CutFrame, CutGroove, CutPlacement, PlaterLayout, PlaterSession, Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { keepPaintingAfterMeshChange } from "./persistence";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/**
 * `GLGizmoCut3D::on_is_activable` (`GLGizmoCut.cpp:1662-1678`): Cut opens for a single full
 * instance, not a volume row, a multi-instance object row, or multiple selected targets.
 */
export function cutAvailability(
  scene: Scene | null,
  selected: number | null,
  selection: readonly FilamentSelection[],
): { object: number; instance: number } | null {
  if (!scene) return null;
  const target =
    selection.length === 1 && selection[0].volume === undefined
      ? selection[0]
      : selection.length === 0 && selected !== null
        ? { object: selected }
        : null;
  if (!target) return null;
  const object = scene.objects.findIndex(({ id }) => id === target.object);
  if (object < 0) return null;
  const found = scene.objects[object];
  if (target.instance !== undefined)
    return target.instance >= 0 && target.instance < found.instances.length
      ? { object, instance: target.instance }
      : null;
  return found.instances.length === 1 ? { object, instance: 0 } : null;
}

/**
 * `GLGizmoCut3D::perform_cut` (`GLGizmoCut.cpp:3581-3598`): takes the
 * "Cut by Plane" snapshot, runs the cut, refreshes the scene and selects the
 * new result objects (`Plater::apply_cut_object_to_model`, `Plater.cpp:19496-19499`).
 */
async function performCut(cut: (plater: PlaterSession) => Promise<PlaterLayout>) {
  const { plater, currentPlate, scene } = useApp.getState();
  if (!plater) return;
  const previous = new Set(scene?.objects.map(({ id }) => id) ?? []);
  takeSnapshot("Cut by Plane");
  try {
    const layout = await cut(plater);
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) {
      await discardSnapshot();
      return;
    }
    const created = refreshed.objects.filter(({ id }) => !previous.has(id)).map(({ id }) => ({ object: id }));
    useApp.setState({
      selectedObject: created[0]?.object ?? null,
      selectedInstance: null,
      filamentSelection: created,
    });
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `GLGizmoCut3D::perform_cut` (`GLGizmoCut.cpp:3581-3598`): planar cut with a separate result. */
export function cutObject(
  object: number,
  instance: number,
  plane: CutFrame,
  keepUpper: boolean,
  keepLower: boolean,
  placement: CutPlacement,
) {
  return performCut((plater) =>
    plater.cut(object, instance, plane, keepUpper, keepLower, placement, keepPaintingAfterMeshChange()),
  );
}

/** `GLGizmoCut3D::perform_cut` by contour (`Cut::perform_by_contour`, `CutUtils.cpp:450`). */
export function cutObjectByContour(
  object: number,
  instance: number,
  options: {
    plane: CutFrame;
    selected: readonly boolean[];
    keepUpper: boolean;
    keepLower: boolean;
    placement: CutPlacement;
  },
) {
  return performCut((plater) =>
    plater.cutByContour(object, instance, {
      plane: options.plane,
      selected: options.selected,
      keepUpper: options.keepUpper,
      keepLower: options.keepLower,
      placement: options.placement,
      keepPaint: keepPaintingAfterMeshChange(),
    }),
  );
}

/** `GLGizmoCut3D::perform_cut` with "Cut to parts" (`GLGizmoCut.cpp:3020, 3581-3598`). */
export function cutObjectToParts(object: number, instance: number, plane: CutFrame) {
  return performCut((plater) =>
    plater.cut(object, instance, plane, { keepAsParts: true, keepPaint: keepPaintingAfterMeshChange() }),
  );
}

/** `GLGizmoCut3D::perform_cut` in Dovetail mode (`Cut::perform_with_groove`). */
export function cutObjectWithGroove(
  object: number,
  instance: number,
  plane: CutFrame,
  groove: CutGroove,
  keepUpper: boolean,
  keepLower: boolean,
  placement: CutPlacement,
) {
  return performCut((plater) =>
    plater.cut(object, instance, plane, {
      groove,
      keepUpper,
      keepLower,
      placement,
      keepPaint: keepPaintingAfterMeshChange(),
    }),
  );
}

/** `GLGizmoCut3D::perform_cut` with the edited connectors (`apply_connectors_in_model`). */
export function cutObjectWithConnectors(object: number, instance: number, plane: CutFrame, placement: CutPlacement) {
  return performCut((plater) =>
    plater.cut(object, instance, plane, {
      storedConnectors: true,
      placement,
      keepPaint: keepPaintingAfterMeshChange(),
    }),
  );
}
