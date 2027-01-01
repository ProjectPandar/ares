import { useApp } from "../state/store";
import { PopupMenu } from "../shell/PopupMenu";
import { instanceMenuRows } from "./instanceMenuRows";

/** `m_instance_menu`: `MenuFactory::append_menu_item_instance_to_object` (`GUI_Factories.cpp:983-1003, 2124`). */
export function InstanceMenu({
  object,
  instances,
  position,
  onClose,
}: {
  object: number;
  instances: readonly number[];
  position: [number, number];
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const busy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
  if (!scene) return null;
  const objectId = scene.objects[object]?.id;
  if (objectId === undefined) return null;
  const rows = instanceMenuRows(
    scene,
    objectId,
    selection.length ? selection : instances.map((instance) => ({ object: objectId, instance })),
    busy,
  );
  return <PopupMenu rows={rows} label="Instance menu" position={position} onClose={onClose} className="object-menu" />;
}
