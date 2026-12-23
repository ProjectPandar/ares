import { boundingSphere, moveInstance, rotateInstance, scaleInstance } from "../state/plates";
import { instanceFrame } from "../state/objectHandles";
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
      void moveInstance(target, displacement, coordinates);
    },
    rotate: (target, radians) => {
      takeSnapshot();
      void rotateInstance(target, radians);
    },
    scale: (target, factor, coordinates) => {
      takeSnapshot();
      void scaleInstance(target, factor, coordinates);
    },
  };
}
