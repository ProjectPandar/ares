import type { FilamentSelection } from "../state/filamentAssignment";
import type { SceneObject } from "@ares-slicer/wasm";
import { InstanceMenu } from "./InstanceMenu";
import { ObjectMenu } from "./ObjectMenu";

/** The row's context menu: the one-entry instance menu for copies, otherwise the object menu. */
export function RowMenu({
  object,
  index,
  menu,
  selection,
  onClose,
  onCopies,
  onClone,
}: {
  object: SceneObject;
  index: number;
  menu: { at: [number, number]; instance?: number; volume?: number };
  selection: readonly FilamentSelection[];
  onClose: () => void;
  onCopies: () => void;
  onClone: (index: number, instance?: number) => void;
}) {
  const sameInstances =
    menu.instance !== undefined &&
    selection.length > 0 &&
    selection.every((item) => item.object === object.id && item.instance !== undefined && item.volume === undefined);
  if (sameInstances && index >= 0)
    return (
      <InstanceMenu
        object={index}
        instances={selection.map((item) => item.instance!)}
        position={menu.at}
        onClose={onClose}
      />
    );
  return (
    <ObjectMenu
      objectId={object.id}
      instance={menu.instance}
      volume={menu.volume}
      position={menu.at}
      onClose={onClose}
      onCopies={onCopies}
      onClone={onClone}
    />
  );
}
