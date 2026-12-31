import type { SelectionGeometry, SelectionMode, SelectionTransformOperation } from "@ares-slicer/wasm";
import * as THREE from "three";
import { groupModelPartRange } from "./hullPoints";

/** `SINKING_Z_THRESHOLD` (`Model.hpp:1781`, a float) and `SINKING_MIN_Z_THRESHOLD` (`Model.hpp:1968`). */
const SINKING_Z_THRESHOLD = -0.001;
const SINKING_MIN_Z_THRESHOLD = 0.05;

export type SelectionKey = [object: number, volume: number, instance: number];

/** The data of one group drag: the explicit selection mode and keys, cached geometry and commit. */
export type SelectionDragData = {
  mode: SelectionMode;
  keys: readonly SelectionKey[];
  geometry: SelectionGeometry;
  allGroups: readonly THREE.Object3D[];
  autoDrop: (object: number, instance: number) => boolean;
  transform: (operation: SelectionTransformOperation) => Promise<void>;
};

type Entry = {
  group: THREE.Object3D;
  object: number;
  instance: number;
  matrix: THREE.Matrix4;
  minZ: number;
  autoDrop: boolean;
};

type MeshEntry = {
  mesh: THREE.Mesh;
  entry: Entry;
  matrix: THREE.Matrix4;
};

/** The drag preview of a whole selection: all selected groups or volumes and the unselected copies. */
export type SelectionPreview = {
  preview: (
    kind: "translate" | "rotate" | "scale",
    delta: THREE.Matrix4,
    rotation: THREE.Vector3,
    objectTranslation?: THREE.Vector3,
  ) => {
    target: { object: number; instance: number };
    delta: THREE.Matrix4;
  };
  restore: () => void;
  matrix: () => THREE.Matrix4;
};

function groupRef(group: THREE.Object3D) {
  const ref = group.userData.ref as { object: number; instance: number } | undefined;
  return ref ?? { object: -1, instance: -1 };
}

function selectionIncludesGroup(data: SelectionDragData, group: THREE.Object3D) {
  const ref = groupRef(group);
  return data.keys.some((key) => key[0] === ref.object && key[2] === ref.instance);
}

export { selectionIncludesGroup };

/**
 * `Selection::translate` / `rotate` / `scale_and_translate` preview in the page: selected
 * instances or volumes move by the world delta, unselected copies follow
 * `Selection::synchronize_unselected_instances` / `synchronize_unselected_volumes`, and the
 * `GLCanvas3D::do_move` / `do_rotate` / `do_scale` Auto-Drop keeps the preview on the bed.
 */
