import { boundingSphere, moveInstance, rotateInstance, scaleInstance, transformSelection } from "../state/plates";
import { instanceFrame } from "../state/objectHandles";
import { selectionTransform } from "../state/selectionTransform";
import { useApp } from "../state/store";
import { takeSnapshot } from "../state/undoRedo";
import type { EditHandlers } from "./instanceDrag";

/** The plater's instance drag handlers: one snapshot on release, with the drag's coordinate choice. */
export function instanceEditHandlers(select: (object: number) => void): EditHandlers {
  return {
    start: (target) => select(target.object),
    sphere: boundingSphere,
    frame: instanceFrame,
    move: (target, displacement, coordinates) => {
      takeSnapshot();
      return moveInstance(target, displacement, coordinates);
    },
    rotate: (target, radians) => {
      takeSnapshot();
      return rotateInstance(target, radians);
    },
    scale: (target, factor, coordinates) => {
      takeSnapshot();
      return scaleInstance(target, factor, coordinates);
    },
    selection: {
      state: () => {
        const { scene, filamentSelection } = useApp.getState();
        const state = selectionTransform(scene, filamentSelection);
        // Group handles only for several selected copies or parts (GizmoObjectManipulation.cpp:115-200);
        // one object row keeps the single object's first-instance handles and Object frame.
        return filamentSelection.length > 1 && state && !state.single
          ? { mode: state.mode, keys: state.keys, single: state.single }
          : null;
      },
      geometry: (keys, coordinates) => useApp.getState().plater!.selectionGeometry(keys, coordinates),
      transform: async (mode, keys, operation) => {
        takeSnapshot();
        await transformSelection(mode, keys, operation);
      },
    },
  };
}
