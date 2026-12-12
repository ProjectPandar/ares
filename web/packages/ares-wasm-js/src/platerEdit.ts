import type { PlaterEdit } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Applies one `platerEdit` request to its session. */
export function applyEdit(session: PlaterSession, edit: PlaterEdit) {
  switch (edit.op) {
    case "autoOrient":
      return session.autoOrient(edit.selectedObject, edit.currentPlate);
    case "translate":
      return session.translate(edit.object, edit.instance, new Float64Array(edit.displacement));
    case "setPosition":
      return session.setPosition(edit.object, edit.instance, edit.axis, edit.value);
    case "rotate":
      return session.rotate(edit.object, edit.instance, new Float64Array(edit.radians));
    case "layOnFace":
      return session.layOnFace(edit.object, edit.instance, new Float64Array(edit.normal));
    case "cut": {
      const { object, instance, plane, result } = edit;
      const frame = typeof plane === "number" ? undefined : plane;
      const z = typeof plane === "number" ? plane : Number.NaN;
      return session.cut(object, instance, z, JSON.stringify({ ...result, plane: frame }));
    }
    case "setAbsoluteRotation":
      return session.setAbsoluteRotation(edit.object, edit.instance, edit.axis, edit.degrees);
    case "setScale":
      return session.setScale(edit.object, edit.instance, JSON.stringify(edit.edit));
    case "setSize":
      return session.setSize(edit.object, edit.instance, JSON.stringify(edit.edit));
    case "scale":
      return session.scale(edit.object, edit.instance, new Float64Array(edit.factor));
    case "mirror":
      return session.mirror(edit.object, edit.instance, edit.axis);
    case "scaleToFit":
      return session.scaleToFit(edit.object, edit.instance);
    case "setFilament":
      return session.setFilament(JSON.stringify(edit.targets), edit.slot, edit.count);
    case "setObjectSupport":
      return session.setObjectSupport(edit.object, edit.enabled);
    case "setFilamentCell":
      return session.setFilamentCell(JSON.stringify(edit.target), edit.slot, edit.count);
    case "editFilamentSlots":
      return session.editFilamentSlots(JSON.stringify(edit.edit));
    case "addPlate":
      return session.addPlate();
    case "deletePlate":
      return session.deletePlate(edit.index);
    case "lockPlate":
      return session.lockPlate(edit.index, edit.locked);
    case "selectPlate":
      return session.selectPlate(edit.index);
    case "increaseInstances":
      return session.increaseInstances(edit.object, edit.num);
    case "decreaseInstances":
      return session.decreaseInstances(edit.object, edit.num);
    case "deleteObject":
      return session.deleteObject(edit.object);
    case "splitToObjects":
      return session.splitToObjects(edit.object);
    case "splitToParts":
      return session.splitToParts(edit.object, edit.volume);
    case "centerObject":
      return session.centerObject(edit.object);
    case "centerObjects":
      return session.centerObjects(Uint32Array.from(edit.objects));
    case "align":
      return session.align(Uint32Array.from(edit.objects), alignTypeCode(edit.alignType), alignParentCode(edit.parent));
    case "distribute":
      return session.distribute(Uint32Array.from(edit.objects), distributeTypeCode(edit.distributeType));
    case "dropObject":
      return session.dropObject(edit.object);
    case "deleteInstance":
      return session.deleteInstance(edit.object, edit.instance);
    case "deleteAllObjects":
      return session.deleteAllObjects();
    case "deletePlateObjects":
      return session.deletePlateObjects();
    case "setNumberOfCopies":
      return session.setNumberOfCopies(edit.object, edit.num);
    case "arrange":
      return session.arrange(edit.plate, JSON.stringify(edit.settings));
  }
}

/** The WASM align binding's type code: 0 = front (`AlignType::Y_MIN`), 1 = back (`AlignType::Y_MAX`), 2 = left (`AlignType::X_MIN`), 3 = right (`AlignType::X_MAX`), 4 = left-right center (`AlignType::CENTER_X`), 5 = front-back center (`AlignType::CENTER_Y`), 6 = bottom (`AlignType::Z_MIN`), 7 = top (`AlignType::Z_MAX`), 8 = top-bottom center (`AlignType::CENTER_Z`). */
function alignTypeCode(
  alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
): 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 {
  switch (alignType) {
    case "front":
      return 0;
    case "back":
      return 1;
    case "left":
      return 2;
    case "right":
      return 3;
    case "centerX":
      return 4;
    case "centerY":
      return 5;
    case "bottom":
      return 6;
    case "top":
      return 7;
    case "centerZ":
      return 8;
  }
}

/** The WASM align binding's parent code: 0 = the selection, 1 = the holding plate (`align_parent`). */
function alignParentCode(parent: "selection" | "plate"): 0 | 1 {
  return parent === "plate" ? 1 : 0;
}

/** The WASM distribute binding's type code: 0 = left-right (`AlignType::DISTRIBUTE_X`), 1 = front-back (`AlignType::DISTRIBUTE_Y`), 2 = top-bottom (`AlignType::DISTRIBUTE_Z`). */
function distributeTypeCode(distributeType: "x" | "y" | "z"): 0 | 1 | 2 {
  switch (distributeType) {
    case "x":
      return 0;
    case "y":
      return 1;
    case "z":
      return 2;
  }
}