export function beginSelectionDrag(data: SelectionDragData): SelectionPreview {
  const entries: Entry[] = data.allGroups.map((group) => {
    const ref = groupRef(group);
    group.updateWorldMatrix(true, false);
    return {
      group,
      object: ref.object,
      instance: ref.instance,
      matrix: group.matrix.clone(),
      minZ: groupModelPartRange(group)[0],
      autoDrop: data.autoDrop(ref.object, ref.instance),
    };
  });
  const instanceMode = data.mode === "instance";
  const selectedInstances = new Set(data.keys.map(([object, , instance]) => `${object}:${instance}`));
  const selectedVolumes = new Map<number, Set<number>>();
  for (const [object, volume] of data.keys) {
    const set = selectedVolumes.get(object) ?? new Set<number>();
    set.add(volume);
    selectedVolumes.set(object, set);
  }
  const selected = entries.filter((entry) =>
    instanceMode ? selectedInstances.has(`${entry.object}:${entry.instance}`) : selectedVolumes.has(entry.object),
  );
  const meshes: MeshEntry[] = [];
  if (!instanceMode) {
    for (const entry of entries) {
      const volumes = selectedVolumes.get(entry.object);
      if (!volumes) continue;
      for (const child of entry.group.children) {
        if (!(child instanceof THREE.Mesh)) continue;
        const volume = child.userData.volumeIndex as number | undefined;
        if (volume !== undefined && volumes.has(volume)) {
          meshes.push({ mesh: child, entry, matrix: child.matrix.clone() });
        }
      }
    }
  }
  const moveAxes = new Map<string, number[][]>();
  const seenCopies = new Set<string>();
  let copyIndex = 0;
  for (const [object, , instance] of data.keys) {
    const key = `${object}:${instance}`;
    if (seenCopies.has(key)) continue;
    seenCopies.add(key);
    moveAxes.set(
      key,
      data.geometry.moveAxes[copyIndex++] ?? [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ],
    );
  }
  const firstKey = data.keys[0]!;
  const firstTarget = { object: firstKey[0], instance: firstKey[2] };
  const firstEntry =
    selected.find((entry) => entry.object === firstTarget.object && entry.instance === firstTarget.instance) ??
    selected[0]!;
  const baseFirst = firstEntry.matrix.clone();

  const restore = () => {
    for (const entry of entries) {
      entry.group.matrix.copy(entry.matrix);
      entry.group.updateMatrixWorld(true);
    }
    for (const { mesh, matrix } of meshes) {
      mesh.matrix.copy(matrix);
      mesh.updateMatrixWorld(true);
    }
  };

  const syncType = (kind: "translate" | "rotate" | "scale", rotation: THREE.Vector3) => {
    if (kind === "translate") return "none";
    if (kind === "scale") return "general";
    const [x, y, z] = rotation.toArray().map(Math.abs);
    return z > x && z > y && rotation.lengthSq() > 0 ? "none" : "general";
  };

  const dropAfterTransform = () => {
    for (const entry of entries) {
      const [minAfter] = groupModelPartRange(entry.group);
      if (entry.autoDrop && (entry.minZ >= SINKING_Z_THRESHOLD || minAfter > SINKING_Z_THRESHOLD) && minAfter !== 0) {
        entry.group.matrix.elements[14] += -minAfter;
        entry.group.updateMatrixWorld(true);
      }
    }
  };

  const groundAfterMove = () => {
    for (const entry of entries) {
      const [minZ, maxZ] = groupModelPartRange(entry.group);
      if (maxZ < SINKING_MIN_Z_THRESHOLD) {
        entry.group.matrix.elements[14] += SINKING_MIN_Z_THRESHOLD - maxZ;
        entry.group.updateMatrixWorld(true);
      } else if (entry.autoDrop && minZ > SINKING_Z_THRESHOLD && minZ !== 0) {
        entry.group.matrix.elements[14] -= minZ;
        entry.group.updateMatrixWorld(true);
      }
    }
  };

  const apply = (
    kind: "translate" | "rotate" | "scale",
    delta: THREE.Matrix4,
    rotation: THREE.Vector3,
    objectTranslation?: THREE.Vector3,
  ) => {
    restore();
    if (instanceMode) {
      for (const entry of selected) {
        entry.group.matrix.copy(entry.matrix);
        if (kind === "translate" && objectTranslation) {
          // Each copy moves by its `moveAxes` times the object displacement
          // (`Selection::translate`, `Selection.cpp:1283-1297`).
          const axes = moveAxes.get(`${entry.object}:${entry.instance}`) ?? [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
          ];
          const d = [objectTranslation.x, objectTranslation.y, objectTranslation.z];
          for (let row = 0; row < 3; row += 1) {
            const shift = axes[0][row] * d[0] + axes[1][row] * d[1] + axes[2][row] * d[2];
            entry.group.matrix.elements[12 + row] += shift;
          }
        } else {
          entry.group.matrix.multiplyMatrices(delta, entry.matrix);
        }
        entry.group.updateMatrixWorld(true);
      }
      const type = syncType(kind, rotation);
      for (const sourceKey of data.keys) {
        const source = selected.find((entry) => entry.object === sourceKey[0] && entry.instance === sourceKey[2]);
        if (!source) continue;
        const sourceObject = source.object;
        if (data.keys.find((key) => key[0] === sourceObject)?.[2] !== sourceKey[2]) continue;
        for (const entry of entries) {
          if (entry.object !== sourceObject) continue;
          if (selectedInstances.has(`${entry.object}:${entry.instance}`)) continue;
          if (type === "none") {
            const matrix = entry.matrix.clone();
            matrix.elements[14] = source.group.matrix.elements[14];
            entry.group.matrix.copy(matrix);
          } else {
            const oldJ = entry.matrix.clone();
            oldJ.setPosition(0, 0, 0);
            const oldI = source.matrix.clone();
            oldI.setPosition(0, 0, 0);
            const currI = source.group.matrix.clone();
            currI.setPosition(0, 0, 0);
            const matrix = oldJ.multiply(oldI.invert()).multiply(currI);
            matrix.elements[12] = entry.matrix.elements[12];
            matrix.elements[13] = entry.matrix.elements[13];
            matrix.elements[14] = source.group.matrix.elements[14];
            entry.group.matrix.copy(matrix);
          }
          entry.group.updateMatrixWorld(true);
        }
      }
    } else {
      for (const { mesh, entry, matrix } of meshes) {
        const worldBase = new THREE.Matrix4().multiplyMatrices(entry.matrix, matrix);
        const worldNew = new THREE.Matrix4().multiplyMatrices(delta, worldBase);
        mesh.matrix.copy(new THREE.Matrix4().multiplyMatrices(entry.matrix.clone().invert(), worldNew));
        mesh.updateMatrixWorld(true);
      }
    }
    if (kind === "translate") groundAfterMove();
    else dropAfterTransform();
  };

  return {
    preview: (kind, delta, rotation, objectTranslation) => {
      apply(kind, delta, rotation, objectTranslation);
      const matrix = firstEntry.group.matrix.clone();
      return {
        target: firstTarget,
        delta: matrix.clone().multiply(baseFirst.clone().invert()),
      };
    },
    restore,
    matrix: () => firstEntry.group.matrix.clone(),
  };
}
