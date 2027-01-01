import type { GizmoMode } from "../viewport/gizmos";
import { type ListRow, same } from "./listSelection";

/** A selection target as its object-list row: object, copy or part. */
export type CanvasTarget =
  | { kind: "object"; object: number }
  | { kind: "instance"; object: number; instance: number }
  | { kind: "part"; object: number; volume: number; modifier: boolean; instance: number };

/** The volume and copy under the cursor, with the type and copy count the click rules need. */
export interface CanvasHit {
  object: number;
  volume: number;
  instance: number;
  modifier: boolean;
  copies: number;
}

export interface CanvasKeys {
  toggle: boolean;
  alt: boolean;
  shift: boolean;
}

const rowOf = (target: CanvasTarget): ListRow =>
  target.kind === "part"
    ? { kind: "part", object: target.object, volume: target.volume }
    : target.kind === "instance"
      ? { kind: "instance", object: target.object, instance: target.instance }
      : { kind: "object", object: target.object };

const instanceOf = (target: CanvasTarget) =>
  target.kind === "instance" ? target.instance : target.kind === "part" ? target.instance : 0;

const containsVolume = (selected: readonly CanvasTarget[], hit: CanvasHit) =>
  selected.some((item) =>
    item.kind === "part"
      ? item.object === hit.object && item.volume === hit.volume
      : item.kind === "instance"
        ? item.object === hit.object && item.instance === hit.instance
        : item.object === hit.object,
  );

/**
 * One left click in the 3D view.
 * GLCanvas3D.cpp:5208-5267 (down on a volume), Selection.cpp:193-280 (add / remove),
 * GLGizmosManager.cpp:640-643 (Ctrl ignored while the tool is not Move),
 * GLCanvas3D.cpp:5524-5540 (empty click: cleared unless Shift, or Ctrl with a tool).
 * Returns the same list when nothing changes.
 */
export function clickCanvas(
  selected: readonly CanvasTarget[],
  hit: CanvasHit | null,
  keys: CanvasKeys,
  tool: GizmoMode | null,
): readonly CanvasTarget[] {
  if (hit === null) {
    // GLCanvas3D.cpp:5524-5530: empty click deselects, except Shift or Ctrl with a tool open.
    if (keys.shift || (keys.toggle && tool !== null)) return selected;
    return [];
  }
  const allowMulti = tool === null || tool === "move"; // GLGizmosManager.cpp:640-643
  if (keys.toggle && !allowMulti) return selected; // GLCanvas3D.cpp:5212-5216
  const part: CanvasTarget = {
    kind: "part",
    object: hit.object,
    volume: hit.volume,
    modifier: hit.modifier,
    instance: hit.instance,
  };
  const whole: CanvasTarget =
    hit.copies > 1
      ? { kind: "instance", object: hit.object, instance: hit.instance }
      : { kind: "object", object: hit.object };
  const already = containsVolume(selected, hit);
  const volumeMode = selected.length > 0 && selected.every((item) => item.kind === "part");

  if (keys.alt) {
    // GLCanvas3D.cpp:5225-5238: Alt keeps Volume mode; on the same copy it adds or removes a part,
    // but never takes out the only selected part.
    const first = selected[0];
    const sameCopy = first !== undefined && first.object === hit.object && instanceOf(first) === hit.instance;
    if (allowMulti && volumeMode && sameCopy) {
      if (!already) return [...selected, part];
      if (selected.length > 1) return selected.filter((item) => !same(rowOf(item), rowOf(part)));
      return selected;
    }
    return [part];
  }

  if (keys.toggle && already) {
    // GLCanvas3D.cpp:5220-5224, Selection.cpp:261-280: Ctrl removes the clicked selection.
    if (volumeMode) return selected.filter((item) => !same(rowOf(item), rowOf(part)));
    return selected.flatMap((item): CanvasTarget[] => {
      if (item.kind === "part" || item.object !== hit.object) return [item];
      if (item.kind === "instance") return item.instance === hit.instance ? [] : [item];
      // do_remove_instance takes out the clicked copy only; the object's other copies stay selected.
      return Array.from({ length: hit.copies }, (_, instance) => instance)
        .filter((instance) => instance !== hit.instance)
        .map((instance) => ({ kind: "instance", object: item.object, instance }));
    });
  }

  // Selection.cpp:193-255: Selection::add(volume, !ctrl, true).
  const asSingle = !keys.toggle;
  const anyPart = selected.some((item) => item.kind === "part");
  const anyModifier = selected.some((item) => item.kind === "part" && item.modifier);
  let needsReset =
    (asSingle && !already) || (asSingle && !anyModifier && hit.modifier) || (anyModifier && !hit.modifier);
  if (!needsReset && anyPart) {
    const first = selected[0];
    if (first.object !== hit.object || instanceOf(first) !== hit.instance) needsReset = true;
  }
  if (already && !needsReset) return selected;
  const keepInstance = !anyPart && !asSingle;
  const base = needsReset ? [] : [...selected];
  const mode = keepInstance ? "instance" : hit.modifier ? "volume" : "instance";
  if (mode === "volume") return [...base, part];
  return keepInstance ? [...base, whole] : [whole];
}

/** The object-list target for a selection target, reading the volume type and copy count from the scene. */
export function canvasTargets(
  selected: readonly { object: number; volume?: number; instance?: number }[],
  scene: { objects: readonly { id: number; volumes: readonly { id: number; type: string }[] }[] } | null,
): CanvasTarget[] {
  return selected.map((item) => {
    if (item.volume !== undefined) {
      const volume = scene?.objects.find(({ id }) => id === item.object)?.volumes.find(({ id }) => id === item.volume);
      return {
        kind: "part",
        object: item.object,
        volume: item.volume,
        modifier: volume?.type !== "ModelPart",
        instance: item.instance ?? 0,
      };
    }
    if (item.instance !== undefined) return { kind: "instance", object: item.object, instance: item.instance };
    return { kind: "object", object: item.object };
  });
}

export function canvasHit(
  hit: { object: number; volume: number; instance: number },
  scene: {
    objects: readonly { id: number; volumes: readonly { id: number; type: string }[]; instances: readonly unknown[] }[];
  } | null,
): CanvasHit {
  const object = scene?.objects.find(({ id }) => id === hit.object);
  const volume = object?.volumes.find(({ id }) => id === hit.volume);
  return {
    ...hit,
    modifier: volume?.type !== "ModelPart",
    copies: object?.instances.length ?? 1,
  };
}

export function canvasSelection(targets: readonly CanvasTarget[]) {
  return targets.map((target) =>
    target.kind === "part"
      ? { object: target.object, volume: target.volume }
      : target.kind === "instance"
        ? { object: target.object, instance: target.instance }
        : { object: target.object },
  );
}
